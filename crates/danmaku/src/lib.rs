//! 弹幕采集（B 站直播间，实时长连接）。
//!
//! 协议很简单，但没有现成库可用（这台机器离线，crates.io 只有 100 个缓存包，
//! 没有 tokio / tungstenite，brotli 也没有）。所以 WebSocket 和 B 站封包都手写：
//!   传输：TCP + rustls 做 TLS，RFC6455 只实现必需的那一小块（握手 / 二进制帧 / 掩码）
//!   封包：B 站 16 字节头（4B 总长 + 2B 头长 + 2B 协议版本 + 4B op + 4B 序号）
//!   压缩：protover=2 是 zlib（flate2 能解）；protover=3 是 brotli（没有依赖，直接报错不静默）
//!
//! 已知接口（2026-11 实测）：
//!   room/v1/Room/get_info?room_id=<短号>          → data.room_id（真实房间号）
//!   xlive/web-room/v1/index/getDanmuInfo?id=<真实号> → data.token + data.host_list[0].host
//!
//! 设计取舍：只留运营决策用得上的五类事件（聊天/礼物/醒目留言/上舰/进场），
//! 人气值变动、榜单之类的高频噪音不进 jsonl——不然一场两小时的直播几十万行全是噪音。

use anyhow::{anyhow, bail, Context, Result};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::io::{Read, Write};
use std::net::TcpStream;
use std::sync::Arc;
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

pub mod douyin;
pub mod pb;

const API_GET_INFO: &str = "https://api.live.bilibili.com/room/v1/Room/get_info";
const API_DANMU_INFO: &str = "https://api.live.bilibili.com/xlive/web-room/v1/index/getDanmuInfo";
const WS_HOST: &str = "broadcastlv.chat.bilibili.com";
const UA: &str = "Mozilla/5.0 (Macintosh; Intel Mac OS X 10_15_7) AppleWebKit/537.36 \
                  (KHTML, like Gecko) Chrome/131.0.0.0 Safari/537.36";

fn now_secs() -> u64 {
    SystemTime::now().duration_since(UNIX_EPOCH).map(|d| d.as_secs()).unwrap_or(0)
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Kind {
    Chat,
    Gift,
    SuperChat,
    Guard,
    Enter,
    Like,
}

impl Kind {
    pub fn as_str(self) -> &'static str {
        match self {
            Kind::Chat => "chat",
            Kind::Gift => "gift",
            Kind::SuperChat => "super_chat",
            Kind::Guard => "guard",
            Kind::Enter => "enter",
            Kind::Like => "like",
        }
    }
}

/// 一条弹幕/事件。字段刻意保持窄：时间、谁、说了什么、花了多少钱。
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Event {
    /// unix 秒
    pub ts: u64,
    #[serde(rename = "type")]
    pub kind: Kind,
    pub uid: u64,
    pub user: String,
    pub text: String,
    /// 人民币（礼物按金瓜子折算，醒目留言是原价）
    pub price: f64,
    /// 粉丝牌名（没有就是空）
    pub medal: String,
}

impl Event {
    fn new(kind: Kind, ts: u64) -> Self {
        Self { ts, kind, uid: 0, user: String::new(), text: String::new(), price: 0.0, medal: String::new() }
    }
}

// ---------------------------------------------------------------------------
// B 站封包
// ---------------------------------------------------------------------------

/// 组一个 B 站包（发出去的 protover 一律 1，心跳和 auth 都不需要压缩）
pub fn packet(op: u32, body: &[u8]) -> Vec<u8> {
    let mut out = Vec::with_capacity(16 + body.len());
    out.extend_from_slice(&((16 + body.len()) as u32).to_be_bytes());
    out.extend_from_slice(&16u16.to_be_bytes());
    out.extend_from_slice(&1u16.to_be_bytes());
    out.extend_from_slice(&op.to_be_bytes());
    out.extend_from_slice(&1u32.to_be_bytes());
    out.extend_from_slice(body);
    out
}

/// 只看第一个包的 op（8 = 鉴权回复，3 = 心跳回复，5 = 消息）
pub fn first_op(buf: &[u8]) -> Option<u32> {
    if buf.len() < 12 {
        return None;
    }
    Some(u32::from_be_bytes(buf[8..12].try_into().ok()?))
}

