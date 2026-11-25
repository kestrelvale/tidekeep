//! 采集下载引擎层（dl-vod）。
//!
//! 三层里只负责「怎么把字节搬到磁盘」：`Job` 是语义，`VodEngine` 是可插拔实现，
//! 落盘就是「临时候选 → 校验 → 原子改名」，暂时不做 Sink trait
//! （等第二个落点：SMB / 对象存储 — 现在只有一个，抽象是空转）。
//!
//! 直播追流不在这里：它是长连接 + 无限长度 + 地址会过期，语义相反，见 `recorder`。

use anyhow::{anyhow, bail, Context, Result};
use std::fs;
use std::io::{Read, Seek, SeekFrom, Write};
use std::path::{Path, PathBuf};
use std::str::FromStr;
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::Duration;

/// 分片大小。8 MiB 是 YunX 的实测选择：够大所以请求数不多，够小所以慢连接不拖全局。
pub const DEFAULT_CHUNK: u64 = 8 * 1024 * 1024;
pub const DEFAULT_THREADS: usize = 4;
const CHUNK_RETRIES: usize = 3;

/// 一个下载任务。`id` 用于去重（同一 id 同目录 = 同一任务）。
#[derive(Debug, Clone)]
pub struct Job {
    pub id: String,
    pub url: String,
    pub headers: Vec<(String, String)>,
    pub dest: PathBuf,
    /// 已知总长度时可校验；未知就不校验长度（只要求 >0 且能解码）
    pub expect_size: Option<u64>,
}

impl Job {
    pub fn new(id: impl Into<String>, url: impl Into<String>, dest: impl Into<PathBuf>) -> Self {
        Self { id: id.into(), url: url.into(), headers: Vec::new(), dest: dest.into(), expect_size: None }
    }
    pub fn with_headers(mut self, h: Vec<(String, String)>) -> Self {
        self.headers = h;
        self
    }
    pub fn with_size(mut self, n: u64) -> Self {
        self.expect_size = Some(n);
        self
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum EngineKind {
    Auto,
    HttpChunk,
    YtDlp,
}

impl FromStr for EngineKind {
    type Err = anyhow::Error;
    fn from_str(s: &str) -> Result<Self> {
        match s.to_ascii_lowercase().as_str() {
            "auto" | "" => Ok(EngineKind::Auto),
            "http" | "http-chunk" | "chunk" => Ok(EngineKind::HttpChunk),
            "ytdlp" | "yt-dlp" => Ok(EngineKind::YtDlp),
            // 明确拒绝而不是悄悄退化：假选项比没有选项更糟
            "gopeed" => bail!("Gopeed 引擎未接入（GPL-3.0，需外部进程 + 本地 API；P2P 场景再做）"),
            other => bail!("未知下载引擎: {other}（可选 auto / http-chunk / ytdlp）"),
        }
    }
}

impl EngineKind {
    pub fn name(&self) -> &'static str {
        match self {
            EngineKind::Auto => "auto",
            EngineKind::HttpChunk => "http-chunk",
            EngineKind::YtDlp => "ytdlp",
        }
    }
}

pub trait VodEngine: Send + Sync {
    fn name(&self) -> &'static str;
    /// 这个引擎能不能处理该任务（协议/来源判定，不看平台名）
    fn supports(&self, job: &Job) -> bool;
    /// 可用性预检：外部命令缺失要在这里明确报，不许静默失败
    fn ready(&self) -> Result<()>;
    fn fetch(&self, job: &Job) -> Result<PathBuf>;
}

/// 引擎路由。`auto` 只按能力判定，不看平台名。
pub fn pick(kind: EngineKind, job: &Job) -> Result<Box<dyn VodEngine>> {
    let engines: Vec<Box<dyn VodEngine>> = match kind {
        EngineKind::HttpChunk => vec![Box::new(HttpChunk::default())],
        EngineKind::YtDlp => vec![Box::new(YtDlp)],
        EngineKind::Auto => vec![Box::new(HttpChunk::default()), Box::new(YtDlp)],
    };
    let mut last: Option<anyhow::Error> = None;
    for e in engines {
        if !e.supports(job) {
            continue;
        }
        match e.ready() {
            Ok(()) => return Ok(e),
            Err(err) => last = Some(err.context(format!("引擎 {} 未就绪", e.name()))),
        }
    }
    Err(last.unwrap_or_else(|| anyhow!("没有引擎能处理这个任务: {}", job.url)))
}

// ---------------------------------------------------------------------------
// http-chunk：Range 分片 + 断点续传 + 慢连接不加锁的简单并发
// ---------------------------------------------------------------------------

pub struct HttpChunk {
    pub chunk: u64,
    pub threads: usize,
}

impl Default for HttpChunk {
    fn default() -> Self {
        Self { chunk: DEFAULT_CHUNK, threads: DEFAULT_THREADS }
    }
}

impl HttpChunk {
    fn agent() -> ureq::Agent {
        ureq::AgentBuilder::new().timeout_connect(Duration::from_secs(10)).build()
    }

