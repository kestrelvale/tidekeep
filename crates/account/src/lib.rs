//! 账号与密钥保管：两平台 × 两种身份的 cookie 存盘、自检、匿名身份自取。
//!
//! 事实基础（2026-11 实测，见 docs/调研-登录与密钥.md）：
//! - B 站扫码（TV 端）只有一个签名：`sign = md5(参数串 + appsec)`，appkey/appsec 公开多年。
//! - 抖音没有单点密钥，是 `ttwid` + `msToken` + UA 指纹，最后被 `a_bogus` 签进 URL。
//!   其中 **ttwid 可自助注册**（免签、免登录，实测 200），其余靠 signer 的浏览器环境。
//! - cookie 等于账号密码：落盘 0600，不进日志、不上云。
//!
//! 这里只做「身份」这一层；签名算法分别在 channel-bili（wbi）和 signer（a_bogus）里。

use anyhow::{bail, Context, Result};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::collections::BTreeMap;
use std::fmt;
use std::path::{Path, PathBuf};
use std::str::FromStr;
use std::time::Duration;
use studio_core::{now_secs, Platform};

/// BiliTV 端的 appkey/appsec（biliup-rs 里写死多年，公开）。
pub const BILI_TV_APPKEY: &str = "4409e2ce8ffd12b8";
pub const BILI_TV_APPSEC: &str = "59b43e04ad6965f34319062b478f83dd";

const BILI_TV_UA: &str = "Mozilla/5.0 BiliDroid/7.38.0 (bbcallen@gmail.com) os/android";
const BILI_AUTH_CODE: &str = "https://passport.bilibili.com/x/passport-tv-login/qrcode/auth_code";
const BILI_POLL: &str = "https://passport.bilibili.com/x/passport-tv-login/qrcode/poll";
const BILI_NAV: &str = "https://api.bilibili.com/x/web-interface/nav";
const TTWID_REGISTER: &str = "https://ttwid.bytedance.com/ttwid/union/register/";
const UA_WEB: &str = "Mozilla/5.0 (Macintosh; Intel Mac OS X 10_15_7) AppleWebKit/537.36 \
                      (KHTML, like Gecko) Chrome/131.0.0.0 Safari/537.36";

// ---------------------------------------------------------------- 身份形状

/// 两种身份：观众态（看得到什么就是什么）/ 主播态（后台数据、中控台）。
/// 同一平台两种身份的 cookie 结构一样，差别是「账号有没有直播间」——
/// 所以存成两把，别互相覆盖。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Kind {
    Viewer,
    Anchor,
}

impl Kind {
    pub fn as_str(self) -> &'static str {
        match self {
            Kind::Viewer => "viewer",
            Kind::Anchor => "anchor",
        }
    }
}

impl fmt::Display for Kind {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.as_str())
    }
}