/// 解析服务器推来的包体，回调每个 JSON 消息（zlib 解压后可能还是多包，递归处理）
pub fn parse_packets<F: FnMut(&Value)>(buf: &[u8], mut on_json: F) -> Result<()> {
    parse_packets_inner(buf, &mut on_json)
}

fn parse_packets_inner(buf: &[u8], on_json: &mut dyn FnMut(&Value)) -> Result<()> {
    let mut off = 0usize;
    while off + 16 <= buf.len() {
        let total = u32::from_be_bytes(buf[off..off + 4].try_into().unwrap()) as usize;
        let head = u16::from_be_bytes(buf[off + 4..off + 6].try_into().unwrap()) as usize;
        let proto = u16::from_be_bytes(buf[off + 6..off + 8].try_into().unwrap());
        let op = u32::from_be_bytes(buf[off + 8..off + 12].try_into().unwrap());
        if total < head || off + total > buf.len() {
            bail!("封包长度不合法：total={total} head={head} 剩余={}", buf.len() - off);
        }
        let body = &buf[off + head..off + total];
        match (op, proto) {
            (5, 2) => {
                // zlib：解出来还是若干个 B 站包
                let mut out = Vec::new();
                flate2::read::ZlibDecoder::new(body)
                    .read_to_end(&mut out)
                    .context("zlib 解压弹幕包失败")?;
                parse_packets_inner(&out, on_json)?;
            }
            (5, 3) => bail!("服务器用了 brotli 压缩（protover=3），本机没有该依赖；auth 里已请求 protover=2"),
            (5, _) => {
                let s = String::from_utf8_lossy(body);
                for piece in s.split('\0').filter(|p| !p.trim().is_empty()) {
                    if std::env::var("STUDIO_DM_DEBUG").is_ok() {
                        eprintln!("[dbg] json: {}", if piece.contains("DANMU_MSG") { piece } else { &piece[..piece.len().min(140)] });
                    }
                    if let Ok(v) = serde_json::from_str::<Value>(piece) {
                        on_json(&v);
                    }
                }
            }
            (8, _) => {
                let s = String::from_utf8_lossy(body);
                if !s.contains("\"code\":0") {
                    bail!("鉴权失败：{s}");
                }
            }
            _ => {}
        }
        off += total;
    }
    Ok(())
}

/// 把一条服务端 JSON 消息翻译成 Event；不关心的 cmd 返回 None
pub fn parse_message(v: &Value, ts: u64) -> Option<Event> {
    let cmd = v["cmd"].as_str().unwrap_or("");
    let d = &v["data"];
    if cmd.starts_with("DANMU_MSG") {
        let info = v["info"].as_array()?;
        let mut e = Event::new(Kind::Chat, ts);
        e.text = info.get(1)?.as_str()?.to_string();
        let user = info.get(2)?.as_array()?;
        e.uid = user.first().and_then(|x| x.as_u64()).unwrap_or(0);
        e.user = user.get(1).and_then(|x| x.as_str()).unwrap_or("").to_string();
        if let Some(medal) = info.get(3).and_then(|m| m.as_array()) {
            e.medal = medal.get(1).and_then(|x| x.as_str()).unwrap_or("").to_string();
        }
        return Some(e);
    }
    if cmd.starts_with("SEND_GIFT") {
        let mut e = Event::new(Kind::Gift, ts);
        e.user = d["uname"].as_str().unwrap_or("").to_string();
        let name = d["giftName"].as_str().unwrap_or("礼物");
        let num = d["num"].as_u64().unwrap_or(1);
        e.text = format!("{name}×{num}");
        // total_coin 单位是金瓜子（1000 = 1 元）
        e.price = d["total_coin"].as_f64().unwrap_or(0.0) / 1000.0;
        return Some(e);
    }
    if cmd.starts_with("SUPER_CHAT_MESSAGE") {
        let mut e = Event::new(Kind::SuperChat, ts);
        e.user = d["user_info"]["uname"].as_str().unwrap_or("").to_string();
        e.text = d["message"].as_str().unwrap_or("").to_string();
        e.price = d["price"].as_f64().unwrap_or(0.0);
        return Some(e);
    }
    if cmd.starts_with("GUARD_BUY") {
        let mut e = Event::new(Kind::Guard, ts);
        e.user = d["username"].as_str().unwrap_or("").to_string();
        let n = d["num"].as_u64().unwrap_or(1);
        e.text = format!("{}×{n}", d["gift_name"].as_str().unwrap_or("舰长"));
        e.price = d["price"].as_f64().unwrap_or(0.0) / 1000.0;
        return Some(e);
    }
    if cmd.starts_with("INTERACT_WORD") {
        // 文档口径：1=进入 2=关注 3=互粉；只要进场的，关注属于噪音
        if d["msg_type"].as_u64() == Some(1) {
            let mut e = Event::new(Kind::Enter, ts);
            e.user = d["uname"].as_str().unwrap_or("").to_string();
            return Some(e);
        }
        return None;
    }
    if cmd.starts_with("LIKE_INFO_V3_CLICK") {
        let mut e = Event::new(Kind::Like, ts);
        e.user = d["uname"].as_str().unwrap_or("").to_string();
        e.text = d["like_text"].as_str().unwrap_or("为主播点赞了").to_string();
        return Some(e);
    }
    None
}

