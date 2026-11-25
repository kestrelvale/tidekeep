//! 抖音通道：所有请求都借道签名宿主（`signer-probe serve`）在页面里发。
//!
//! 为什么不在外面直接 HTTP：抖音的 Argus 风控认的是"浏览器里那个身份"——
//! cookie、指纹、页面自己挂的 fetch 钩子缺一样就 403。
//! 实测：同一个接口，外面拼 a_bogus + cookie 仍然 403，页面里发就 200。
//! 所以这个通道的全部网络活动都走 `POST /fetch`，本地不拼签名、不拼 Cookie。

use anyhow::{anyhow, bail, Context, Result};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use studio_core::{now_secs, Channel, Collector, Content, Platform, Room, RoomState, StreamSource};

/// 直播站与主站的签名入口不一样，按域切换页面：跨域 fetch 会被浏览器拦。
const LIVE_ORIGIN: &str = "https://live.douyin.com";
/// 作品/用户接口在主站。
const WWW_ORIGIN: &str = "https://www.douyin.com";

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

    /// 把账号里的 cookie 灌进签名宿主的浏览器。
    ///
    /// 抖音认的是「一整份浏览器身份」：cookie、ttwid、签名必须出自同一个页面状态。
    /// 登录 cookie 不灌进去，它就只是一份躺在硬盘上的文本，所有请求仍是匿名身份。
    pub fn push_identity(&self, cookie: &str) -> Result<usize> {
        if cookie.trim().is_empty() {
            return Ok(0);
        }
        let v = self.post(
            "/cookies",
            &serde_json::json!({ "header": cookie, "domain": ".douyin.com" }),
        )?;
        if v.get("ok").and_then(|x| x.as_bool()) != Some(true) {
            bail!("灌 cookie 失败：{v}");
        }
        Ok(v["value"]["set"].as_u64().unwrap_or(0) as usize)
    }

    /// 页面状态（href / ready / title）。探测一律走 GET，POST 只认 /fetch 这类写操作。
    pub fn page_state(&self) -> Result<Value> {
        let url = format!("{}/probe", self.base);
        let v: Value = ureq::get(&url)
            .timeout(std::time::Duration::from_secs(60))
            .call()
            .context("签名宿主不可达")?
            .into_json()
            .context("签名宿主回了非 JSON")?;
        Ok(v.get("value").cloned().unwrap_or(Value::Null))
    }

    /// 页面停在哪个域；用于判断要不要先跳转。
    pub fn current_href(&self) -> Result<String> {
        Ok(self
            .page_state()?
            .get("href")
            .and_then(|x| x.as_str())
            .unwrap_or_default()
            .to_string())
    }

    fn page_ready(&self) -> Result<bool> {
        Ok(self
            .page_state()?
            .get("ready")
            .and_then(|x| x.as_str())
            .map(|r| r == "complete")
            .unwrap_or(false))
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
        // 页面还在 loading 时发 fetch 会直接 "Load failed"：必须等 complete。
        for _ in 0..60 {
            if self.page_ready()? {
                return Ok(());
            }
            std::thread::sleep(std::time::Duration::from_millis(500));
        }
        bail!("等 {origin} 加载完成超时（30s）")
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

    /// 带上登录身份：把账号 cookie 灌进签名宿主，之后所有请求都是这个身份。
    /// 灌失败不能静默降级——匿名和登录拿到的数据完全不是一回事。
    pub fn with_identity(signer_base: impl Into<String>, cookie: &str) -> Result<Self> {
        let ch = Self::new(signer_base);
        ch.signer.push_identity(cookie)?;
        Ok(ch)
    }

    pub fn signer(&self) -> &SignerClient {
        &self.signer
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
    fn sec_uid_from_home_url() {
        let s = DouyinChannel::sec_uid("https://www.douyin.com/user/MS4wLjABAAAAabc-123_x?from_tab=post");
        assert_eq!(s.unwrap(), "MS4wLjABAAAAabc-123_x");
    }

    #[test]
    fn sec_uid_accepts_bare_id_and_rejects_garbage() {
        assert_eq!(DouyinChannel::sec_uid("MS4wLjABAAAAzzz").unwrap(), "MS4wLjABAAAAzzz");
        assert!(DouyinChannel::sec_uid("https://live.douyin.com/884584565170").is_err());
        assert!(DouyinChannel::sec_uid("").is_err());
    }

    /// 一条真实 aweme 的结构（只留解析要用的字段）。抖音改字段时这条会先炸。
    #[test]
    fn parse_post_reads_core_fields() {
        let item = serde_json::json!({
            "aweme_id": "7689039509728960933",
            "desc": "测试作品",
            "create_time": 1790244019,
            "duration": 15019,
            "is_top": 1,
            "statistics": {"digg_count": 443, "comment_count": 192, "share_count": 60, "collect_count": 102},
            "video": {
                "duration": 15019,
                "play_addr": {"url_list": ["https://v26-webf.douyinvod.com/x.mp4", "https://b"]},
                "cover": {"url_list": ["https://p3.douyinpic.com/c.jpg"]}
            }
        });
        let p = parse_post(&item);
        assert_eq!(p.aweme_id, "7689039509728960933");
        assert_eq!(p.duration_ms, 15019);
        assert_eq!(p.digg, 443);
        assert_eq!(p.collect, 102);
        assert!(p.is_top);
        assert_eq!(p.play_url.as_deref(), Some("https://v26-webf.douyinvod.com/x.mp4"));
        assert_eq!(p.cover.as_deref(), Some("https://p3.douyinpic.com/c.jpg"));
    }

    /// 图文作品没有 video.play_addr，不能 panic，也不能凭空造地址
    #[test]
    fn parse_post_survives_missing_fields() {
        let p = parse_post(&serde_json::json!({"aweme_id": "1"}));
        assert_eq!(p.aweme_id, "1");
        assert_eq!(p.digg, 0);
        assert!(p.play_url.is_none());
        assert!(!p.is_top);
    }

    #[test]
    fn signer_client_trim() {
        assert_eq!(SignerClient::new("http://127.0.0.1:7806/").base, "http://127.0.0.1:7806");
    }
}

// ───────────────────────── 内容爬取（作品列表 / 下载） ─────────────────────────
//
// 和直播不同：作品列表**不需要**签名参数一口气齐全，实测这句就够
//   /aweme/v1/web/aweme/post/?sec_user_id=..&count=18&max_cursor=0
//   &device_platform=webapp&aid=6383&channel=channel_pc_web
// 少写 device_platform/aid/channel 会返 status_code=5（参数错）；
// 多写 publish_video_strategy_type / locate_query 这类反而可能被 WAF 断连（fetch 报 Load failed）。

/// 一条作品。字段只留运营决策真正会用的：时间、时长、互动量、下载地址。
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Post {
    pub aweme_id: String,
    pub desc: String,
    /// 发布时间（unix 秒）
    pub create_time: i64,
    /// 时长（毫秒）
    pub duration_ms: u64,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub play_url: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub cover: Option<String>,
    pub digg: u64,
    pub comment: u64,
    pub share: u64,
    pub collect: u64,
    /// 置顶作品
    pub is_top: bool,
}

impl DouyinChannel {
    /// 主页 URL 或裸 sec_uid → sec_uid。
    pub fn sec_uid(input: &str) -> Result<String> {
        let s = input.trim();
        let id = s
            .split("/user/")
            .nth(1)
            .unwrap_or(s)
            .split(['?', '#', '/'])
            .next()
            .unwrap_or("")
            .trim();
        if id.is_empty() || !id.chars().all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '_') {
            bail!("不是抖音主页链接或 sec_uid：{input}");
        }
        Ok(id.to_string())
    }

    /// 拉一个主播的作品列表。`limit` 是上限，翻页到够为止（每页 18 条）。
    pub fn posts_from_sec(&self, sec_uid: &str, limit: usize) -> Result<Vec<Post>> {
        self.signer.ensure_origin(WWW_ORIGIN)?;
        let mut out: Vec<Post> = Vec::new();
        let mut cursor: i64 = 0;
        loop {
            let url = format!(
                "https://www.douyin.com/aweme/v1/web/aweme/post/?sec_user_id={sec_uid}\
                 &count=18&max_cursor={cursor}&device_platform=webapp&aid=6383&channel=channel_pc_web"
            );
            let v = self.signer.fetch_json(&url)?;
            let code = v.get("status_code").and_then(|x| x.as_i64()).unwrap_or(-1);
            if code != 0 {
                bail!(
                    "作品列表返回 status_code={code}：{}",
                    v.get("status_msg").and_then(|x| x.as_str()).unwrap_or("")
                );
            }
            let list = v.get("aweme_list").and_then(|x| x.as_array()).cloned().unwrap_or_default();
            let before = out.len();
            for item in &list {
                out.push(parse_post(item));
            }
            let has_more = v.get("has_more").and_then(|x| x.as_i64()).unwrap_or(0) == 1;
            let next = v.get("max_cursor").and_then(|x| x.as_i64()).unwrap_or(0);
            // 页面返回空页或游标不动 = 到底了，别再问
            if !has_more || out.len() == before || next == cursor || out.len() >= limit {
                break;
            }
            cursor = next;
            // 同一账号连翻太快会被限，一页歇一下
            std::thread::sleep(std::time::Duration::from_millis(800));
        }
        out.truncate(limit);
        Ok(out)
    }

    pub fn posts(&self, input: &str, limit: usize) -> Result<Vec<Post>> {
        let sec = Self::sec_uid(input)?;
        self.posts_from_sec(&sec, limit)
    }

    /// 下载一条作品到 `<dir>/<aweme_id>.mp4`。已存在就跳过（幂等）。
    pub fn download(&self, post: &Post, dir: &std::path::Path) -> Result<std::path::PathBuf> {
        let url = post
            .play_url
            .as_deref()
            .ok_or_else(|| anyhow!("作品 {} 没有播放地址（可能是图文）", post.aweme_id))?;
        std::fs::create_dir_all(dir)?;
        let target = dir.join(format!("{}.mp4", post.aweme_id));
        if target.is_file() && std::fs::metadata(&target).map(|m| m.len() > 0).unwrap_or(false) {
            return Ok(target);
        }

        // douyinvod 的 CDN 只认 UA/Referer，不认 cookie——所以这一步不必走签名宿主
        let resp = ureq::get(url)
            .set("User-Agent", UA_MOBILE_WEB)
            .set("Referer", "https://www.douyin.com/")
            .timeout(std::time::Duration::from_secs(180))
            .call()
            .with_context(|| format!("下载失败 {}", post.aweme_id))?;
        let mut reader = resp.into_reader();
        let mut file = std::fs::File::create(&target)?;
        let n = std::io::copy(&mut reader, &mut file)?;
        if n == 0 {
            let _ = std::fs::remove_file(&target);
            bail!("下载到 0 字节：{}", post.aweme_id);
        }
        Ok(target)
    }
}