impl FromStr for Kind {
    type Err = anyhow::Error;
    fn from_str(s: &str) -> Result<Self, Self::Err> {
        match s.to_ascii_lowercase().as_str() {
            "viewer" | "观众" | "普通" => Ok(Kind::Viewer),
            "anchor" | "主播" | "后台" => Ok(Kind::Anchor),
            other => bail!("未知身份: {other}（viewer / anchor）"),
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Account {
    pub platform: Platform,
    pub kind: Kind,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub uid: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub name: Option<String>,
    pub cookies: BTreeMap<String, String>,
    pub saved_at: i64,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub expires_at: Option<i64>,
}

impl Account {
    pub fn new(platform: Platform, kind: Kind) -> Self {
        Self {
            platform,
            kind,
            uid: None,
            name: None,
            cookies: BTreeMap::new(),
            saved_at: now_secs(),
            expires_at: None,
        }
    }

    pub fn with(mut self, name: &str, value: impl Into<String>) -> Self {
        self.cookies.insert(name.to_string(), value.into());
        self
    }

    /// 从浏览器 Network 面板复制来的 `a=1; b=2` 解析成结构化 cookie。
    /// 宽容处理首尾分号、多余空格、重复键（后者胜）。
    pub fn parse_header(platform: Platform, kind: Kind, header: &str) -> Self {
        let mut acc = Self::new(platform, kind);
        for part in header.split(';') {
            let part = part.trim();
            if part.is_empty() {
                continue;
            }
            if let Some((k, v)) = part.split_once('=') {
                let k = k.trim();
                if !k.is_empty() {
                    acc.cookies.insert(k.to_string(), v.trim().to_string());
                }
            }
        }
        acc
    }

    pub fn cookie_header(&self) -> String {
        self.cookies
            .iter()
            .map(|(k, v)| format!("{k}={v}"))
            .collect::<Vec<_>>()
            .join("; ")
    }

    pub fn get(&self, name: &str) -> Option<&str> {
        self.cookies.get(name).map(String::as_str)
    }

    /// cookie 要注入浏览器/请求时的归属域。抖音的 ttwid 官方域是 bytedance.com，
    /// 但请求发往 douyin.com，注入到 .douyin.com 才能被页面带上。
    pub fn domain(platform: Platform) -> &'static str {
        match platform {
            Platform::Bilibili => ".bilibili.com",
            Platform::Douyin => ".douyin.com",
            Platform::Other => "",
        }
    }

    pub fn is_empty(&self) -> bool {
        self.cookies.is_empty()
    }
}

// ---------------------------------------------------------------- 落盘

/// 默认目录：`STUDIO_ACCOUNTS` 否则仓库内 `var/accounts`。
/// 放仓库里不是审美选择——沙箱只允许写工作区内，写 `~/.config` 会被拒。
pub fn default_dir() -> PathBuf {
    std::env::var_os("STUDIO_ACCOUNTS")
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from("var/accounts"))
}

pub fn path_of(dir: &Path, platform: Platform, kind: Kind) -> PathBuf {
    dir.join(format!("{platform}-{kind}.json"))
}

pub fn save(acc: &Account, dir: &Path) -> Result<PathBuf> {
    std::fs::create_dir_all(dir).with_context(|| format!("建不了账号目录: {}", dir.display()))?;
    let path = path_of(dir, acc.platform, acc.kind);
    let body = serde_json::to_vec_pretty(acc)?;
    std::fs::write(&path, body)?;
    // cookie 就是账号密码：只给本人读写。
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let _ = std::fs::set_permissions(&path, std::fs::Permissions::from_mode(0o600));
    }
    Ok(path)
}

pub fn load(dir: &Path, platform: Platform, kind: Kind) -> Result<Option<Account>> {
    let path = path_of(dir, platform, kind);
    if !path.exists() {
        return Ok(None);
    }
    let raw = std::fs::read(&path).with_context(|| format!("读不了 {}", path.display()))?;
    let acc: Account =
        serde_json::from_slice(&raw).with_context(|| format!("{} 不是合法账号文件", path.display()))?;
    Ok(Some(acc))
}

/// 取「能用的那把」：主播态优先（能看后台），退到观众态。
pub fn load_best(dir: &Path, platform: Platform) -> Result<Option<Account>> {
    if let Some(a) = load(dir, platform, Kind::Anchor)? {
        if !a.is_empty() {
            return Ok(Some(a));
        }
    }
    Ok(load(dir, platform, Kind::Viewer)?.filter(|a| !a.is_empty()))
}

/// 给通道用的一行 cookie：有账号就用，没有就空（匿名照跑）。
pub fn cookie_header_best(dir: &Path, platform: Platform) -> String {
    load_best(dir, platform)
        .ok()
        .flatten()
        .map(|a| a.cookie_header())
        .unwrap_or_default()
}

pub fn remove(dir: &Path, platform: Platform, kind: Kind) -> Result<bool> {
    let path = path_of(dir, platform, kind);
    if path.exists() {
        std::fs::remove_file(path)?;
        return Ok(true);
    }
    Ok(false)
}

/// 列出目录下所有账号文件（坏文件跳过，不因为一行脏数据让整条命令失败）。
pub fn list(dir: &Path) -> Result<Vec<Account>> {
    let mut out = Vec::new();
    let Ok(rd) = std::fs::read_dir(dir) else {
        return Ok(out);
    };
    for e in rd.flatten() {
        let p = e.path();
        if p.extension().and_then(|x| x.to_str()) != Some("json") {
            continue;
        }
        if let Ok(raw) = std::fs::read(&p) {
            if let Ok(acc) = serde_json::from_slice::<Account>(&raw) {
                out.push(acc);
            }
        }
    }
    out.sort_by(|a, b| {
        a.platform
            .to_string()
            .cmp(&b.platform.to_string())
            .then(a.kind.as_str().cmp(b.kind.as_str()))
    });
    Ok(out)
}