// ---------------------------------------------------------------------------
// 最小 WebSocket（RFC6455 的子集：握手 + 二进制帧 + 客户端掩码）
// ---------------------------------------------------------------------------

pub struct Ws {
    tls: rustls::StreamOwned<rustls::ClientConnection, TcpStream>,
    /// 已收到但还没解析的字节。热门直播间一秒几百个包，必须整块读、再逐帧切，
    /// 一字节一字节地读会让 TCP 接收窗口塞死，后半场全是延迟。
    rbuf: Vec<u8>,
}

impl Ws {
    /// B 站：路径固定 /sub，带 Origin。
    pub fn connect(host: &str) -> Result<Self> {
        Self::connect_full(host, "/sub", &[("Origin", "https://live.bilibili.com")])
    }

    /// 通用握手：抖音的路径和头都不一样（要 Cookie、要完整的 push 参数），所以路径和头开放出来。
    pub fn connect_full(host: &str, path: &str, headers: &[(&str, &str)]) -> Result<Self> {
        let tcp = TcpStream::connect((host, 443)).with_context(|| format!("连不上 {host}:443"))?;
        tcp.set_nodelay(true).ok();
        tcp.set_read_timeout(Some(Duration::from_secs(10)))?;

        let mut roots = rustls::RootCertStore::empty();
        roots.extend(webpki_roots::TLS_SERVER_ROOTS.iter().cloned());
        let cfg = rustls::ClientConfig::builder().with_root_certificates(roots).with_no_client_auth();
        let name = rustls::pki_types::ServerName::try_from(host.to_string())?;
        let conn = rustls::ClientConnection::new(Arc::new(cfg), name).map_err(|e| anyhow!("TLS 初始化失败: {e}"))?;
        let mut tls = rustls::StreamOwned::new(conn, tcp);

        let key = base64_key();
        let extra: String = headers
            .iter()
            .map(|(k, v)| format!("{k}: {v}\r\n"))
            .collect();
        let req = format!(
            "GET {path} HTTP/1.1\r\nHost: {host}\r\nUpgrade: websocket\r\nConnection: Upgrade\r\n\
             Sec-WebSocket-Key: {key}\r\nSec-WebSocket-Version: 13\r\n\
             User-Agent: {UA}\r\n{extra}\r\n"
        );
        tls.write_all(req.as_bytes())?;
        tls.flush()?;

        let mut head = Vec::new();
        let mut b = [0u8; 1];
        while !head.ends_with(b"\r\n\r\n") {
            match tls.read(&mut b) {
                Ok(0) => bail!("握手阶段连接被关闭"),
                Ok(_) => head.push(b[0]),
                Err(e) => return Err(anyhow!("握手读响应失败: {e}")),
            }
            if head.len() > 8192 {
                bail!("握手响应异常长，放弃");
            }
        }
        let text = String::from_utf8_lossy(&head);
        if !text.starts_with("HTTP/1.1 101") {
            bail!("WebSocket 握手被拒: {}", text.lines().next().unwrap_or(""));
        }
        // 握手完成后切到短超时，主循环靠它做心跳
        tls.sock.set_read_timeout(Some(Duration::from_millis(800)))?;
        Ok(Self { tls, rbuf: Vec::new() })
    }

    pub fn send_bin(&mut self, payload: &[u8]) -> Result<()> {
        self.send_frame(0x2, payload)
    }

    /// 抖音要求客户端发 WebSocket ping 帧保活，载荷是它自己的 PushFrame。
    pub fn send_ping(&mut self, payload: &[u8]) -> Result<()> {
        self.send_frame(0x9, payload)
    }

