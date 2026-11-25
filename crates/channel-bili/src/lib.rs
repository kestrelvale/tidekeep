//! B 站直播通道。只用公开的 web 接口，不需要登录态就能探测和取流；
//! 高码率/部分限制房需要带 cookie，那是后续 `account` 字段要解决的问题。
//!
//! 已知接口（2026-11 实测）：
//!   room/v1/Room/get_info?room_id=      → live_status / online / title / live_time / uid
//!   live_user/v1/UserInfo/get_anchor_in_room?roomid= → uname
//!   room/v1/Room/playUrl?cid=&platform=web&qn= → data.durl[0].url（flv）
//!
//! `Room/get_info` 传短号会直接返回真实 room_id，所以 resolve 就是「调一次再读回来」。

use anyhow::{anyhow, Context};
use serde_json::Value;
use std::time::Duration;
use studio_core::{Channel, Platform, Room, RoomState, StreamSource};

mod collect;
pub mod md5;
pub mod wbi;

pub(crate) const UA: &str = "Mozilla/5.0 (Macintosh; Intel Mac OS X 10_15_7) AppleWebKit/537.36 \
                  (KHTML, like Gecko) Chrome/131.0.0.0 Safari/537.36";
const REFERER: &str = "https://live.bilibili.com/";

pub struct BiliChannel {
    agent: ureq::Agent,
    /// 登录 cookie（`SESSDATA=..; bili_jct=..`）。空 = 匿名身份，公开接口照样打得动，
    /// 但高码率流、受限房、未登录弹幕打码这些只有登录态才正常。
    cookie: String,
}

impl Default for BiliChannel {
    fn default() -> Self {
        Self::new()
    }
}

impl BiliChannel {
    pub fn new() -> Self {
        Self::with_cookie("")
    }

    /// 带登录态构造。cookie 从 `studio login bili` 存下来的账号里取。
    pub fn with_cookie(cookie: impl Into<String>) -> Self {
        let agent = ureq::AgentBuilder::new()
            .timeout(Duration::from_secs(10))
            // ponytail: 单连接阻塞请求，够一个人在后台轮询几十个房间；上到几百个房间时换并发池
            .build();
        Self { agent, cookie: cookie.into() }
    }

    /// 登录 cookie 往后拼，别覆盖匿名 buvid——两者缺一都可能被风控。
    pub(crate) fn merge_cookie(&self, extra: &str) -> String {
        match (self.cookie.trim(), extra.trim()) {
            ("", e) => e.to_string(),
            (c, "") => c.to_string(),
            (c, e) => format!("{c}; {e}"),
        }
    }

    pub fn cookie(&self) -> &str {
        &self.cookie
    }

    fn get_json(&self, url: &str) -> anyhow::Result<Value> {
        let mut req = self
            .agent
            .get(url)
            .set("User-Agent", UA)
            .set("Referer", REFERER);
        if !self.cookie.is_empty() {
            req = req.set("Cookie", &self.cookie);
        }
        let v: Value = req
            .call()
            .with_context(|| format!("请求失败: {url}"))?
            .into_json()
            .with_context(|| format!("响应不是 JSON: {url}"))?;
        Ok(v)
    }

    /// 短号 → 真实房间号，顺带把状态一次取全。
    fn info(&self, room_ref: &str) -> anyhow::Result<RoomState> {
        let url = format!("https://api.live.bilibili.com/room/v1/Room/get_info?room_id={room_ref}");
        let v = self.get_json(&url)?;
        if v["code"].as_i64() != Some(0) {
            return Err(anyhow!("get_info 返回错误: code={} msg={}", v["code"], v["message"]));
        }
        let d = &v["data"];
        Ok(RoomState {
            // 0=未开播 1=直播中 2=轮播；轮播不是直播
            live: d["live_status"].as_i64() == Some(1),
            title: d["title"].as_str().map(str::to_owned),
            online_count: d["online"].as_u64(),
            started_at: d["live_time"].as_str().and_then(parse_cn_time),
        })
    }

    fn real_room_id(&self, room_ref: &str) -> anyhow::Result<String> {
        let url = format!("https://api.live.bilibili.com/room/v1/Room/get_info?room_id={room_ref}");
        let v = self.get_json(&url)?;
        match v["data"]["room_id"].as_i64() {
            Some(id) if id > 0 => Ok(id.to_string()),
            _ => Err(anyhow!("房间 {room_ref} 不存在: code={}", v["code"])),
        }
    }

    fn anchor_name(&self, real_room_id: &str) -> Option<String> {
        let url = format!(
            "https://api.live.bilibili.com/live_user/v1/UserInfo/get_anchor_in_room?roomid={real_room_id}"
        );
        self.get_json(&url).ok()?["data"]["info"]["uname"]
            .as_str()
            .map(str::to_owned)
    }
}

impl Channel for BiliChannel {
    fn platform(&self) -> Platform {
        Platform::Bilibili
    }