// ---------------------------------------------------------------- B 站：扫码登录

/// 账号层的 HTTP 客户端（超时 15s，够 passport 与 ttwid 用）。
pub fn http() -> ureq::Agent {
    ureq::AgentBuilder::new()
        .timeout(Duration::from_secs(15))
        .build()
}

fn post_form(agent: &ureq::Agent, url: &str, body: &str, ua: &str) -> Result<Value> {
    let resp = agent
        .post(url)
        .set("Content-Type", "application/x-www-form-urlencoded")
        .set("User-Agent", ua)
        .send_string(body)
        .with_context(|| format!("请求失败: {url}"))?;
    resp.into_json().with_context(|| format!("响应不是 JSON: {url}"))
}

/// `sign = md5(参数串 + appsec)`。B 站 passport 全系列就这一条规则。
pub fn bili_sign(param: &str, appsec: &str) -> String {
    channel_bili::md5::md5_hex(format!("{param}{appsec}").as_bytes())
}

fn bili_params(pairs: &[(&str, String)]) -> String {
    let mut pairs: Vec<(String, String)> =
        pairs.iter().map(|(k, v)| (k.to_string(), v.clone())).collect();
    pairs.sort();
    pairs
        .iter()
        .map(|(k, v)| format!("{k}={v}"))
        .collect::<Vec<_>>()
        .join("&")
}

#[derive(Debug, Clone)]
pub struct QrLogin {
    pub auth_code: String,
    pub url: String,
}

pub enum Poll {
    /// 还没扫。
    Waiting,
    /// 扫了，手机上还没点确认。
    Scanned,
    /// 成了。
    Done(Box<Account>),
    /// 二维码过期，要重新生成。
    Expired,
}

pub fn bili_qr_start(agent: &ureq::Agent) -> Result<QrLogin> {
    let param = bili_params(&[("appkey", BILI_TV_APPKEY.into()), ("local_id", "0".into()), ("ts", now_secs().to_string())]);
    let sign = bili_sign(&param, BILI_TV_APPSEC);
    let v = post_form(agent, BILI_AUTH_CODE, &format!("{param}&sign={sign}"), BILI_TV_UA)?;
    if v["code"].as_i64() != Some(0) {
        bail!("生成二维码失败: code={} msg={}", v["code"], v["message"]);
    }
    let d = &v["data"];
    Ok(QrLogin {
        auth_code: d["auth_code"].as_str().unwrap_or_default().to_string(),
        url: d["url"].as_str().unwrap_or_default().to_string(),
    })
}

pub fn bili_qr_poll(agent: &ureq::Agent, qr: &QrLogin) -> Result<Poll> {
    let param = bili_params(&[
        ("appkey", BILI_TV_APPKEY.into()),
        ("auth_code", qr.auth_code.clone()),
        ("local_id", "0".into()),
        ("ts", now_secs().to_string()),
    ]);
    let sign = bili_sign(&param, BILI_TV_APPSEC);
    let v = post_form(agent, BILI_POLL, &format!("{param}&sign={sign}"), BILI_TV_UA)?;
    match v["code"].as_i64().unwrap_or(-1) {
        0 => {
            let d = &v["data"];
            let mut acc = Account::new(Platform::Bilibili, Kind::Viewer);
            acc.uid = d["token_info"]["mid"].as_i64().map(|m| m.to_string());
            if let Some(cs) = d["cookie_info"]["cookies"].as_array() {
                for c in cs {
                    if let (Some(n), Some(val)) = (c["name"].as_str(), c["value"].as_str()) {
                        acc.cookies.insert(n.to_string(), val.to_string());
                    }
                }
            }
            if acc.cookies.is_empty() {
                bail!("登录成功但没拿到 cookie（接口形状变了？）：{}", v);
            }
            acc.expires_at = d["token_info"]["expires_in"]
                .as_i64()
                .map(|s| now_secs() + s)
                .or_else(|| d["cookie_info"]["cookies"][0]["expires"].as_i64());
            Ok(Poll::Done(Box::new(acc)))
        }
        // 86101 = 未扫码，86039 = 二维码尚未验证。两个都是「还没扫」，都别当错误。
        86101 | 86039 => Ok(Poll::Waiting),
        86090 => Ok(Poll::Scanned),
        86038 => Ok(Poll::Expired),
        code => bail!("轮询扫码状态返回未知 code={code} msg={}", v["message"]),
    }
}