const UA_MOBILE_WEB: &str = "Mozilla/5.0 (Macintosh; Intel Mac OS X 10_15_7) \
     AppleWebKit/605.1.15 (KHTML, like Gecko) Version/17.0 Safari/605.1.15";

/// 一条 aweme 原始 JSON → Post。缺字段一律降级成默认值，不让一条脏数据炸掉整页。
fn parse_post(item: &Value) -> Post {
    let video = item.get("video").cloned().unwrap_or(Value::Null);
    let stat = item.get("statistics").cloned().unwrap_or(Value::Null);
    let pick = |v: &Value, k: &str| v.get(k).and_then(|x| x.as_u64()).unwrap_or(0);

    let duration_ms = item
        .get("duration")
        .and_then(|x| x.as_u64())
        .or_else(|| video.get("duration").and_then(|x| x.as_u64()))
        .unwrap_or(0);

    let first_url = |v: &&Value| -> Option<String> {
        v.get("url_list")
            .and_then(|u| u.as_array())
            .and_then(|a| a.first())
            .and_then(|x| x.as_str())
            .map(str::to_string)
    };

    Post {
        aweme_id: item
            .get("aweme_id")
            .and_then(|x| x.as_str())
            .unwrap_or_default()
            .to_string(),
        desc: item.get("desc").and_then(|x| x.as_str()).unwrap_or_default().to_string(),
        create_time: item.get("create_time").and_then(|x| x.as_i64()).unwrap_or(0),
        duration_ms,
        play_url: video.get("play_addr").and_then(|p| first_url(&p)),
        cover: video.get("cover").and_then(|c| first_url(&c)),
        digg: pick(&stat, "digg_count"),
        comment: pick(&stat, "comment_count"),
        share: pick(&stat, "share_count"),
        collect: pick(&stat, "collect_count"),
        is_top: item.get("is_top").and_then(|x| x.as_i64()).unwrap_or(0) == 1,
    }
}