    /// 探长度：先用 1 字节 Range 请求，206 里读 Content-Range 的总长。
    /// 服务器不支持 Range（200）时返回 None → 退化成单流下载。
    fn probe_total(&self, job: &Job) -> Result<Option<u64>> {
        let mut req = Self::agent().get(&job.url);
        for (k, v) in &job.headers {
            req = req.set(k, v);
        }
        let resp = match req.set("Range", "bytes=0-0").call() {
            Ok(r) => r,
            // 416 之类不致命，当作"长度未知"处理
            Err(ureq::Error::Status(416, _)) => return Ok(None),
            Err(e) => return Err(e).with_context(|| format!("探测失败: {}", job.url)),
        };
        if resp.status() != 206 {
            return Ok(None);
        }
        let cr = resp.header("content-range").unwrap_or_default().to_string();
        // "bytes 0-0/12345"
        let total = cr.rsplit('/').next().and_then(|s| s.trim().parse::<u64>().ok());
        Ok(total.filter(|n| *n > 0))
    }

    fn part_dir(dest: &Path) -> PathBuf {
        let name = dest.file_name().map(|s| s.to_string_lossy().to_string()).unwrap_or_default();
        dest.with_file_name(format!(".{name}.part"))
    }

    /// 单流下载（服务器不支持 Range，或长度未知）
    fn fetch_single(&self, job: &Job) -> Result<PathBuf> {
        let tmp = job.dest.with_extension("tmp");
        if let Some(p) = tmp.parent() {
            fs::create_dir_all(p).ok();
        }
        let mut req = Self::agent().get(&job.url);
        for (k, v) in &job.headers {
            req = req.set(k, v);
        }
        let resp = req.call().with_context(|| format!("下载失败: {}", job.url))?;
        let mut out = fs::File::create(&tmp)?;
        let n = std::io::copy(&mut resp.into_reader(), &mut out).context("写盘失败")?;
        out.flush()?;
        if n == 0 {
            let _ = fs::remove_file(&tmp);
            bail!("下载到 0 字节: {}", job.url);
        }
        fs::rename(&tmp, &job.dest)?;
        Ok(job.dest.clone())
    }

    fn fetch_chunk(&self, job: &Job, dir: &Path, idx: u64, start: u64, end: u64) -> Result<()> {
        let path = dir.join(format!("{idx}"));
        let want = end - start + 1;
        if let Ok(m) = fs::metadata(&path) {
            if m.len() == want {
                return Ok(()); // 已完成分片，续传跳过
            }
        }
        let mut attempt = 0;
        loop {
            attempt += 1;
            let mut req = Self::agent().get(&job.url);
            for (k, v) in &job.headers {
                req = req.set(k, v);
            }
            let res = req.set("Range", &format!("bytes={start}-{end}")).call().and_then(|resp| {
                let mut f = fs::File::create(&path)?;
                let got = std::io::copy(&mut resp.into_reader(), &mut f)?;
                Ok(got)
            });
            match res {
                Ok(got) if got == want => return Ok(()),
                Ok(got) => {
                    let _ = fs::remove_file(&path);
                    if attempt >= CHUNK_RETRIES {
                        bail!("分片 {idx} 长度不符: 期望 {want} 实得 {got}");
                    }
                }
                Err(e) => {
                    if attempt >= CHUNK_RETRIES {
                        return Err(e).with_context(|| format!("分片 {idx} 重试 {attempt} 次仍失败"));
                    }
                    std::thread::sleep(Duration::from_millis(300 * attempt as u64));
                }
            }
        }
    }
}

impl VodEngine for HttpChunk {
    fn name(&self) -> &'static str {
        "http-chunk"
    }

    fn supports(&self, job: &Job) -> bool {
        let u = job.url.as_str();
        u.starts_with("http://") || u.starts_with("https://")
    }

    fn ready(&self) -> Result<()> {
        Ok(())
    }

