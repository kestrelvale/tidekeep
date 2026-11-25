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

use crate::BiliChannel;
use anyhow::{bail, Result};
use serde_json::Value;
use studio_core::{Collector, Content, Platform, StreamSource};

use crate::wbi::{buvid_cookie, get_json as wbi_get, signed_query};
const WWW_REFERER: &str = "https://www.bilibili.com/";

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
    fn www_json(&self, url: &str, cookie: &str) -> Result<Value> {
        wbi_get(&self.agent, url, cookie, WWW_REFERER)
    }

    fn buvid(&self) -> Result<String> {
        buvid_cookie(&self.agent)
    }

    fn wbi_query(&self, cookie: &str, params: Vec<(String, String)>) -> Result<String> {
        signed_query(&self.agent, cookie, params)
    }

    fn space_videos(&self, mid: &str, limit: usize) -> Result<Vec<Content>> {
        let cookie = self.merge_cookie(&self.buvid().unwrap_or_default());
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

}
