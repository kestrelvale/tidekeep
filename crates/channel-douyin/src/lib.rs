//! 抖音通道：所有请求都借道签名宿主（`signer-probe serve`）在页面里发。
//!
//! 为什么不在外面直接 HTTP：抖音的 Argus 风控认的是"浏览器里那个身份"——
//! cookie、指纹、页面自己挂的 fetch 钩子缺一样就 403。
//! 实测：同一个接口，外面拼 a_bogus + cookie 仍然 403，页面里发就 200。
//! 所以这个通道的全部网络活动都走 `POST /fetch`，本地不拼签名、不拼 Cookie。

use anyhow::{anyhow, bail, Context, Result};
use serde_json::Value;
use studio_core::{now_secs, Channel, Platform, Room, RoomState, StreamSource};

/// 直播站与主站的签名入口不一样，按域切换页面：跨域 fetch 会被浏览器拦。
const LIVE_ORIGIN: &str = "https://live.douyin.com";

/// 签名宿主的 HTTP 客户端。宿主负责页面，这里只管说话。
pub struct SignerClient {
    base: String,
}

impl SignerClient {
    pub fn new(base: impl Into<String>) -> Self {
        let mut base = base.into();
        while base.ends_with('/') {
            base.pop();
        }
        Self { base }
    }

    fn post(&self, path: &str, body: &Value) -> Result<Value> {
        let url = format!("{}{}", self.base, path);
        let resp = ureq::post(&url)
            .timeout(std::time::Duration::from_secs(120))
            .send_json(body.clone())
            .with_context(|| format!("连不上签名宿主：{url}（先跑 `signer-probe serve`）"))?;
        let v: Value = resp.into_json().context("签名宿主回了非 JSON")?;
        Ok(v)
    }

    /// 页面停在哪个域；用于判断要不要先跳转。
    pub fn current_href(&self) -> Result<String> {
        let url = format!("{}/probe", self.base);
        let v: Value = ureq::get(&url)
            .timeout(std::time::Duration::from_secs(60))
            .call()
            .context("签名宿主不可达")?
            .into_json()
            .context("签名宿主回了非 JSON")?;
        Ok(v
            .get("value")
            .and_then(|x| x.get("href"))
            .and_then(|x| x.as_str())
            .unwrap_or_default()
            .to_string())
    }

    /// 确保页面停在某个域上。抖音会把人从 live 站送走，所以每次请求前都确认。
    pub fn ensure_origin(&self, origin: &str) -> Result<()> {
        if self.current_href()?.starts_with(origin) {
            return Ok(());
        }
        let v = self.post("/navigate", &serde_json::json!({ "url": origin }))?;
        if v.get("ok").and_then(|x| x.as_bool()) != Some(true) {
            bail!("跳转 {origin} 失败：{v}");
        }
        Ok(())
    }

    /// 在页面里发请求，返回响应体解析后的 JSON。
    pub fn fetch_json(&self, path_or_url: &str) -> Result<Value> {
        let v = self.post("/fetch", &serde_json::json!({ "url": path_or_url }))?;
        if v.get("ok").and_then(|x| x.as_bool()) != Some(true) {
            bail!("页面内请求失败：{v}");
        }
        let val = v.get("value").cloned().unwrap_or(Value::Null);
        if let Some(e) = val.get("error").and_then(|x| x.as_str()) {
            bail!("页面内请求报错：{e}");
        }
        let status = val.get("status").and_then(|x| x.as_u64()).unwrap_or(0);
        let body = val.get("body").and_then(|x| x.as_str()).unwrap_or("");
        if body.is_empty() {
            bail!("页面内请求空响应（HTTP {status}）");
        }
        serde_json::from_str(body).with_context(|| {
            format!(
                "响应不是 JSON（HTTP {status}）：{}",
                &body[..body.len().min(160)]
            )
        })
    }
}

pub struct DouyinChannel {
    signer: SignerClient,
}

impl DouyinChannel {
    pub fn new(signer_base: impl Into<String>) -> Self {
        Self {
            signer: SignerClient::new(signer_base),
        }
    }

    /// 直播间短号：live.douyin.com/123456 里的数字。
    /// 注意它不是 `room_id`（那是 19 位真实房间号），进给接口时叫 `web_rid`。
    fn web_rid(url: &str) -> Result<String> {
        let rest = url
            .split("live.douyin.com/")
            .nth(1)
            .ok_or_else(|| anyhow!("不是抖音直播间链接：{url}"))?;
        let rid: String = rest.chars().take_while(|c| c.is_ascii_digit()).collect();
        if rid.is_empty() {
            bail!("链接里没有房间号：{url}");
        }
        Ok(rid)
    }

    fn enter(&self, web_rid: &str) -> Result<Value> {
        self.signer.ensure_origin(LIVE_ORIGIN)?;
        // 这串参数是网页版自己发的原样；少一个就可能被当成爬虫
        let path = format!(
            "/webcast/room/web/enter/?aid=6383&app_name=douyin_web&live_id=1\
             &device_platform=webapp&language=zh-CN&enter_from=web_live\
             &cookie_enabled=true&screen_width=1920&screen_height=1080\
             &browser_language=zh-CN&browser_platform=MacIntel\
             &browser_name=Chrome&browser_version=140.0.0.0&web_rid={web_rid}"
        );
        let v = self.signer.fetch_json(&path)?;
        let code = v.get("status_code").and_then(|x| x.as_i64()).unwrap_or(-1);
        if code != 0 {
            bail!(
                "直播间 {web_rid} 查询失败 status_code={code}：{}",
                v.get("data").cloned().unwrap_or(Value::Null)
            );
        }
        Ok(v)
    }
}

