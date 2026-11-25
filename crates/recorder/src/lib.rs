//! 直播录制模块：ffmpeg 子进程 + 分段 + 短段清理 + 断点续段。
//!
//! 这是从 StreamCap（MIT）摘过来的做法，只留引擎不要它的 GUI：
//!   - 分段时长默认 1800s，一段一个文件
//!   - 收尾时把短于 min_valid_secs 的碎片删掉（拉起就断流会留下几十 KB 的垃圾）
//!   - 续录时按已有段数继续编号，不覆盖旧段
//!
//! 默认容器用 **mkv 不是 mp4**：进程被杀时 mp4 的最后一段没有 moov atom 直接废掉，
//! mkv 不会。想要 mp4 自己在配置里改，但要知道这个代价。

use anyhow::{Context, Result};
use std::fs;
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::time::Duration;
use studio_core::StreamSource;

pub const PREFIX: &str = "part";

#[derive(Debug, Clone)]
pub struct RecorderConfig {
    /// 单段时长（秒）
    pub segment_secs: u64,
    /// 低于这个时长的段视为废段，收尾时删掉
    pub min_valid_secs: f64,
    /// "mkv" 或 "mp4"
    pub extension: &'static str,
    /// 拉流超时（秒）。直播流卡住时 ffmpeg 要能自己退，否则一直挂着占文件
    pub read_timeout_secs: u64,
    /// HTTP 源自动重连（`-reconnect*`）。对 flv/m3u8 有效，对本地文件无意义。
    pub reconnect: bool,
}

impl Default for RecorderConfig {
    fn default() -> Self {
        Self {
            segment_secs: 1800,
            min_valid_secs: 25.0,
            extension: "mkv",
            read_timeout_secs: 30,
            reconnect: true,
        }
    }
}

pub struct Recording {
    child: Child,
    pub dir: PathBuf,
    pub extension: &'static str,
}

/// 起一个录制子进程。`resume_from` 是已有段数，用于断点续段。
pub fn start(src: &StreamSource, dir: &Path, cfg: &RecorderConfig) -> Result<Recording> {
    fs::create_dir_all(dir).with_context(|| format!("建目录失败: {}", dir.display()))?;

    let start_index = next_index(dir, cfg.extension);
    let segment_format = match cfg.extension {
        "mp4" => "mp4",
        _ => "matroska",
    };

    let mut cmd = Command::new("ffmpeg");
    // 故意不加 -nostdin、故意把 stdin 接成管道：这条管道是给父进程的"生命线"。
    // 本进程被 Ctrl-C / kill 掉时管道写端关闭 → ffmpeg 读到 EOF 自己退，
    // 不然会留下一个没人管的 ffmpeg 一直往磁盘里写（实测会一直写）。
    cmd.arg("-hide_banner")
        .arg("-loglevel")
        .arg("error")
        .arg("-rw_timeout")
        .arg((cfg.read_timeout_secs * 1_000_000).to_string());

    // 第一层保活（传输层）：让 ffmpeg 自己扛小幅网络抖动，不用我们拉进程。
    // 只对 http(s) 有意义；本地文件/管道加了会报参数不支持。
    if cfg.reconnect && (src.url.starts_with("http://") || src.url.starts_with("https://")) {
        cmd.arg("-reconnect")
            .arg("1")
            .arg("-reconnect_streamed")
            .arg("1")
            .arg("-reconnect_delay_max")
            .arg("5");
    }

    if !src.headers.is_empty() {
        cmd.arg("-headers").arg(format_headers(&src.headers));
    }

    cmd.arg("-i")
        .arg(&src.url)
        // 不转码：直播流原样落盘，CPU 几乎为零
        .arg("-c")
        .arg("copy")
        .arg("-f")
        .arg("segment")
        .arg("-segment_format")
        .arg(segment_format)
        .arg("-segment_time")
        .arg(cfg.segment_secs.to_string())
        .arg("-segment_start_number")
        .arg(start_index.to_string())
        .arg("-reset_timestamps")
        .arg("1")
        .arg(dir.join(format!("{PREFIX}_%04d.{}", cfg.extension)))
        .stdin(Stdio::piped())
        .stdout(Stdio::null())
        .stderr(Stdio::piped());

    let child = cmd
        .spawn()
        .with_context(|| "启动 ffmpeg 失败，检查 PATH 里有没有 ffmpeg".to_string())?;

    Ok(Recording { child, dir: dir.to_path_buf(), extension: cfg.extension })
}

