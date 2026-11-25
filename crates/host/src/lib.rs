//! 工具箱宿主：房间列表（持久化）+ 多房间哨兵 + 录制管理 + 产物索引。
//!
//! 界面和 CLI 都只跟这里说话，不直接碰平台通道。

use anyhow::{Context, Result};
use channel_bili::BiliChannel;
use channel_douyin::DouyinChannel;

/// 抖音通道自己不发请求，全部借道签名宿主（`signer-probe serve`）。
fn signer_base() -> String {
    std::env::var("STUDIO_SIGNER").unwrap_or_else(|_| "http://127.0.0.1:7790".into())
}

/// 抖音通道：有账号先把 cookie 灌进签名宿主，否则整场都是匿名身份。
fn douyin_channel() -> DouyinChannel {
    let dir = studio_account::default_dir();
    let cookie = studio_account::cookie_header_best(&dir, studio_core::Platform::Douyin);
    if cookie.is_empty() {
        return DouyinChannel::new(signer_base());
    }
    DouyinChannel::with_identity(signer_base(), &cookie)
        .unwrap_or_else(|_| DouyinChannel::new(signer_base()))
}

/// B 站通道：库里存了登录 cookie 就带上（高码率、受限房、未打码弹幕都要它）。
fn bili_channel() -> BiliChannel {
    let dir = studio_account::default_dir();
    BiliChannel::with_cookie(studio_account::cookie_header_best(&dir, studio_core::Platform::Bilibili))
}

/// 按平台挑通道。上层不认识平台，只认识这个。
fn channel_for(platform: &str) -> Option<Box<dyn studio_core::Channel>> {
    match platform {
        "bilibili" => Some(Box::new(bili_channel())),
        "douyin" => Some(Box::new(douyin_channel())),
        _ => None,
    }
}
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::Mutex;
use studio_core::{store, Platform, Room};
use std::str::FromStr;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct RoomEntry {
    pub url: String,
    pub platform: String,
    #[serde(default)]
    pub room_id: String,
    #[serde(default)]
    pub host_name: Option<String>,
    #[serde(default)]
    pub title: Option<String>,
    #[serde(default)]
    pub live: bool,
    #[serde(default)]
    pub online: Option<u64>,
    /// 用户是否希望这个房间一开播就录
    #[serde(default)]
    pub auto_record: bool,
    /// 当前是否真的在录
    #[serde(default)]
    pub recording: bool,
    #[serde(default)]
    pub session_dir: Option<String>,
    #[serde(default)]
    pub last_error: Option<String>,
}

#[derive(Debug, Clone, Serialize)]
pub struct SessionInfo {
    pub dir: String,
    pub platform: String,
    pub room_id: String,
    pub started_at: i64,
    pub segments: usize,
    pub bytes: u64,
}

#[derive(Debug, Clone, Serialize)]
pub struct ModuleInfo {
    pub name: String,
    pub title: String,
    pub license: String,
    pub isolation: String,
    pub requires: Vec<String>,
    pub provides: Vec<String>,
    pub blocked: bool,
    pub installed: bool,
    /// 模块自己声明的缺口（`missing`）。非空 = 这个插件没就绪，缺的就是这些。
    /// 必须显示出来：静默跳过比报错更坏，用户会以为它在工作。
    pub missing: Vec<String>,
}

pub struct Host {
    root: PathBuf,
    rooms: Mutex<Vec<RoomEntry>>,
    recs: Mutex<HashMap<String, recorder::Recording>>,
    cfg: recorder::RecorderConfig,
}

impl Host {
    pub fn new(root: impl Into<PathBuf>) -> Result<Self> {
        let root = root.into();
        fs::create_dir_all(&root)?;
        let rooms = load_rooms(&root)?;
        Ok(Self {
            root,
            rooms: Mutex::new(rooms),
            recs: Mutex::new(HashMap::new()),
            cfg: recorder::RecorderConfig::default(),
        })
    }

    pub fn root(&self) -> &Path {
        &self.root
    }

    pub fn snapshot(&self) -> Vec<RoomEntry> {
        self.rooms.lock().unwrap().clone()
    }