// ---------------------------------------------------------------------------
// 内容采集适配：Post（平台形状）→ Content（内核形状）
// ---------------------------------------------------------------------------

fn content_of(p: &Post) -> Content {
    let mut c = Content::new(Platform::Douyin, p.aweme_id.clone());
    c.title = p.desc.clone();
    c.created_at = p.create_time;
    c.duration_ms = p.duration_ms;
    c.play_url = p.play_url.clone();
    c.cover = p.cover.clone();
    c.like = p.digg;
    c.comment = p.comment;
    c.share = p.share;
    c.collect = p.collect;
    c
}

impl Collector for DouyinChannel {
    fn platform(&self) -> Platform {
        Platform::Douyin
    }

    fn collect(&self, input: &str, limit: usize) -> Result<Vec<Content>> {
        Ok(self.posts(input, limit)?.iter().map(content_of).collect())
    }

    fn direct(&self, content: &Content) -> Result<Option<StreamSource>> {
        // 抖音作品直链不需要签名也不需要 cookie：douyinvod CDN 只认 UA + Referer
        Ok(content.play_url.as_ref().map(|u| StreamSource {
            url: u.clone(),
            headers: vec![
                ("User-Agent".into(), UA_MOBILE_WEB.into()),
                ("Referer".into(), format!("{WWW_ORIGIN}/")),
            ],
        }))
    }
}