    fn send_frame(&mut self, opcode: u8, payload: &[u8]) -> Result<()> {
        let mut out = Vec::with_capacity(payload.len() + 14);
        out.push(0x80 | opcode);
        let n = payload.len();
        if n < 126 {
            out.push(0x80 | n as u8);
        } else if n < 65536 {
            out.push(0x80 | 126);
            out.extend_from_slice(&(n as u16).to_be_bytes());
        } else {
            out.push(0x80 | 127);
            out.extend_from_slice(&(n as u64).to_be_bytes());
        }
        let mask = mask_key();
        out.extend_from_slice(&mask);
        for (i, b) in payload.iter().enumerate() {
            out.push(b ^ mask[i % 4]);
        }
        self.tls.write_all(&out)?;
        self.tls.flush()?;
        Ok(())
    }

    /// 读一帧，超时返回空 vec（主循环拿它当"没事发生"）
    pub fn recv(&mut self) -> Result<Vec<u8>> {
        loop {
            if let Some(f) = take_frame(&mut self.rbuf)? {
                return Ok(f);
            }
            let mut chunk = [0u8; 16384];
            match self.tls.read(&mut chunk) {
                Ok(0) => bail!("连接被对端关闭"),
                Ok(n) => self.rbuf.extend_from_slice(&chunk[..n]),
                Err(e)
                    if matches!(
                        e.kind(),
                        std::io::ErrorKind::WouldBlock | std::io::ErrorKind::TimedOut
                    ) =>
                {
                    return Ok(Vec::new())
                }
                Err(e) => return Err(anyhow!("读帧失败: {e}")),
            }
        }
    }

}

/// 从缓冲区切出完整一帧；不够一帧返回 None，等下次读。
fn take_frame(rbuf: &mut Vec<u8>) -> Result<Option<Vec<u8>>> {
    let b: &[u8] = rbuf;
    if b.len() < 2 {
        return Ok(None);
    }
    let opcode = b[0] & 0x0f;
    let masked = b[1] & 0x80 != 0;
    let mut len = (b[1] & 0x7f) as usize;
    let mut off = 2usize;
    if len == 126 {
        if b.len() < off + 2 {
            return Ok(None);
        }
        len = u16::from_be_bytes([b[off], b[off + 1]]) as usize;
        off += 2;
    } else if len == 127 {
        if b.len() < off + 8 {
            return Ok(None);
        }
        let mut a = [0u8; 8];
        a.copy_from_slice(&b[off..off + 8]);
        len = u64::from_be_bytes(a) as usize;
        off += 8;
    }
    let mut mask = [0u8; 4];
    if masked {
        if b.len() < off + 4 {
            return Ok(None);
        }
        mask.copy_from_slice(&b[off..off + 4]);
        off += 4;
    }
    if b.len() < off + len {
        return Ok(None);
    }
    let mut data = b[off..off + len].to_vec();
    if masked {
        for i in 0..len {
            data[i] ^= mask[i % 4];
        }
    }
    rbuf.drain(..off + len);
    match opcode {
        0x8 => bail!("服务器关闭了 WebSocket"),
        0x9 | 0xa => Ok(Some(Vec::new())), // ping/pong：B 站认心跳包，不认 pong
        _ => Ok(Some(data)),
    }
}

fn pseudo_random(bytes: &mut [u8]) {
    // 掩码只需要不可预测一点点；拿纳秒时钟 + pid 做 xorshift，不为此引 rand
    let nanos = SystemTime::now().duration_since(UNIX_EPOCH).map(|d| d.subsec_nanos()).unwrap_or(0);
    let mut x = (nanos as u64) ^ ((std::process::id() as u64) << 32) ^ 0x9E37_79B9_7F4A_7C15;
    for b in bytes.iter_mut() {
        x ^= x << 13;
        x ^= x >> 7;
        x ^= x << 17;
        *b = (x & 0xff) as u8;
    }
}

fn mask_key() -> [u8; 4] {
    let mut m = [0u8; 4];
    pseudo_random(&mut m);
    m
}

fn base64_key() -> String {
    use base64::Engine;
    let mut raw = [0u8; 16];
    pseudo_random(&mut raw);
    base64::engine::general_purpose::STANDARD.encode(raw)
}

// ---------------------------------------------------------------------------
// 对外入口
// ---------------------------------------------------------------------------