impl Recording {
    pub fn pid(&self) -> u32 {
        self.child.id()
    }

    /// 非阻塞看子进程是否已退出。退出 ≠ 出错（直播断流 ffmpeg 也会退）。
    pub fn try_wait(&mut self) -> Result<Option<std::process::ExitStatus>> {
        self.child.try_wait().context("try_wait 失败")
    }

    /// 收尾：先发 SIGINT 让 ffmpeg 正常写完最后一段，等不到再硬杀。
    /// SIGKILL 直接切会让最后一段头部残缺——虽然 mkv 能救回来大半，但没必要。
    pub fn stop(mut self, cfg: &RecorderConfig) -> Result<Vec<PathBuf>> {
        #[cfg(unix)]
        {
            let _ = Command::new("kill")
                .args(["-INT", &self.child.id().to_string()])
                .stdout(Stdio::null())
                .stderr(Stdio::null())
                .status();
        }

        for _ in 0..30 {
            if matches!(self.child.try_wait(), Ok(Some(_))) {
                return prune(&self.dir, self.extension, cfg);
            }
            std::thread::sleep(Duration::from_millis(500));
        }

        let _ = self.child.kill();
        let _ = self.child.wait();
        prune(&self.dir, self.extension, cfg)
    }
}

/// 删掉短于 min_valid_secs 的废段，返回剩下的段。
pub fn prune(dir: &Path, extension: &str, cfg: &RecorderConfig) -> Result<Vec<PathBuf>> {
    let mut kept = Vec::new();
    let mut removed = 0usize;

    for p in segments(dir, extension) {
        match probe_duration(&p) {
            Some(d) if d >= cfg.min_valid_secs => kept.push(p),
            // 探不出时长说明这文件本来就是坏的，删
            _ => {
                let _ = fs::remove_file(&p);
                removed += 1;
            }
        }
    }

    if removed > 0 {
        eprintln!("清理废段 {removed} 个（短于 {}s 或无法解析）", cfg.min_valid_secs);
    }
    Ok(kept)
}

pub fn segments(dir: &Path, extension: &str) -> Vec<PathBuf> {
    let Ok(rd) = fs::read_dir(dir) else {
        return Vec::new();
    };
    let mut v: Vec<PathBuf> = rd
        .flatten()
        .map(|e| e.path())
        .filter(|p| {
            p.file_name()
                .and_then(|n| n.to_str())
                .map(|n| n.starts_with(&format!("{PREFIX}_")) && n.ends_with(&format!(".{extension}")))
                .unwrap_or(false)
        })
        .collect();
    v.sort();
    v
}

/// 已有段数 → 下一个编号。续录时从此往后写，不覆盖已有文件。
pub fn next_index(dir: &Path, extension: &str) -> usize {
    segments(dir, extension)
        .iter()
        .filter_map(|p| {
            let stem = p.file_stem()?.to_str()?;
            stem.rsplit('_').next()?.parse::<usize>().ok()
        })
        .max()
        .map(|n| n + 1)
        .unwrap_or(0)
}

/// ffmpeg 的 `-headers` 要求每行以 CRLF 结尾，整个字符串也以 CRLF 收尾。
fn format_headers(headers: &[(String, String)]) -> String {
    let mut s = String::new();
    for (k, v) in headers {
        s.push_str(k);
        s.push_str(": ");
        s.push_str(v);
        s.push_str("\r\n");
    }
    s
}

