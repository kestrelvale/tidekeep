//! B 站内容采集（第二类插件：直接内容采集）。
//!
//! 与直播通道分开：这里要的是「一次取完的作品列表」，走的是主站 API 而不是 live API。
//! 两条路的风控强度不同（主站有 wbi 签名 + IP 频控），所以状态也分开管。
//!
//! 实测（2026-11，本机 IP）：
//!   /x/web-interface/view?bvid=             → 可用，能拿 cid / 统计
//!   /x/player/playurl?bvid=&cid=&qn=64      → 可用，durl[0].url（带 Referer 可下）
//!   /x/space/arc/search（无 wbi）            → code -799 请求过于频繁
//!   /x/space/wbi/arc/search（手工 wbi）      → code -352 风控校验失败（本机 IP 已被计数）
//! 所以：单视频必达；空间列表按官方 wbi 流程实现，失败时把 -352/-799 原样报给用户。

use crate::md5::md5_hex;
use crate::BiliChannel;
use anyhow::{anyhow, bail, Result};
use serde_json::Value;
use studio_core::{Collector, Content, Platform, StreamSource};
use std::time::{SystemTime, UNIX_EPOCH};

const WWW_REFERER: &str = "https://www.bilibili.com/";

/// wbi 混淆表（官方前端写死，64 项）
const MIXIN: [usize; 64] = [
    46, 47, 18, 2, 53, 8, 23, 32, 15, 50, 10, 31, 58, 3, 45, 35, 27, 43, 5, 49, 33, 9, 42, 19, 29,
    28, 14, 39, 12, 38, 41, 13, 37, 48, 7, 16, 24, 55, 40, 61, 26, 17, 0, 1, 60, 51, 30, 4, 22, 25,
    54, 21, 56, 59, 6, 63, 57, 62, 11, 36, 20, 34, 44, 52,
];

fn now() -> u64 {
    SystemTime::now().duration_since(UNIX_EPOCH).map(|d| d.as_secs()).unwrap_or(0)
}

/// 百分号编码（RFC 3986 unreserved 之外全编）
fn pct(s: &str) -> String {
    let mut out = String::with_capacity(s.len() * 3);
    for b in s.as_bytes() {
        match b {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'_' | b'.' | b'~' => {
                out.push(*b as char)
            }
            _ => out.push_str(&format!("%{b:02X}")),
        }
    }
    out
}

fn mixin_key(img_key: &str, sub_key: &str) -> String {
    let raw: Vec<char> = format!("{img_key}{sub_key}").chars().collect();
    MIXIN.iter().take(32).filter_map(|i| raw.get(*i).copied()).collect()
}

/// 从 "https://i0.hdslb.com/bfs/wbi/7cd084941338484aae1ad9425b84077c.png" 取文件名
fn key_of(url: &str) -> String {
    url.rsplit('/').next().unwrap_or("").split('.').next().unwrap_or("").to_string()
}

fn extract_bvid(input: &str) -> Option<String> {
    let idx = input.find("BV")?;
    let tail: String = input[idx..].chars().take(12).collect();
    let ok = tail.len() == 12 && tail[2..].chars().all(|c| c.is_ascii_alphanumeric());
    ok.then_some(tail)
}

fn extract_mid(input: &str) -> Option<String> {
    let idx = input.find("space.bilibili.com/")?;
    let tail = &input[idx + "space.bilibili.com/".len()..];
    let digits: String = tail.chars().take_while(|c| c.is_ascii_digit()).collect();
    (!digits.is_empty()).then_some(digits)
}

/// "12:34" / "1:02:03" → 毫秒
fn parse_len_ms(s: &str) -> u64 {
    let mut secs = 0u64;
    for part in s.split(':') {
        secs = secs * 60 + part.trim().parse::<u64>().unwrap_or(0);
    }
    secs * 1000
}

impl BiliChannel {
    /// 带 cookie 的主站请求（wbi 签名要用 buvid cookie，否则更容易被 -352）
    fn www_json(&self, url: &str, cookie: &str) -> Result<Value> {
        let mut req = self.agent.get(url).set("User-Agent", crate::UA).set("Referer", WWW_REFERER);
        if !cookie.is_empty() {
            req = req.set("Cookie", cookie);
        }
        let v: Value = req.call()?.into_json().map_err(|e| anyhow!("响应不是 JSON: {url} ({e})"))?;
        Ok(v)
    }