    fn resolve(&self, url: &str) -> anyhow::Result<Room> {
        // b23.tv 短链要先跟一次跳转拿到真实地址
        let expanded = if url.contains("b23.tv") || url.contains("bili2233.cn") {
            let resp = self
                .agent
                .get(url)
                .set("User-Agent", UA)
                .call()
                .with_context(|| format!("短链展开失败: {url}"))?;
            resp.get_url().to_string()
        } else {
            url.to_string()
        };

        let short = room_ref(&expanded).ok_or_else(|| anyhow!("不是直播间地址: {url}"))?;
        let room_id = self.real_room_id(&short)?;
        Ok(Room {
            platform: Platform::Bilibili,
            host_name: self.anchor_name(&room_id),
            host_id: None,
            url: format!("https://live.bilibili.com/{room_id}"),
            room_id,
        })
    }

    fn probe(&self, room: &Room) -> anyhow::Result<RoomState> {
        self.info(&room.room_id)
    }

    fn stream(&self, room: &Room) -> anyhow::Result<Option<StreamSource>> {
        let url = format!(
            "https://api.live.bilibili.com/room/v1/Room/playUrl?cid={}&platform=web&qn=10000",
            room.room_id
        );
        let v = self.get_json(&url)?;
        // 未开播时 playUrl 返回错误码或空 durl，这不是异常
        let Some(u) = v["data"]["durl"][0]["url"].as_str() else {
            return Ok(None);
        };
        Ok(Some(StreamSource {
            url: u.to_string(),
            headers: vec![
                ("User-Agent".into(), UA.into()),
                ("Referer".into(), REFERER.into()),
            ],
        }))
    }
}

/// 从直播间 URL 里抠出房间号（可能是短号，交给 get_info 归一）。
/// 认这几种：`live.bilibili.com/7734200`、`.../blanc/7734200`、`.../h5/7734200`、带 query/fragment。
/// 必须校验域名——`space.bilibili.com/50329118` 的最后一段也是纯数字，但那是用户 ID 不是房间。
fn room_ref(url: &str) -> Option<String> {
    let path = url.split(['?', '#']).next()?;
    let (host, rest) = path.split("://").nth(1)?.split_once('/')?;
    if host != "live.bilibili.com" {
        return None;
    }
    let seg = rest.split('/').rev().find(|s| !s.is_empty())?;
    if !seg.chars().all(|c| c.is_ascii_digit()) {
        return None; // 落到 /p/eden/area-tags 这类页面，不是房间
    }
    Some(seg.to_string())
}

/// "2026-11-14 10:25:51"（北京时间）→ unix 秒。
/// 手搓而不引 chrono：只要这一个格式，且必须在测试里钉死时区行为。
fn parse_cn_time(s: &str) -> Option<i64> {
    let (date, time) = s.split_once(' ')?;
    let mut d = date.split('-');
    let y: i64 = d.next()?.parse().ok()?;
    let mo: i64 = d.next()?.parse().ok()?;
    let da: i64 = d.next()?.parse().ok()?;
    let mut t = time.split(':');
    let h: i64 = t.next()?.parse().ok()?;
    let mi: i64 = t.next()?.parse().ok()?;
    let se: i64 = t.next()?.parse().ok()?;

    // Howard Hinnant days_from_civil
    let y2 = if mo <= 2 { y - 1 } else { y };
    let era = if y2 >= 0 { y2 } else { y2 - 399 } / 400;
    let yoe = y2 - era * 400;
    let mp = (mo + 9) % 12;
    let doy = (153 * mp + 2) / 5 + da - 1;
    let doe = yoe * 365 + yoe / 4 - yoe / 100 + doy;
    let days = era * 146097 + doe - 719468;

    Some(days * 86400 + h * 3600 + mi * 60 + se - 8 * 3600) // 北京时间固定 UTC+8
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn room_ref_accepts_real_urls() {
        assert_eq!(room_ref("https://live.bilibili.com/7734200").as_deref(), Some("7734200"));
        assert_eq!(room_ref("https://live.bilibili.com/6?spm=333").as_deref(), Some("6"));
        assert_eq!(room_ref("https://live.bilibili.com/blanc/7734200").as_deref(), Some("7734200"));
        assert_eq!(room_ref("https://live.bilibili.com/h5/21452505#/").as_deref(), Some("21452505"));
    }

    #[test]
    fn room_ref_rejects_non_room_pages() {
        assert_eq!(room_ref("https://live.bilibili.com/p/eden/area-tags"), None);
        assert_eq!(room_ref("https://space.bilibili.com/50329118"), None);
        assert_eq!(room_ref("not a url"), None);
    }

    #[test]
    fn cn_time_matches_beijing_offset() {
        // 基准由 `date -j -f "%Y-%m-%d %H:%M:%S" "2026-11-14 10:25:51" +%s` 给出
        assert_eq!(parse_cn_time("2026-11-14 10:25:51"), Some(1794623151));
        assert_eq!(parse_cn_time("1970-01-01 08:00:00"), Some(0));
        assert_eq!(parse_cn_time("bad"), None);
    }
}