fn probe_duration(path: &Path) -> Option<f64> {
    let out = Command::new("ffprobe")
        .args(["-v", "error", "-show_entries", "format=duration", "-of", "csv=p=0"])
        .arg(path)
        .output()
        .ok()?;
    String::from_utf8_lossy(&out.stdout).trim().parse().ok()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn headers_end_with_crlf() {
        let h = vec![
            ("User-Agent".to_string(), "x".to_string()),
            ("Referer".to_string(), "y".to_string()),
        ];
        assert_eq!(format_headers(&h), "User-Agent: x\r\nReferer: y\r\n");
        assert_eq!(format_headers(&[]), "");
    }

    #[test]
    fn next_index_resumes_past_existing_segments() {
        let dir = std::env::temp_dir().join(format!("rec-order-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();
        assert_eq!(next_index(&dir, "mkv"), 0);

        for n in [0, 1, 2] {
            fs::write(dir.join(format!("part_{n:04}.mkv")), b"x").unwrap();
        }
        assert_eq!(next_index(&dir, "mkv"), 3);
        // 别的容器不算进来
        assert_eq!(next_index(&dir, "mp4"), 0);
        fs::remove_dir_all(&dir).unwrap();
    }

    /// 端到端：造一段本地视频当"直播流"，录 3 段，收尾时把残段清掉。
    /// 不联网，但依赖本机 ffmpeg —— 没有就跳过。
    #[test]
    fn records_and_prunes_short_tail() {
        if Command::new("ffmpeg").arg("-version").output().is_err() {
            eprintln!("跳过：没有 ffmpeg");
            return;
        }
        let tmp = std::env::temp_dir().join(format!("rec-e2e-{}", std::process::id()));
        let _ = fs::remove_dir_all(&tmp);
        fs::create_dir_all(&tmp).unwrap();

        let src = tmp.join("src.mp4");
        let ok = Command::new("ffmpeg")
            .args(["-y", "-v", "error", "-f", "lavfi", "-i", "testsrc=duration=6:size=160x120:rate=10"])
            .args(["-c:v", "mpeg4"])
            .arg(&src)
            .status()
            .map(|s| s.success())
            .unwrap_or(false);
        assert!(ok, "造测试视频失败");

        let out = tmp.join("out");
        let cfg = RecorderConfig { segment_secs: 2, min_valid_secs: 1.0, extension: "mkv", ..Default::default() };
        let src_url = StreamSource { url: src.to_string_lossy().into_owned(), headers: vec![] };
        let rec = start(&src_url, &out, &cfg).unwrap();

        // 6s 的源、2s 一段 → 至少 2 段
        std::thread::sleep(Duration::from_secs(9));
        let kept = rec.stop(&cfg).unwrap();

        assert!(kept.len() >= 2, "只录到 {} 段: {kept:?}", kept.len());
        for p in &kept {
            let d = probe_duration(p).unwrap_or(0.0);
            assert!(d >= cfg.min_valid_secs, "{} 只有 {d}s，应该被清掉", p.display());
        }
        // 续录编号要接着往后
        assert_eq!(next_index(&out, "mkv"), kept.len());

        fs::remove_dir_all(&tmp).unwrap();
    }
}


// ---------------------------------------------------------------------------
// Supervisor：第三层保活（进程层/地址层）。
//
// 分工：ffmpeg 自己处理传输层抖动（-reconnect），Supervisor 处理「ffmpeg 已经退了」
// 这件事——不管是断流、超时还是地址过期，都重新 resolve 一次地址再起一个新的，
// 段号接着往后写，所以整场直播在磁盘上还是同一个 session 目录、连续的 part 序列。
// ---------------------------------------------------------------------------

use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::Arc;

pub struct Supervisor {
    pub dir: PathBuf,
    stop: Arc<AtomicBool>,
    /// 已经重连过几次（含正常断流）。运维用来判断这一场稳不稳。
    pub restarts: Arc<AtomicU64>,
    handle: Option<std::thread::JoinHandle<()>>,
}

impl Supervisor {
    /// `resolve` 每次都要拿**新鲜**地址：直播地址会过期，复用旧地址是断流主因。
    pub fn spawn<F>(dir: PathBuf, cfg: RecorderConfig, resolve: F) -> Result<Self>
    where
        F: Fn() -> Result<Option<StreamSource>> + Send + 'static,
    {
        fs::create_dir_all(&dir).with_context(|| format!("建目录失败: {}", dir.display()))?;
        let stop = Arc::new(AtomicBool::new(false));
        let restarts = Arc::new(AtomicU64::new(0));
        let handle = {
            let (dir, stop, restarts) = (dir.clone(), stop.clone(), restarts.clone());
            std::thread::Builder::new()
                .name("recorder-supervisor".into())
                .spawn(move || supervise_loop(dir, cfg, resolve, stop, restarts))
                .context("起 supervisor 线程失败")?
        };
        Ok(Self { dir, stop, restarts, handle: Some(handle) })
    }

    /// 停录：置位 → 线程内对 ffmpeg 走正常收尾（SIGINT + prune）→ join。
    pub fn stop(mut self) -> Result<()> {
        self.stop.store(true, Ordering::SeqCst);
        if let Some(h) = self.handle.take() {
            let _ = h.join();
        }
        Ok(())
    }
}

/// 可中断睡眠：返回 false 表示收到停止信号。
fn sleep_interruptible(stop: &AtomicBool, secs: u64) -> bool {
    for _ in 0..(secs * 10) {
        if stop.load(Ordering::SeqCst) {
            return false;
        }
        std::thread::sleep(Duration::from_millis(100));
    }
    !stop.load(Ordering::SeqCst)
}

fn supervise_loop<F>(
    dir: PathBuf,
    cfg: RecorderConfig,
    resolve: F,
    stop: Arc<AtomicBool>,
    restarts: Arc<AtomicU64>,
) where
    F: Fn() -> Result<Option<StreamSource>>,
{
    let mut backoff = 1u64;
    while !stop.load(Ordering::SeqCst) {
        match resolve() {
            Ok(Some(src)) => match start(&src, &dir, &cfg) {
                Ok(mut rec) => {
                    backoff = 1;
                    eprintln!("录制开始 pid={} → {}", rec.pid(), dir.display());
                    loop {
                        std::thread::sleep(Duration::from_millis(500));
                        if stop.load(Ordering::SeqCst) {
                            let _ = rec.stop(&cfg);
                            return;
                        }
                        match rec.try_wait() {
                            Ok(Some(st)) => {
                                eprintln!("录制子进程退出（{st}），准备续录第 {} 次", restarts.load(Ordering::SeqCst) + 1);
                                break;
                            }
                            Ok(None) => {}
                            Err(e) => {
                                eprintln!("等子进程失败: {e:#}");
                                break;
                            }
                        }
                    }
                    restarts.fetch_add(1, Ordering::SeqCst);
                    if let Err(e) = prune(&dir, cfg.extension, &cfg) {
                        eprintln!("清理废段失败: {e:#}");
                    }
                }
                Err(e) => eprintln!("启动 ffmpeg 失败: {e:#}"),
            },
            Ok(None) => {
                eprintln!("当前没开播，10s 后再试");
                if !sleep_interruptible(&stop, 10) {
                    return;
                }
                continue;
            }
            Err(e) => eprintln!("取流地址失败: {e:#}"),
        }
        if !sleep_interruptible(&stop, backoff) {
            return;
        }
        backoff = (backoff * 2).min(30);
    }
}

#[cfg(test)]
mod supervisor_tests {
    use super::*;

    /// 端到端：源放完（=断流）后 Supervisor 必须重新取地址再录，
    /// 并且拿到的是「新的 resolve 结果」而不是复用旧地址。
    #[test]
    fn relaunches_after_stream_ends() {
        if Command::new("ffmpeg").arg("-version").output().is_err() {
            eprintln!("跳过：没有 ffmpeg");
            return;
        }
        let tmp = std::env::temp_dir().join(format!("sup-e2e-{}", std::process::id()));
        let _ = fs::remove_dir_all(&tmp);
        fs::create_dir_all(&tmp).unwrap();

        let src = tmp.join("src.mp4");
        let ok = Command::new("ffmpeg")
            .args(["-y", "-v", "error", "-f", "lavfi", "-i", "testsrc=duration=3:size=160x120:rate=10"])
            .args(["-c:v", "mpeg4"])
            .arg(&src)
            .status()
            .map(|s| s.success())
            .unwrap_or(false);
        assert!(ok, "造测试视频失败");

        let out = tmp.join("out");
        let cfg = RecorderConfig { segment_secs: 2, min_valid_secs: 0.5, ..Default::default() };
        // 第一次给源文件，之后都"没开播" → 必须看到 restarts 涨到 1
        let calls = Arc::new(AtomicU64::new(0));
        let url = src.to_string_lossy().into_owned();
        let c = calls.clone();
        let sup = Supervisor::spawn(out.clone(), cfg, move || {
            let n = c.fetch_add(1, Ordering::SeqCst);
            Ok(if n == 0 { Some(StreamSource { url: url.clone(), headers: vec![] }) } else { None })
        })
        .unwrap();

        let mut restarted = false;
        for _ in 0..150 {
            std::thread::sleep(Duration::from_millis(200));
            // 关键是被"重新 resolve"了（restarts 涨 + resolve 被再次调用），
            // 而不是只退出了子进程。
            if sup.restarts.load(Ordering::SeqCst) >= 1 && calls.load(Ordering::SeqCst) >= 2 {
                restarted = true;
                break;
            }
        }
        sup.stop().unwrap();
        assert!(restarted, "子进程退出后应重新 resolve（restarts 未增长）");
        assert!(calls.load(Ordering::SeqCst) >= 2, "resolve 至少被调两次");
        let _ = fs::remove_dir_all(&tmp);
    }
}
