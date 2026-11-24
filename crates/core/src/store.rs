//! 落盘布局。一场直播一个目录，目录名本身就是 session id，天然幂等：
//! 进程崩了重跑同一个房间，拿回的是同一个目录，接着往里写就是断点续跑。
//!
//! ```text
//! <root>/<platform>/<room_id>/<started_at>/
//!     meta.json       Room + RoomState 快照
//!     video/          ffmpeg 切片
//!     danmaku.jsonl   每行一条 {t, uid, name, text}
//!     stats.jsonl     每行一条 {t, online_count}
//!     transcript.jsonl
//! ```

use crate::{Room, RoomState};
use std::fs::{self, OpenOptions};
use std::io::Write;
use std::path::{Path, PathBuf};

pub struct Session {
    pub dir: PathBuf,
    pub room: Room,
    pub started_at: i64,
}

/// 打开（或续上）一场直播的目录。只建目录 + 补 meta.json，不动已有产物。
pub fn open(root: &Path, room: &Room, state: &RoomState, started_at: i64) -> anyhow::Result<Session> {
    let dir = root
        .join(room.platform.to_string())
        .join(&room.room_id)
        .join(started_at.to_string());

    for sub in ["video", ""] {
        fs::create_dir_all(dir.join(sub))?;
    }

    let meta = dir.join("meta.json");
    if !meta.exists() {
        let payload = serde_json::json!({ "room": room, "state": state, "started_at": started_at });
        fs::write(&meta, serde_json::to_vec_pretty(&payload)?)?;
    }

    Ok(Session { dir, room: room.clone(), started_at })
}

impl Session {
    pub fn path(&self, name: &str) -> PathBuf {
        self.dir.join(name)
    }

    /// 往 jsonl 产物里追一行。一次 write 一行，进程被杀最多丢最后半行。
    pub fn append_jsonl(&self, name: &str, value: &serde_json::Value) -> anyhow::Result<()> {
        let mut line = serde_json::to_vec(value)?;
        line.push(b'\n');
        let mut f = OpenOptions::new().create(true).append(true).open(self.path(name))?;
        f.write_all(&line)?;
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::Platform;

    fn room() -> Room {
        Room {
            platform: Platform::Bilibili,
            room_id: "7734200".into(),
            url: "https://live.bilibili.com/6".into(),
            host_id: None,
            host_name: None,
        }
    }

    #[test]
    fn layout_is_idempotent() {
        let root = std::env::temp_dir().join(format!("studio-test-{}", std::process::id()));
        let _ = fs::remove_dir_all(&root);
        let state = RoomState { live: true, title: Some("t".into()), online_count: Some(1), started_at: Some(100) };

        let a = open(&root, &room(), &state, 100).unwrap();
        assert!(a.dir.ends_with("bilibili/7734200/100"));
        assert!(a.dir.join("video").is_dir());
        a.append_jsonl("stats.jsonl", &serde_json::json!({"t":1,"online_count":1})).unwrap();

        // 重跑：同一目录，meta 不被覆盖，已有产物还在
        let b = open(&root, &room(), &state, 100).unwrap();
        assert_eq!(a.dir, b.dir);
        b.append_jsonl("stats.jsonl", &serde_json::json!({"t":2,"online_count":2})).unwrap();
        let text = fs::read_to_string(b.path("stats.jsonl")).unwrap();
        assert_eq!(text.lines().count(), 2);

        fs::remove_dir_all(&root).unwrap();
    }
}