/// 抖音的 `status`：2 = 直播中。0/4 是已结束，1 是预告。
const LIVE_STATUS: i64 = 2;

impl Channel for DouyinChannel {
    fn platform(&self) -> Platform {
        Platform::Douyin
    }

    fn resolve(&self, url: &str) -> Result<Room> {
        let web_rid = Self::web_rid(url)?;
        let v = self.enter(&web_rid)?;
        let room = v
            .get("data")
            .and_then(|d| d.get("data"))
            .and_then(|d| d.get(0))
            .ok_or_else(|| anyhow!("直播间 {web_rid} 没有房间数据"))?;
        let real_id = room
            .get("id_str")
            .and_then(|x| x.as_str())
            .unwrap_or(&web_rid)
            .to_string();
        let owner = room.get("owner").cloned().unwrap_or(Value::Null);
        Ok(Room {
            platform: Platform::Douyin,
            room_id: real_id,
            url: format!("{LIVE_ORIGIN}/{web_rid}"),
            host_id: owner
                .get("sec_uid")
                .and_then(|x| x.as_str())
                .map(str::to_string),
            host_name: owner
                .get("nickname")
                .and_then(|x| x.as_str())
                .map(str::to_string),
        })
    }

    fn probe(&self, room: &Room) -> Result<RoomState> {
        // room_id 是 19 位真实房间号，接口要的是短号，所以从 url 里取
        let web_rid = Self::web_rid(&room.url)?;
        let v = self.enter(&web_rid)?;
        let r = v
            .get("data")
            .and_then(|d| d.get("data"))
            .and_then(|d| d.get(0))
            .ok_or_else(|| anyhow!("直播间 {web_rid} 没有房间数据"))?;
        let status = r.get("status").and_then(|x| x.as_i64()).unwrap_or(0);
        let online = r
            .get("user_count_str")
            .and_then(|x| x.as_str())
            .and_then(parse_count);
        Ok(RoomState {
            live: status == LIVE_STATUS,
            title: r.get("title").and_then(|x| x.as_str()).map(str::to_string),
            online_count: online.map(|v| v.max(0) as u64),
            started_at: (status == LIVE_STATUS).then(now_secs),
        })
    }

    fn stream(&self, room: &Room) -> Result<Option<StreamSource>> {
        let web_rid = Self::web_rid(&room.url)?;
        let v = self.enter(&web_rid)?;
        let r = v
            .get("data")
            .and_then(|d| d.get("data"))
            .and_then(|d| d.get(0))
            .ok_or_else(|| anyhow!("直播间 {web_rid} 没有房间数据"))?;
        if r.get("status").and_then(|x| x.as_i64()) != Some(LIVE_STATUS) {
            return Ok(None);
        }
        let flv = r
            .get("stream_url")
            .and_then(|s| s.get("flv_pull_url"))
            .and_then(|f| f.as_object())
            .and_then(|o| o.values().find_map(|v| v.as_str().map(str::to_string)))
            .ok_or_else(|| anyhow!("开播但没有 flv 地址（可能只给 HLS）"))?;
        Ok(Some(StreamSource {
            url: flv,
            // 流也要"像浏览器"才给拉；Cookie 由签名宿主同一会话给出
            headers: vec![
                (
                    "User-Agent".into(),
                    "Mozilla/5.0 (Macintosh; Intel Mac OS X 10_15_7) \
                     AppleWebKit/605.1.15 (KHTML, like Gecko)"
                        .into(),
                ),
                ("Referer".into(), format!("{LIVE_ORIGIN}/")),
            ],
        }))
    }
}

/// `"1000+"` / `"1.2万"` → 数字。只用于趋势，不做精确统计。
fn parse_count(s: &str) -> Option<i64> {
    let s = s.trim();
    if let Some(v) = s.strip_suffix('+') {
        return v.parse().ok();
    }
    if let Some(v) = s.strip_suffix('万') {
        return v.parse::<f64>().ok().map(|f| (f * 10_000.0) as i64);
    }
    if let Some(v) = s.strip_suffix('亿') {
        return v.parse::<f64>().ok().map(|f| (f * 100_000_000.0) as i64);
    }
    s.parse().ok()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn web_rid_from_url() {
        assert_eq!(DouyinChannel::web_rid("https://live.douyin.com/123456").unwrap(), "123456");
        assert_eq!(
            DouyinChannel::web_rid("https://live.douyin.com/896060880408?foo=1").unwrap(),
            "896060880408"
        );
        assert!(DouyinChannel::web_rid("https://space.bilibili.com/1").is_err());
        assert!(DouyinChannel::web_rid("https://live.douyin.com/").is_err());
    }

    #[test]
    fn count_parse() {
        assert_eq!(parse_count("1000+"), Some(1000));
        assert_eq!(parse_count("1.2万"), Some(12_000));
        assert_eq!(parse_count("3亿"), Some(300_000_000));
        assert_eq!(parse_count("42"), Some(42));
        assert_eq!(parse_count("—"), None);
    }

    #[test]
    fn signer_client_trim() {
        assert_eq!(SignerClient::new("http://127.0.0.1:7806/").base, "http://127.0.0.1:7806");
    }
}