    fn fetch(&self, job: &Job) -> Result<PathBuf> {
        if let Ok(m) = fs::metadata(&job.dest) {
            let done = m.len() > 0 && job.expect_size.map(|n| n == m.len()).unwrap_or(true);
            if done {
                return Ok(job.dest.clone()); // 幂等
            }
        }
        if let Some(p) = job.dest.parent() {
            fs::create_dir_all(p).with_context(|| format!("建目录失败: {}", p.display()))?;
        }
        let Some(total) = self.probe_total(job)? else {
            return self.fetch_single(job);
        };
        let dir = Self::part_dir(&job.dest);
        fs::create_dir_all(&dir)?;

        let nchunks = total.div_ceil(self.chunk);
        let threads = self.threads.max(1).min(nchunks.max(1) as usize);
        let next = AtomicU64::new(0);
        let result: std::sync::Mutex<Option<anyhow::Error>> = std::sync::Mutex::new(None);

        std::thread::scope(|s| {
            for _ in 0..threads {
                s.spawn(|| loop {
                    let i = next.fetch_add(1, Ordering::SeqCst);
                    if i >= nchunks {
                        break;
                    }
                    let start = i * self.chunk;
                    let end = (start + self.chunk - 1).min(total - 1);
                    if let Err(e) = self.fetch_chunk(job, &dir, i, start, end) {
                        let mut slot = result.lock().unwrap();
                        if slot.is_none() {
                            *slot = Some(e);
                        }
                        break;
                    }
                });
            }
        });
        if let Some(e) = result.into_inner().unwrap() {
            return Err(e);
        }

        // 合并：按序号写入临时文件，校验长度后原子改名
        let tmp = job.dest.with_extension("tmp");
        {
            let mut out = fs::File::create(&tmp)?;
            for i in 0..nchunks {
                let mut f = fs::File::open(dir.join(format!("{i}")))?;
                std::io::copy(&mut f, &mut out)?;
            }
            out.flush()?;
        }
        let got = fs::metadata(&tmp)?.len();
        if got != total {
            let _ = fs::remove_file(&tmp);
            bail!("合并后长度不符: 期望 {total} 实得 {got}");
        }
        fs::rename(&tmp, &job.dest)?;
        let _ = fs::remove_dir_all(&dir);
        Ok(job.dest.clone())
    }
}

// ---------------------------------------------------------------------------
// ytdlp：外部命令兜底。1752 个 extractor，但慢、易碎，所以只当兜底。
// ---------------------------------------------------------------------------

pub struct YtDlp;

impl YtDlp {
    fn bin() -> String {
        std::env::var("STUDIO_YTDLP").unwrap_or_else(|_| "yt-dlp".to_string())
    }
}

impl VodEngine for YtDlp {
    fn name(&self) -> &'static str {
        "ytdlp"
    }

    fn supports(&self, job: &Job) -> bool {
        let u = job.url.as_str();
        u.starts_with("http://") || u.starts_with("https://") || u.starts_with("magnet:")
    }

    fn ready(&self) -> Result<()> {
        let out = std::process::Command::new(Self::bin()).arg("--version").output().map_err(|e| {
            anyhow!("yt-dlp 不可用（{}）：{}。装法：pip install \"yt-dlp[default]\"", Self::bin(), e)
        })?;
        if !out.status.success() {
            bail!("yt-dlp --version 失败: {}", String::from_utf8_lossy(&out.stderr).trim());
        }
        Ok(())
    }

    fn fetch(&self, job: &Job) -> Result<PathBuf> {
        if let Some(p) = job.dest.parent() {
            fs::create_dir_all(p).ok();
        }
        if fs::metadata(&job.dest).map(|m| m.len() > 0).unwrap_or(false) {
            return Ok(job.dest.clone());
        }
        let mut cmd = std::process::Command::new(Self::bin());
        cmd.arg("-f").arg("bv*+ba/b").arg("--no-playlist").arg("--no-progress").arg("--newline");
        for (k, v) in &job.headers {
            cmd.arg("--add-header").arg(format!("{k}: {v}"));
        }
        cmd.arg("-o").arg(&job.dest).arg(&job.url);
        let out = cmd.output().context("启动 yt-dlp 失败")?;
        if !out.status.success() || !job.dest.exists() {
            bail!("yt-dlp 失败: {}", String::from_utf8_lossy(&out.stderr).trim());
        }
        Ok(job.dest.clone())
    }
}

/// 便捷入口：一步下载。`EngineKind::Auto` 先试内置分片，不可用再退 yt-dlp。
pub fn download(job: &Job, kind: EngineKind) -> Result<PathBuf> {
    pick(kind, job)?.fetch(job)
}

/// 从文件读取一段（测试与续传校验共用）。
pub(crate) fn read_at(path: &Path, start: u64, len: u64) -> Result<Vec<u8>> {
    let mut f = fs::File::open(path)?;
    f.seek(SeekFrom::Start(start))?;
    let mut buf = vec![0u8; len as usize];
    let n = f.read(&mut buf)?;
    buf.truncate(n);
    Ok(buf)
}

// 让 `Write` 的引入在只用到 fs::write 的编译单元里也有意义（避免 unused 警告）
#[allow(dead_code)]
fn _touch_write(p: &Path, b: &[u8]) -> std::io::Result<()> {
    let mut f = fs::File::create(p)?;
    f.write_all(b)
}
