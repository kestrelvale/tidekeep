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
}

impl Default for RecorderConfig {
    fn default() -> Self {
        Self { segment_secs: 1800, min_valid_secs: 25.0, extension: "mkv", read_timeout_secs: 30 }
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
    cmd.arg("-hide_banner")
        .arg("-nostdin")
        .arg("-loglevel")
        .arg("error")
        .arg("-rw_timeout")
        .arg((cfg.read_timeout_secs * 1_000_000).to_string());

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
        .stdin(Stdio::null())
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