    pub fn add(&self, url: &str) -> Result<()> {
        let url = url.trim().to_string();
        if url.is_empty() {
            anyhow::bail!("URL 为空");
        }
        {
            let rooms = self.rooms.lock().unwrap();
            if rooms.iter().any(|r| r.url == url) {
                anyhow::bail!("这个房间已经在列表里了");
            }
        }

        let mut entry = RoomEntry {
            url: url.clone(),
            platform: "other".into(),
            room_id: String::new(),
            host_name: None,
            title: None,
            live: false,
            online: None,
            auto_record: true,
            recording: false,
            session_dir: None,
            last_error: None,
        };

        match platform_of(&url) {
            Platform::Bilibili | Platform::Douyin => {
                // 加的时候就归一化一次，后面探测都走真实 room_id
                let ch: Box<dyn studio_core::Channel> = match platform_of(&url) {
                    Platform::Douyin => Box::new(douyin_channel()),
                    _ => Box::new(bili_channel()),
                };
                match ch.resolve(&url) {
                    Ok(room) => {
                        entry.platform = room.platform.to_string();
                        entry.room_id = room.room_id;
                        entry.host_name = room.host_name;
                        entry.url = room.url;
                    }
                    Err(e) => entry.last_error = Some(format!("解析失败: {e}")),
                }
            }
            other => {
                entry.platform = other.to_string();
                entry.last_error = Some("这个平台的通道还没做".into());
            }
        }

        let mut rooms = self.rooms.lock().unwrap();
        if rooms.iter().any(|r| r.url == entry.url) {
            anyhow::bail!("这个房间已经在列表里了");
        }
        rooms.push(entry);
        save_rooms(&self.root, &rooms)
    }

    pub fn remove(&self, url: &str) -> Result<()> {
        if let Some(rec) = self.recs.lock().unwrap().remove(url) {
            let _ = rec.stop(&self.cfg);
        }
        let mut rooms = self.rooms.lock().unwrap();
        rooms.retain(|r| r.url != url);
        save_rooms(&self.root, &rooms)
    }

    pub fn set_auto_record(&self, url: &str, on: bool) -> Result<()> {
        let mut rooms = self.rooms.lock().unwrap();
        let Some(r) = rooms.iter_mut().find(|r| r.url == url) else {
            anyhow::bail!("没有这个房间");
        };
        r.auto_record = on;
        // 立刻关掉自动录制就顺手停掉正在录的
        let stop = !on;
        let url = url.to_string();
        save_rooms(&self.root, &rooms)?;
        drop(rooms);

        if stop {
            if let Some(rec) = self.recs.lock().unwrap().remove(&url) {
                let _ = rec.stop(&self.cfg);
            }
            let mut rooms = self.rooms.lock().unwrap();
            if let Some(r) = rooms.iter_mut().find(|r| r.url == url) {
                r.recording = false;
            }
            save_rooms(&self.root, &rooms)?;
        }
        Ok(())
    }

    /// 探测所有房间一遍，管录制起停。由外部定时器调用。
    ///
    /// ponytail: 串行探测，单房间 10s 超时的话 20 个房间最坏 200s 一轮。
    /// 房间数上到几十个时改成每房间一个线程或并发池。
    pub fn tick(&self) {
        let urls: Vec<String> = self.snapshot().into_iter().map(|r| r.url).collect();
        for url in urls {
            let snapshot = self.snapshot();
            let Some(entry) = snapshot.iter().find(|r| r.url == url) else { continue };
            let Some(ch) = channel_for(&entry.platform) else {
                continue; // 没有通道的平台，保持原样
            };
            if entry.room_id.is_empty() {
                continue;
            }
            let room = Room {
                platform: entry.platform.parse().unwrap_or(Platform::Other),
                room_id: entry.room_id.clone(),
                url: entry.url.clone(),
                host_id: None,
                host_name: entry.host_name.clone(),
            };
            let auto = entry.auto_record;

            let (live, title, online, err) = match ch.probe(&room) {
                Ok(s) => (s.live, s.title, s.online_count, None),
                Err(e) => (entry.live, entry.title.clone(), entry.online, Some(format!("探测失败: {e}"))),
            };

            let mut started_dir = None;
            if live && auto && !self.recs.lock().unwrap().contains_key(&url) {
                match ch.stream(&room) {
                    Ok(Some(src)) => {
                        let started_at = studio_core::now_secs();
                        let sess = store::open(&self.root, &room, &studio_core::RoomState {
                            live: true, title: title.clone(), online_count: online, started_at: Some(started_at),
                        }, started_at);
                        match sess {
                            Ok(s) => match recorder::start(&src, &s.dir.join("video"), &self.cfg) {
                                Ok(r) => {
                                    started_dir = Some(s.dir.display().to_string());
                                    self.recs.lock().unwrap().insert(url.clone(), r);
                                }
                                Err(e) => {
                                    self.set_err(&url, Some(format!("录制起不来: {e}")));
                                }
                            },
                            Err(e) => self.set_err(&url, Some(format!("建目录失败: {e}"))),
                        }
                    }
                    Ok(None) => self.set_err(&url, Some("取不到流".into())),
                    Err(e) => self.set_err(&url, Some(format!("取流失败: {e}"))),
                }
            }

            let stopping = !live && self.recs.lock().unwrap().contains_key(&url);
            if stopping {
                if let Some(rec) = self.recs.lock().unwrap().remove(&url) {
                    let _ = rec.stop(&self.cfg);
                }
                started_dir = None;
            }

            let mut rooms = self.rooms.lock().unwrap();
            if let Some(r) = rooms.iter_mut().find(|r| r.url == url) {
                r.live = live;
                r.title = title;
                r.online = online;
                r.last_error = err;
                r.recording = self.recs.lock().unwrap().contains_key(&url);
                if let Some(d) = started_dir {
                    r.session_dir = Some(d);
                }
                if !r.recording {
                    r.session_dir = None;
                }
            }
            let _ = save_rooms(&self.root, &rooms);
        }
    }