#[cfg(test)]
mod collect_tests {
    use super::*;

    fn post() -> Post {
        Post {
            aweme_id: "7689039509728960933".into(),
            desc: "标题".into(),
            create_time: 1790244019,
            duration_ms: 15019,
            play_url: Some("https://v26-webf.douyinvod.com/x.mp4".into()),
            cover: None,
            digg: 443,
            comment: 192,
            share: 60,
            collect: 102,
            is_top: true,
        }
    }

    #[test]
    fn content_maps_all_stat_fields() {
        let c = content_of(&post());
        assert_eq!(c.platform, Platform::Douyin);
        assert_eq!(c.id, "7689039509728960933");
        assert_eq!(c.duration_ms, 15019);
        assert_eq!((c.like, c.comment, c.share, c.collect), (443, 192, 60, 102));
        assert!(c.play_url.is_some());
    }

    #[test]
    fn direct_carries_ua_and_referer_headers() {
        let ch = DouyinChannel::new("http://127.0.0.1:1");
        let src = ch.direct(&content_of(&post())).unwrap().expect("有 play_url 就该有直链");
        assert!(src.url.starts_with("https://"));
        let keys: Vec<&str> = src.headers.iter().map(|(k, _)| k.as_str()).collect();
        assert_eq!(keys, vec!["User-Agent", "Referer"]);
        // 没有 play_url（图文）不报错，返回 None
        let mut p = post();
        p.play_url = None;
        assert!(ch.direct(&content_of(&p)).unwrap().is_none());
    }
}