// ---------------------------------------------------------------- 抖音：匿名身份

/// 自助注册 ttwid（免签、免登录）。抖音全部请求都要它，没有就是 403。
pub fn douyin_ttwid(agent: &ureq::Agent) -> Result<String> {
    let body = serde_json::json!({
        "region": "cn",
        "aid": 1768,
        "needFid": false,
        "service": "www.ixigua.com",
        "migrate_info": { "ticket": "", "source": "node" },
        "cbUrlProtocol": "https",
        "union": true
    });
    let resp = agent
        .post(TTWID_REGISTER)
        .set("Content-Type", "application/json")
        .set("User-Agent", UA_WEB)
        .send_json(body)
        .context("ttwid 注册接口不可达")?;
    let sc: Vec<String> = resp.all("set-cookie").into_iter().map(str::to_string).collect();
    for line in sc {
        // ttwid=1%7Cxxx; Path=/; Domain=bytedance.com; ...
        if let Some(rest) = line.strip_prefix("ttwid=") {
            let val = rest.split(';').next().unwrap_or("").trim();
            if !val.is_empty() {
                return Ok(val.to_string());
            }
        }
    }
    bail!("ttwid 注册返回 200 但没找到 set-cookie: ttwid")
}

/// 匿名观众态：只有 ttwid。够干「探测直播间、拉流、看公开数据」。
pub fn douyin_anon(agent: &ureq::Agent, dir: &Path) -> Result<Account> {
    let ttwid = douyin_ttwid(agent)?;
    let acc = Account::new(Platform::Douyin, Kind::Viewer).with("ttwid", ttwid);
    save(&acc, dir)?;
    Ok(acc)
}

// ---------------------------------------------------------------- 自检

pub struct Who {
    pub platform: Platform,
    pub kind: Kind,
    /// 有登录态（能看登录后才有的东西）。
    pub logged_in: bool,
    /// 能用（匿名身份也算能用：观众侧公开数据照样打得动）。
    /// 只有「带着登录 cookie 却被判未登录」才算不可用——那是 cookie 失效。
    pub usable: bool,
    pub uid: Option<String>,
    pub name: Option<String>,
    /// 人能读的一句话（VIP、实名、直播间号之类，平台有什么写什么）。
    pub detail: String,
}

pub fn whoami_bili(agent: &ureq::Agent, acc: &Account) -> Result<Who> {
    let v = channel_bili::wbi::get_json(agent, BILI_NAV, &acc.cookie_header(), "https://www.bilibili.com/")?;
    let code = v["code"].as_i64().unwrap_or(-1);
    let data = &v["data"];
    let logged_in = code == 0 && data["isLogin"].as_bool().unwrap_or(false);
    if !logged_in {
        // -101 = 未登录；其他码要原样报出去，别当成「没登录」糊过去。
        if code != -101 {
            bail!("nav 返回 code={code} msg={}", v["message"]);
        }
        let had_login_cookie = acc.get("SESSDATA").is_some();
        return Ok(Who {
            platform: Platform::Bilibili,
            kind: acc.kind,
            logged_in: false,
            usable: !had_login_cookie,
            uid: None,
            name: None,
            detail: if had_login_cookie {
                "SESSDATA 失效了（nav 返 -101）".into()
            } else {
                "匿名身份（没 SESSDATA，公开数据能取）".into()
            },
        });
    }
    let mut bits = Vec::new();
    if data["vipStatus"].as_i64().unwrap_or(0) == 1 {
        bits.push(format!("大会员 Lv{}", data["vipType"].as_i64().unwrap_or(0)));
    }
    if let Some(lv) = data["level_info"]["current_level"].as_i64() {
        bits.push(format!("Lv{lv}"));
    }
    let mut who = Who {
        platform: Platform::Bilibili,
        kind: acc.kind,
        logged_in: true,
        usable: true,
        uid: data["mid"].as_i64().map(|m| m.to_string()),
        name: data["uname"].as_str().map(str::to_string),
        detail: bits.join(" · "),
    };
    // 主播态：这一步只验证「这把 cookie 是登录着的」。中控台那批接口
    // （`xlive/app-ucenter/*`、`xlive/app-blink/*`）实测全是 404 —— 路径没公开，
    // 必须用真主播号抓一次中控台才能确定，所以这里不做无凭据的猜测。
    if acc.kind == Kind::Anchor {
        who.detail = format!("{} · 主播态：登录有效；中控台接口待抓包取证", who.detail);
    }
    Ok(who)
}