    fn set_err(&self, url: &str, msg: Option<String>) {
        let mut rooms = self.rooms.lock().unwrap();
        if let Some(r) = rooms.iter_mut().find(|r| r.url == url) {
            r.last_error = msg;
        }
    }

    /// 扫 sessions/ 下的产物。
    pub fn sessions(&self) -> Vec<SessionInfo> {
        let mut out = Vec::new();
        let Ok(platforms) = fs::read_dir(&self.root) else { return out };
        for p in platforms.flatten() {
            let pname = p.file_name().to_string_lossy().to_string();
            if pname.starts_with('.') || pname == "rooms.json" {
                continue;
            }
            let Some(pname) = p.path().is_dir().then_some(pname) else { continue };
            let Ok(rooms) = fs::read_dir(p.path()) else { continue };
            for r in rooms.flatten() {
                let rid = r.file_name().to_string_lossy().to_string();
                let Ok(sessions) = fs::read_dir(r.path()) else { continue };
                for s in sessions.flatten() {
                    let started_at: i64 = s.file_name().to_string_lossy().parse().unwrap_or(0);
                    let video = s.path().join("video");
                    let vids = recorder::segments(&video, "mkv");
                    let vids_mp4 = recorder::segments(&video, "mp4");
                    let all: Vec<PathBuf> = vids.into_iter().chain(vids_mp4).collect();
                    let bytes = all.iter().filter_map(|f| fs::metadata(f).ok()).map(|m| m.len()).sum();
                    out.push(SessionInfo {
                        dir: s.path().display().to_string(),
                        platform: pname.clone(),
                        room_id: rid.clone(),
                        started_at,
                        segments: all.len(),
                        bytes,
                    });
                }
            }
        }
        out.sort_by_key(|s| std::cmp::Reverse(s.started_at));
        out
    }
}

pub fn load_modules(modules_dir: &Path) -> Vec<ModuleInfo> {
    let mut out = Vec::new();
    let Ok(rd) = fs::read_dir(modules_dir) else { return out };
    // 先收集已装的模块名：`requires` 里写的是模块名（隔离型才额外看可执行文件），
    // 单趟扫描会导致"依赖了同目录里另一个插件"被判成缺依赖。
    let mut present: Vec<String> = Vec::new();
    for e in fs::read_dir(modules_dir).into_iter().flatten().flatten() {
        if let Ok(text) = fs::read_to_string(e.path().join("module.json")) {
            if let Ok(v) = serde_json::from_str::<serde_json::Value>(&text) {
                if let Some(n) = v["name"].as_str() {
                    present.push(n.to_string());
                }
            }
        }
    }
    for e in rd.flatten() {
        let Ok(text) = fs::read_to_string(e.path().join("module.json")) else { continue };
        let Ok(m) = serde_json::from_str::<serde_json::Value>(&text) else { continue };
        let license = m["license"].as_str().unwrap_or("UNKNOWN").to_string();
        let reqs: Vec<String> = m["requires"].as_array().map(|a| a.iter().filter_map(|v| v.as_str().map(String::from)).collect()).unwrap_or_default();
        let installed = reqs.iter().all(|r| present.iter().any(|p| p == r) || which(r));
        out.push(ModuleInfo {
            name: m["name"].as_str().unwrap_or("?").to_string(),
            title: m["title"].as_str().unwrap_or("").to_string(),
            blocked: contaminating(&license),
            license,
            isolation: m["isolation"].as_str().unwrap_or("-").to_string(),
            missing: m["missing"]
                .as_array()
                .map(|a| a.iter().filter_map(|v| v.as_str().map(String::from)).collect())
                .unwrap_or_default(),
            requires: reqs,
            provides: m["provides"].as_array().map(|a| a.iter().filter_map(|v| v.as_str().map(String::from)).collect::<Vec<String>>()).unwrap_or_default(),
            installed,
        });
    }
    out.sort_by(|a, b| a.name.cmp(&b.name));
    out
}

