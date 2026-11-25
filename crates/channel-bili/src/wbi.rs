//! B 站 wbi 签名。看着像加密，其实是「两张 key 拼起来按固定表打乱 + md5」，
//! 唯一坑是参数要先剔掉 `!'()*` 再百分号编码，顺序不能反。
//!
//! 为什么单独放一个模块：主站接口（空间列表）和直播接口（getDanmuInfo）都要它，
//! 实测少了 w_rid 一律 `-352 风控校验失败`，而 `-352` 看起来像 IP 被封，极容易误判。

use crate::md5::md5_hex;
use anyhow::{anyhow, bail, Result};
use serde_json::Value;
use std::time::{SystemTime, UNIX_EPOCH};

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
pub(crate) fn pct(s: &str) -> String {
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

pub(crate) fn mixin_key(img_key: &str, sub_key: &str) -> String {
    let raw: Vec<char> = format!("{img_key}{sub_key}").chars().collect();
    MIXIN.iter().take(32).filter_map(|i| raw.get(*i).copied()).collect()
}

/// 从 "https://i0.hdslb.com/bfs/wbi/7cd084941338484aae1ad9425b84077c.png" 取文件名
pub(crate) fn key_of(url: &str) -> String {
    url.rsplit('/').next().unwrap_or("").split('.').next().unwrap_or("").to_string()
}

pub fn get_json(agent: &ureq::Agent, url: &str, cookie: &str, referer: &str) -> Result<Value> {
    let mut req = agent.get(url).set("User-Agent", crate::UA).set("Referer", referer);
    if !cookie.is_empty() {
        req = req.set("Cookie", cookie);
    }
    let v: Value = req.call()?.into_json().map_err(|e| anyhow!("响应不是 JSON: {url} ({e})"))?;
    Ok(v)
}

/// 设备指纹 cookie：没有它签名接口几乎必被风控
pub fn buvid_cookie(agent: &ureq::Agent) -> Result<String> {
    let v = get_json(agent, "https://api.bilibili.com/x/frontend/finger/spi", "", "https://www.bilibili.com/")?;
    let (b3, b4) = (v["data"]["b_3"].as_str().unwrap_or(""), v["data"]["b_4"].as_str().unwrap_or(""));
    if b3.is_empty() {
        bail!("取 buvid 失败: {v}");
    }
    Ok(format!("buvid3={b3}; buvid4={b4}"))
}

/// 返回带 `wts` 与 `w_rid` 的查询串（不含 `?`）
pub fn signed_query(agent: &ureq::Agent, cookie: &str, mut params: Vec<(String, String)>) -> Result<String> {
    let nav = get_json(agent, "https://api.bilibili.com/x/web-interface/nav", cookie, "https://www.bilibili.com/")?;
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
            let clean: String = v.chars().filter(|c| !"!'()*".contains(*c)).collect();
            format!("{}={}", pct(k), pct(&clean))
        })
        .collect::<Vec<_>>()
        .join("&");
    let w_rid = md5_hex(format!("{query}{mk}").as_bytes());
    Ok(format!("{query}&w_rid={w_rid}"))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn mixin_key_takes_32_of_64() {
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