    /// 设备指纹 cookie：没有它 wbi 接口几乎必被风控
    fn buvid(&self) -> Result<String> {
        let v = self.www_json("https://api.bilibili.com/x/frontend/finger/spi", "")?;
        let d = &v["data"];
        let b3 = d["b_3"].as_str().unwrap_or("");
        let b4 = d["b_4"].as_str().unwrap_or("");
        if b3.is_empty() {
            bail!("取 buvid 失败: {}", v);
        }
        Ok(format!("buvid3={b3}; buvid4={b4}"))
    }

    /// wbi 签名：nav 拿两张 key → 混淆成 mixin_key → 参数排序编码 → 拼 wts → md5
    fn wbi_query(&self, cookie: &str, mut params: Vec<(String, String)>) -> Result<String> {
        let nav = self.www_json("https://api.bilibili.com/x/web-interface/nav", cookie)?;
        let img = key_of(nav["data"]["wbi_img"]["img_url"].as_str().unwrap_or(""));
        let sub = key_of(nav["data"]["wbi_img"]["sub_url"].as_str().unwrap_or(""));
        if img.is_empty() || sub.is_empty() {
            bail!("拿不到 wbi key（nav 返回 code={}），通常是 IP 被风控", nav["code"]);
        }
        let mk = mixin_key(&img, &sub);
        params.push(("wts".into(), now().to_string()));
        params.sort();
        let query = params
            .iter()
            .map(|(k, v)| {
                // 官方要求：value 先剔掉 !'()* 再编码
                let clean: String = v.chars().filter(|c| !"!'()*".contains(*c)).collect();
                format!("{}={}", pct(k), pct(&clean))
            })
            .collect::<Vec<_>>()
            .join("&");
        let w_rid = md5_hex(format!("{query}{mk}").as_bytes());
        Ok(format!("{query}&w_rid={w_rid}"))
    }

    fn space_videos(&self, mid: &str, limit: usize) -> Result<Vec<Content>> {
        let cookie = self.buvid().unwrap_or_default();
        let mut out: Vec<Content> = Vec::new();
        let mut pn = 1;
        while out.len() < limit && pn <= 20 {
            let q = self.wbi_query(
                &cookie,
                vec![
                    ("mid".into(), mid.to_string()),
                    ("ps".into(), "30".into()),
                    ("pn".into(), pn.to_string()),
                    ("order".into(), "pubdate".into()),
                    ("platform".into(), "web".into()),
                    ("web_location".into(), "1550101".into()),
                ],
            )?;
            let url = format!("https://api.bilibili.com/x/space/wbi/arc/search?{q}");
            let v = self.www_json(&url, &cookie)?;
            let code = v["code"].as_i64().unwrap_or(-1);
            if code != 0 {
                bail!(
                    "B 站空间列表返回 code={code} msg={}（-352/-799 是风控，需换 IP 或带登录 cookie）",
                    v["message"].as_str().unwrap_or("")
                );
            }
            let vlist = v["data"]["list"]["vlist"].as_array().cloned().unwrap_or_default();
            if vlist.is_empty() {
                break;
            }
            for it in &vlist {
                let bvid = it["bvid"].as_str().unwrap_or("").to_string();
                if bvid.is_empty() {
                    continue;
                }
                let mut c = Content::new(Platform::Bilibili, bvid);
                c.title = it["title"].as_str().unwrap_or("").to_string();
                c.created_at = it["created"].as_i64().unwrap_or(0);
                c.duration_ms = parse_len_ms(it["length"].as_str().unwrap_or("0"));
                c.play = it["play"].as_u64().unwrap_or(0);
                c.comment = it["comment"].as_u64().unwrap_or(0);
                c.cover = it["pic"].as_str().map(|s| s.to_string());
                out.push(c);
            }
            if vlist.len() < 30 {
                break;
            }
            pn += 1;
        }
        out.truncate(limit);
        Ok(out)
    }