pub fn whoami_douyin(acc: &Account) -> Who {
    // 抖音的「我是谁」只能在 signer 的浏览器里问（a_bogus 签名），这里只做静态判断。
    let logged_in = acc.get("sessionid").is_some() || acc.get("sessionid_ss").is_some();
    Who {
        platform: Platform::Douyin,
        kind: acc.kind,
        logged_in,
        usable: logged_in || acc.get("ttwid").is_some(),
        uid: acc.get("uid_tt").map(str::to_string),
        name: None,
        detail: if logged_in {
            format!("sessionid 在位，{} 个 cookie（登录态要在 signer 里跑一次 profile 才算真验证）", acc.cookies.len())
        } else {
            format!("匿名身份（只有 ttwid 等 {} 个 cookie）", acc.cookies.len())
        },
    }
}

pub fn whoami(acc: &Account) -> Result<Who> {
    match acc.platform {
        Platform::Bilibili => whoami_bili(&http(), acc),
        Platform::Douyin => Ok(whoami_douyin(acc)),
        Platform::Other => bail!("未知平台，没法自检"),
    }
}

// ---------------------------------------------------------------- 测试

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sign_matches_real_request() {
        // 向量来自真机：ts=1795600000 时 auth_code 接口返回 code:0。
        let param = "appkey=4409e2ce8ffd12b8&local_id=0&ts=1795600000";
        assert_eq!(bili_sign(param, BILI_TV_APPSEC), "c4e8150fd86d5dd66c93199d9dab8128");
    }

    #[test]
    fn params_are_sorted_for_sign() {
        // 顺序不定就签名不对；bili_params 负责固定成字典序。
        let p = bili_params(&[("ts", "2".into()), ("appkey", "a".into())]);
        assert_eq!(p, "appkey=a&ts=2");
    }

    #[test]
    fn cookie_header_roundtrip() {
        let acc = Account::parse_header(
            Platform::Bilibili,
            Kind::Viewer,
            " SESSDATA=abc%2C1 ; bili_jct=xyz;  ; empty= ",
        );
        assert_eq!(acc.get("SESSDATA"), Some("abc%2C1"));
        assert_eq!(acc.get("bili_jct"), Some("xyz"));
        assert_eq!(acc.cookie_header(), "SESSDATA=abc%2C1; bili_jct=xyz; empty=");
    }

    #[test]
    fn path_naming_and_roundtrip() {
        let dir = std::env::temp_dir().join(format!("studio-acc-{}", std::process::id()));
        let mut acc = Account::new(Platform::Douyin, Kind::Anchor).with("ttwid", "v");
        acc.uid = Some("42".into());
        let p = save(&acc, &dir).unwrap();
        assert!(p.ends_with("douyin-anchor.json"));
        let back = load(&dir, Platform::Douyin, Kind::Anchor).unwrap().unwrap();
        assert_eq!(back.uid.as_deref(), Some("42"));
        assert_eq!(back.get("ttwid"), Some("v"));
        // 目录里别的文件不会干扰「取能用的那把」
        assert!(load_best(&dir, Platform::Douyin).unwrap().is_some());
        assert!(load_best(&dir, Platform::Bilibili).unwrap().is_none());
        assert!(remove(&dir, Platform::Douyin, Kind::Anchor).unwrap());
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn kind_parsing() {
        assert_eq!("anchor".parse::<Kind>().unwrap(), Kind::Anchor);
        assert_eq!("主播".parse::<Kind>().unwrap(), Kind::Anchor);
        assert_eq!("viewer".parse::<Kind>().unwrap(), Kind::Viewer);
        assert!("root".parse::<Kind>().is_err());
    }

    #[test]
    fn domain_per_platform() {
        assert_eq!(Account::domain(Platform::Bilibili), ".bilibili.com");
        assert_eq!(Account::domain(Platform::Douyin), ".douyin.com");
    }
}