pub fn contaminating(license: &str) -> bool {
    let l = license.to_ascii_uppercase();
    l.contains("AGPL") || l.contains("NC") || l.contains("NONCOMMERCIAL") || l.contains("NON-COMMERCIAL")
}

fn which(bin: &str) -> bool {
    std::env::var_os("PATH")
        .map(|paths| std::env::split_paths(&paths).any(|p| p.join(bin).is_file()))
        .unwrap_or(false)
}

fn platform_of(url: &str) -> Platform {
    let u = url.to_ascii_lowercase();
    if u.contains("bilibili.com") || u.contains("b23.tv") {
        Platform::Bilibili
    } else if u.contains("douyin.com") || u.contains("iesdouyin.com") {
        Platform::Douyin
    } else {
        Platform::Other
    }
}

fn load_rooms(root: &Path) -> Result<Vec<RoomEntry>> {
    let p = root.join("rooms.json");
    if !p.exists() {
        return Ok(Vec::new());
    }
    let text = fs::read_to_string(&p).with_context(|| format!("读 {} 失败", p.display()))?;
    Ok(serde_json::from_str(&text).unwrap_or_default())
}

fn save_rooms(root: &Path, rooms: &[RoomEntry]) -> Result<()> {
    let p = root.join("rooms.json");
    fs::write(&p, serde_json::to_vec_pretty(rooms)?)?;
    Ok(())
}

/// 供 CLI 直接用：把一个 URL 平台化。
pub fn parse_platform(s: &str) -> Result<Platform> {
    Platform::from_str(s).map_err(|e| anyhow::anyhow!("{e}"))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rooms_persist_across_reload() {
        let root = std::env::temp_dir().join(format!("host-test-{}", std::process::id()));
        let _ = fs::remove_dir_all(&root);

        let h = Host::new(&root).unwrap();
        assert!(h.snapshot().is_empty());

        // 直接塞一条，绕开网络解析
        {
            let mut rooms = h.rooms.lock().unwrap();
            rooms.push(RoomEntry {
                url: "https://live.bilibili.com/7734200".into(),
                platform: "bilibili".into(),
                room_id: "7734200".into(),
                host_name: Some("测试".into()),
                title: None,
                live: false,
                online: None,
                auto_record: true,
                recording: false,
                session_dir: None,
                last_error: None,
            });
            save_rooms(&h.root, &rooms).unwrap();
        }

        let h2 = Host::new(&root).unwrap();
        assert_eq!(h2.snapshot().len(), 1);
        assert_eq!(h2.snapshot()[0].room_id, "7734200");
        fs::remove_dir_all(&root).unwrap();
    }

    #[test]
    fn platform_detection() {
        assert_eq!(platform_of("https://live.bilibili.com/6"), Platform::Bilibili);
        assert_eq!(platform_of("https://b23.tv/abc"), Platform::Bilibili);
        assert_eq!(platform_of("https://live.douyin.com/123"), Platform::Douyin);
        assert_eq!(platform_of("https://example.com"), Platform::Other);
    }

    #[test]
    fn license_gate_shared_with_cli() {
        assert!(contaminating("AGPL-3.0"));
        assert!(contaminating("NON-COMMERCIAL LEARNING LICENSE 1.1"));
        assert!(!contaminating("MIT"));
        assert!(!contaminating("Apache-2.0"));
    }
}