    fn one_video(&self, bvid: &str) -> Result<Content> {
        let url = format!("https://api.bilibili.com/x/web-interface/view?bvid={bvid}");
        let v = self.www_json(&url, "")?;
        if v["code"].as_i64() != Some(0) {
            bail!("view 返回 code={} msg={}", v["code"], v["message"]);
        }
        let d = &v["data"];
        let mut c = Content::new(Platform::Bilibili, bvid);
        c.title = d["title"].as_str().unwrap_or("").to_string();
        c.created_at = d["pubdate"].as_i64().unwrap_or(0);
        c.duration_ms = d["duration"].as_u64().unwrap_or(0) * 1000;
        c.cover = d["pic"].as_str().map(|s| s.to_string());
        c.play = d["stat"]["view"].as_u64().unwrap_or(0);
        c.like = d["stat"]["like"].as_u64().unwrap_or(0);
        c.comment = d["stat"]["reply"].as_u64().unwrap_or(0);
        c.share = d["stat"]["share"].as_u64().unwrap_or(0);
        c.collect = d["stat"]["favorite"].as_u64().unwrap_or(0);
        Ok(c)
    }
}

impl Collector for BiliChannel {
    fn platform(&self) -> Platform {
        Platform::Bilibili
    }

    fn collect(&self, input: &str, limit: usize) -> Result<Vec<Content>> {
        if let Some(bvid) = extract_bvid(input) {
            return Ok(vec![self.one_video(&bvid)?]);
        }
        match extract_mid(input) {
            Some(mid) => self.space_videos(&mid, limit),
            None => bail!("不是 B 站作者主页或视频链接：{input}"),
        }
    }

    fn direct(&self, content: &Content) -> Result<Option<StreamSource>> {
        let bvid = content.id.as_str();
        let v = self.www_json(&format!("https://api.bilibili.com/x/web-interface/view?bvid={bvid}"), "")?;
        // 合集里的分 P 取第一 P；cid 是 playurl 的必需参数
        let cid = v["data"]["cid"].as_u64().or_else(|| v["data"]["pages"][0]["cid"].as_u64());
        let Some(cid) = cid else { return Ok(None) };
        let url = format!(
            "https://api.bilibili.com/x/player/playurl?bvid={bvid}&cid={cid}&qn=64&fnval=0"
        );
        let p = self.www_json(&url, "")?;
        let Some(durl) = p["data"]["durl"][0]["url"].as_str() else { return Ok(None) };
        Ok(Some(StreamSource {
            url: durl.to_string(),
            headers: vec![
                ("User-Agent".into(), crate::UA.into()),
                ("Referer".into(), WWW_REFERER.into()),
            ],
        }))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn bvid_and_mid_extraction() {
        assert_eq!(extract_bvid("https://www.bilibili.com/video/BV1GJ411x7h7"), Some("BV1GJ411x7h7".into()));
        assert_eq!(extract_bvid("BV1GJ411x7h7"), Some("BV1GJ411x7h7".into()));
        assert_eq!(extract_bvid("https://space.bilibili.com/50329118"), None);
        assert_eq!(extract_mid("https://space.bilibili.com/50329118?spm=1"), Some("50329118".into()));
        assert_eq!(extract_mid("https://live.bilibili.com/6"), None);
    }

    #[test]
    fn length_parsing() {
        assert_eq!(parse_len_ms("12:34"), 754_000);
        assert_eq!(parse_len_ms("1:02:03"), 3_723_000);
        assert_eq!(parse_len_ms("0"), 0);
    }

    #[test]
    fn mixin_key_takes_32_of_64() {
        // 混淆表前 32 项互不重复，取出来刚好 32 个字符
        let key = mixin_key(&"a".repeat(32), &"b".repeat(32));
        assert_eq!(key.chars().count(), 32);
        let mut sorted: Vec<usize> = MIXIN[..32].to_vec();
        sorted.sort();
        sorted.dedup();
        assert_eq!(sorted.len(), 32, "混淆表前 32 项应互不相同");
    }

    #[test]
    fn pct_encodes_non_unreserved() {
        assert_eq!(pct("abc-_.~"), "abc-_.~");
        assert_eq!(pct("a b"), "a%20b");
        assert_eq!(pct("中"), "%E4%B8%AD");
    }
}