#[derive(Debug, Clone, Default)]
pub struct Opts {
    /// 录多久；None = 一直录到连接断或回调返回 false
    pub seconds: Option<u64>,
    /// 登录 cookie（`SESSDATA=..`）。空 = 匿名：能收，但 uid=0 的观众名会被打码成 `高***`，
    /// 条数也远少于真实值。带上登录态才拿得到完整弹幕流。
    pub cookie: String,
    /// 外部停止闸：每轮读循环都看一眼，直播间没人说话也能及时收工
    pub stop: Option<Arc<std::sync::atomic::AtomicBool>>,
}

fn agent() -> ureq::Agent {
    ureq::AgentBuilder::new().timeout(Duration::from_secs(10)).build()
}

fn get_json(url: &str) -> Result<Value> {
    let v: Value = agent()
        .get(url)
        .set("User-Agent", UA)
        .set("Referer", "https://live.bilibili.com/")
        .call()
        .with_context(|| format!("请求失败: {url}"))?
        .into_json()
        .context("响应不是 JSON")?;
    Ok(v)
}

/// 短号 → 真实房间号
pub fn real_room_id(short: &str) -> Result<(u64, String)> {
    let v = get_json(&format!("{API_GET_INFO}?room_id={short}"))?;
    if v["code"].as_i64() != Some(0) {
        bail!("get_info 返回 code={} msg={}", v["code"], v["message"]);
    }
    let d = &v["data"];
    let id = d["room_id"].as_u64().ok_or_else(|| anyhow!("响应里没有 room_id: {v}"))?;
    let title = d["title"].as_str().unwrap_or("").to_string();
    Ok((id, title))
}

/// 取弹幕服务器地址与鉴权 token。
///
/// 这个接口**要 wbi 签名**：不带 w_rid 一律 `-352`，看起来像 IP 被封，其实是缺签名。
/// 顺带要 buvid cookie——没有设备指纹也会被 -352。
pub fn danmu_token(real_id: u64, login_cookie: &str) -> Result<(Vec<String>, String)> {
    let a = agent();
    // 登录 cookie 与匿名 buvid 都要：前者决定「是不是登录观众」，后者是风控基线。
    let buvid = channel_bili::wbi::buvid_cookie(&a).unwrap_or_default();
    let cookie = match (login_cookie.trim(), buvid.trim()) {
        ("", b) => b.to_string(),
        (c, "") => c.to_string(),
        (c, b) => format!("{c}; {b}"),
    };
    let q = channel_bili::wbi::signed_query(
        &a,
        &cookie,
        vec![
            ("id".into(), real_id.to_string()),
            ("type".into(), "0".into()),
            ("web_location".into(), "444.8".into()),
        ],
    )?;
    let mut req = a
        .get(&format!("{API_DANMU_INFO}?{q}"))
        .set("User-Agent", UA)
        .set("Referer", "https://live.bilibili.com/");
    if !cookie.is_empty() {
        req = req.set("Cookie", &cookie);
    }
    let v: Value = req.call().context("getDanmuInfo 请求失败")?.into_json().context("响应不是 JSON")?;
    if v["code"].as_i64() != Some(0) {
        bail!("getDanmuInfo 返回 code={} msg={}", v["code"], v["message"]);
    }
    let token = v["data"]["token"].as_str().unwrap_or("").to_string();
    if token.is_empty() {
        bail!("拿不到弹幕 token（房间可能不存在或接口变更）");
    }
    // host_list 有多个 CDN，不同房间可用性不一样，必须按顺序都试，不能只信第一个
    let mut hosts: Vec<String> = v["data"]["host_list"]
        .as_array()
        .map(|a| a.iter().filter_map(|h| h["host"].as_str().map(String::from)).collect())
        .unwrap_or_default();
    if hosts.is_empty() {
        hosts.push(WS_HOST.to_string());
    }
    Ok((hosts, token))
}

/// 连一台弹幕服务器并完成鉴权；必须等到 op=8 且 code=0 才算连上，
/// 否则"连上了但一句话都没有"这种情况根本没法定位。
fn connect_and_auth(host: &str, real_id: u64, token: &str, uid: u64) -> Result<Ws> {
    let mut ws = Ws::connect(host)?;
    let auth = serde_json::json!({
        "uid": uid,
        "roomid": real_id,
        "protover": 2,          // 2=zlib；3=brotli 本机没依赖
        "platform": "web",
        "type": 2,
        "key": token,
    });
    ws.send_bin(&packet(7, auth.to_string().as_bytes()))?;
    let deadline = Instant::now() + Duration::from_secs(8);
    while Instant::now() < deadline {
        let buf = ws.recv()?;
        if buf.is_empty() {
            continue;
        }
        if first_op(&buf) == Some(8) {
            parse_packets(&buf, |_| {})?; // code≠0 会在这里 bail
            return Ok(ws);
        }
    }
    bail!("8s 内没等到鉴权回复")
}

/// 采集一个 B 站直播间的弹幕。`on` 返回 false 表示主动收工。
pub fn watch_bili<F: FnMut(&Event) -> bool>(short_room: &str, opts: &Opts, mut on: F) -> Result<()> {
    let (real_id, title) = real_room_id(short_room)?;
    let (hosts, token) = danmu_token(real_id, &opts.cookie)?;
    // DedeUserID 就是 uid；没登录就 0（会被平台按匿名降采样）。
    let uid: u64 = opts
        .cookie
        .split(';')
        .find_map(|p| p.trim().strip_prefix("DedeUserID="))
        .and_then(|v| v.split(';').next())
        .and_then(|v| v.trim().parse().ok())
        .unwrap_or(0);
    eprintln!("弹幕房间 {real_id}「{title}」候选服务器 {} 个", hosts.len());

    let mut ws = None;
    let mut errs: Vec<String> = Vec::new();
    for host in &hosts {
        match connect_and_auth(host, real_id, &token, uid) {
            Ok(w) => {
                eprintln!("弹幕已连接 {host}");
                ws = Some(w);
                break;
            }
            Err(e) => {
                eprintln!("{host} 连不上/鉴权失败: {e}");
                errs.push(format!("{host}: {e}"));
            }
        }
    }
    let mut ws = ws.ok_or_else(|| anyhow!("所有弹幕服务器都没连上：\n{}", errs.join("\n")))?;

    let started = Instant::now();
    let mut last_beat = Instant::now();
    let mut events = 0u64;
    loop {
        if let Some(flag) = &opts.stop {
            if flag.load(std::sync::atomic::Ordering::SeqCst) {
                break;
            }
        }
        if let Some(secs) = opts.seconds {
            if started.elapsed() >= Duration::from_secs(secs) {
                break;
            }
        }
        if last_beat.elapsed() >= Duration::from_secs(30) {
            ws.send_bin(&packet(2, b"[object Object]"))?;
            last_beat = Instant::now();
        }
        let buf = ws.recv()?;
        if std::env::var("STUDIO_DM_DEBUG").is_ok() {
            eprintln!("[dbg] frame {} bytes: {:?}", buf.len(), String::from_utf8_lossy(&buf[..buf.len().min(120)]));
        }
        if buf.is_empty() {
            continue;
        }
        let ts = now_secs();
        let mut stop = false;
        let mut batch: Vec<Event> = Vec::new();
        parse_packets(&buf, |v| {
            if let Some(e) = parse_message(v, ts) {
                batch.push(e);
            }
        })?;
        for e in &batch {
            events += 1;
            if !on(e) {
                stop = true;
                break;
            }
        }
        if stop {
            break;
        }
    }
    eprintln!("弹幕收工：{events} 条，用时 {}s", started.elapsed().as_secs());
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn packet_header_is_16_bytes_big_endian() {
        let p = packet(7, b"hi");
        assert_eq!(p.len(), 18);
        assert_eq!(&p[0..4], &18u32.to_be_bytes());
        assert_eq!(&p[4..6], &16u16.to_be_bytes());
        assert_eq!(&p[8..12], &7u32.to_be_bytes());
        assert_eq!(&p[16..], b"hi");
    }

    #[test]
    fn parse_plain_packets_and_skip_unknown_ops() {
        let mut buf = packet(5, r#"{"cmd":"HEARTBEAT_REPLY"}"#.as_bytes());
        buf.extend(packet(5, r#"{"cmd":"DANMU_MSG","info":[[],[ "666" ],[123,"阿蓝"],[7,"牌子"]]}"#.as_bytes()));
        let mut cmds = Vec::new();
        parse_packets(&buf, |v| cmds.push(v["cmd"].as_str().unwrap_or("").to_string())).unwrap();
        assert_eq!(cmds, vec!["HEARTBEAT_REPLY", "DANMU_MSG"]);
    }

    #[test]
    fn zlib_wrapped_packets_are_unpacked() {
        use std::io::Write as _;
        let inner = packet(5, r#"{"cmd":"SEND_GIFT","data":{"uname":"老王","giftName":"小心心","num":3,"total_coin":3000}}"#.as_bytes());
        let mut enc = flate2::write::ZlibEncoder::new(Vec::new(), flate2::Compression::fast());
        enc.write_all(&inner).unwrap();
        let z = enc.finish().unwrap();

        // 外层包声明 protover=2
        let mut outer = Vec::new();
        outer.extend_from_slice(&((16 + z.len()) as u32).to_be_bytes());
        outer.extend_from_slice(&16u16.to_be_bytes());
        outer.extend_from_slice(&2u16.to_be_bytes());
        outer.extend_from_slice(&5u32.to_be_bytes());
        outer.extend_from_slice(&1u32.to_be_bytes());
        outer.extend_from_slice(&z);

        let mut got = Vec::new();
        parse_packets(&outer, |v| got.push(v.clone())).unwrap();
        let e = parse_message(&got[0], 100).unwrap();
        assert_eq!(e.kind, Kind::Gift);
        assert_eq!(e.user, "老王");
        assert_eq!(e.text, "小心心×3");
        assert!((e.price - 3.0).abs() < 1e-9);
    }

    #[test]
    fn brotli_is_reported_not_swallowed() {
        let mut outer = Vec::new();
        outer.extend_from_slice(&20u32.to_be_bytes());
        outer.extend_from_slice(&16u16.to_be_bytes());
        outer.extend_from_slice(&3u16.to_be_bytes());
        outer.extend_from_slice(&5u32.to_be_bytes());
        outer.extend_from_slice(&1u32.to_be_bytes());
        outer.extend_from_slice(b"xxxx");
        let err = parse_packets(&outer, |_| {}).unwrap_err().to_string();
        assert!(err.contains("brotli"), "错误信息要说清是 brotli：{err}");
    }

    #[test]
    fn messages_map_to_kinds() {
        let chat: Value = serde_json::from_str(
            r#"{"cmd":"DANMU_MSG:4:0:2:2:2:0","info":[["x"],"你好",[42,"阿蓝"],[7,"小蓝牌"]]}"#,
        )
        .unwrap();
        let e = parse_message(&chat, 1).unwrap();
        assert_eq!((e.kind, e.uid, e.user.as_str(), e.text.as_str(), e.medal.as_str()), (Kind::Chat, 42, "阿蓝", "你好", "小蓝牌"));

        let sc: Value = serde_json::from_str(
            r#"{"cmd":"SUPER_CHAT_MESSAGE","data":{"user_info":{"uname":"土豪"},"message":"点首歌","price":30}}"#,
        )
        .unwrap();
        let e = parse_message(&sc, 1).unwrap();
        assert_eq!((e.kind, e.price), (Kind::SuperChat, 30.0));

        let guard: Value = serde_json::from_str(
            r#"{"cmd":"GUARD_BUY","data":{"username":"舰长甲","gift_name":"舰长","num":1,"price":198000}}"#,
        )
        .unwrap();
        let e = parse_message(&guard, 1).unwrap();
        assert_eq!(e.kind, Kind::Guard);
        assert!((e.price - 198.0).abs() < 1e-9);

        // 关注（msg_type=2）不进采集，只有进场要
        let follow: Value = serde_json::from_str(r#"{"cmd":"INTERACT_WORD","data":{"uname":"路人","msg_type":2}}"#).unwrap();
        assert!(parse_message(&follow, 1).is_none());
        let enter: Value = serde_json::from_str(r#"{"cmd":"INTERACT_WORD","data":{"uname":"路人","msg_type":1}}"#).unwrap();
        assert_eq!(parse_message(&enter, 1).unwrap().kind, Kind::Enter);

        // 不认识的不 panic
        assert!(parse_message(&serde_json::json!({"cmd":"ONLINE_RANK_COUNT"}), 1).is_none());
    }

    #[test]
    fn event_serializes_with_type_field() {
        let mut e = Event::new(Kind::Chat, 7);
        e.user = "u".into();
        e.text = "t".into();
        let v = serde_json::to_value(&e).unwrap();
        assert_eq!(v["type"], "chat");
        assert_eq!(v["user"], "u");
    }
}
