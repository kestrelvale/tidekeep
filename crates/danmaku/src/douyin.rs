//! 抖音直播间弹幕（实时长连接）。
//!
//! 三条硬门槛，全部自己实现（离线机器上没有 sm3/prost/websocket 库可用）：
//!   1. 地址签名 `signature=`：网页端 webmssdk 的 frontierSign，RC4 + 自定义 base64 表。
//!      纯算可行，参考实现是 f2 的 `webcast_signature.py`（本仓库 .scratch/ref2/ 下）。
//!   2. 传输：wss，路径 `/webcast/im/push/v2/`，几十个 query 参数 + Cookie: ttwid。
//!   3. 载荷：WebSocket 二进制帧 → gzip → protobuf。PushFrame 套 Response，Response 里
//!      每条 Message 再套一个 method 专属的 protobuf（聊天/礼物/进场/点赞）。
//!
//! 为什么不像通道那样借道签名宿主：WS 在页面里也能开，但抖音的弹幕帧是 gzip+protobuf，
//! 走页面就得把二进制搬出来再搬回去，反而多两层。这里只借 ttwid 一个 cookie，握手自己做。
//!
//! 实测接口（2026-11）：连接成功、收到 WebcastChatMessage / GiftMessage / MemberMessage /
//! LikeMessage / RoomUserSeqMessage / ControlMessage 等；连接后必须按需回 ack，否则服务端会掐。

use crate::pb;
use crate::{Event, Kind, Opts, Ws};
use channel_bili::md5;
use anyhow::{bail, Context, Result};
use flate2::read::GzDecoder;
use std::io::Read;
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

pub const WS_HOST: &str = "webcast5-ws-web-hl.douyin.com";
pub const WS_PATH: &str = "/webcast/im/push/v2/";

/// X-MS-STUB 的模板。字段顺序和取值必须和网页端 SDK 逐字节一致，
/// 因为 signature 是对 md5(这段字符串) 再做签名，差一个字符签名就废。
const STUB_TEMPLATE: &str = "live_id=1,aid=6383,version_code=180800,webcast_sdk_version=1.0.14-beta.0,\
room_id={room_id},sub_room_id=,sub_channel_id=,did_rule=3,\
user_unique_id={uid},device_platform=web,device_type=,ac=,\
identity=audience";

/// s1 字母表：与 X-Bogus 的字母表只差第 28 个字符（'+' 与 '-'）。
const S1: &str = "Dkdpgh4ZKsQB80/Mfvw36XI1R25+WUAlEi7NLboqYTOPuzmFjJnryx9HVGcaStCe=";

const UA: &str = "Mozilla/5.0 (Macintosh; Intel Mac OS X 10_15_7) AppleWebKit/537.36 \
                  (KHTML, like Gecko) Chrome/131.0.0.0 Safari/537.36";

fn now_secs() -> u64 {
    SystemTime::now().duration_since(UNIX_EPOCH).map(|d| d.as_secs()).unwrap_or(0)
}

// ---------- 签名 ----------

/// 生成 signature。随机量三个：标志位、数据块末字节、RC4 密钥。
/// 拆出 `signature_with` 是为了能和参考实现对拍——随机值固定住，输出必须逐字符相同。
pub fn signature(room_id: &str, uid: &str) -> String {
    let mut rng = Rng::from_clock();
    let flag = (rng.next() % 100) as u8;
    let tail = (rng.next() % 255) as u8;
    let key = (rng.next() % 255) as u8;
    signature_with(room_id, uid, flag, tail, key, 1)
}

pub fn signature_with(room_id: &str, uid: &str, flag_r: u8, tail_r: u8, key: u8, index: u64) -> String {
    let stub = STUB_TEMPLATE.replace("{room_id}", room_id).replace("{uid}", uid);
    let mut block = [0u8; 10];
    block[0] = index as u8 & 63;
    block[1] = 0; // envcode >> 8
    block[2] = 0; // envcode
    block[3] = 0; // ubcode
    let empty = md5::md5_digest(&md5::md5_digest(b""));
    block[4..6].copy_from_slice(&empty[14..16]);
    let stub_digest = md5::md5_digest(&hex_decode(&md5::md5_hex(stub.as_bytes())));
    block[6..8].copy_from_slice(&stub_digest[14..16]);
    block[8] = tail_r;
    let mut sum = 0u8;
    for b in &block[..9] {
        sum ^= b;
    }
    block[9] = sum;
    let flags = (1u8 << 6) | ((flag_r & 1) << 4);
    let mut head = vec![flags, key];
    head.extend_from_slice(&rc4(&[key], &block));
    s1_encode(&head)
}

/// 只认小写的 0-9a-f，其他字符当 0；奇数长度丢最后一个（与 SDK 一致）。
fn hex_decode(text: &str) -> Vec<u8> {
    let b = text.as_bytes();
    let mut out = Vec::with_capacity(b.len() / 2);
    let mut i = 0;
    while i + 1 < b.len() {
        let hi = hexval(b[i]);
        let lo = hexval(b[i + 1]);
        out.push(hi << 4 | lo);
        i += 2;
    }
    out
}

fn hexval(c: u8) -> u8 {
    match c {
        b'0'..=b'9' => c - b'0',
        b'a'..=b'f' => c - b'a' + 10,
        _ => 0,
    }
}

fn rc4(key: &[u8], data: &[u8]) -> Vec<u8> {
    let mut box_: [u8; 256] = [0; 256];
    for (i, v) in box_.iter_mut().enumerate() {
        *v = i as u8;
    }
    let mut j = 0usize;
    for i in 0..256 {
        j = (j + box_[i] as usize + key[i % key.len()] as usize) % 256;
        box_.swap(i, j);
    }
    let (mut i, mut j) = (0usize, 0usize);
    let mut out = Vec::with_capacity(data.len());
    for &byte in data {
        i = (i + 1) % 256;
        j = (j + box_[i] as usize) % 256;
        box_.swap(i, j);
        out.push(byte ^ box_[(box_[i] as usize + box_[j] as usize) % 256]);
    }
    out
}

fn s1_encode(data: &[u8]) -> String {
    let tbl = S1.as_bytes();
    let mut out = String::with_capacity(data.len() / 3 * 4 + 4);
    for chunk in data.chunks(3) {
        let mut v = 0u32;
        for (i, b) in chunk.iter().enumerate() {
            v |= u32::from(*b) << (16 - 8 * i);
        }
        out.push(tbl[(v >> 18 & 63) as usize] as char);
        out.push(tbl[(v >> 12 & 63) as usize] as char);
        out.push(if chunk.len() > 1 { tbl[(v >> 6 & 63) as usize] as char } else { '=' });
        out.push(if chunk.len() > 2 { tbl[(v & 63) as usize] as char } else { '=' });
    }
    out
}

/// 三个随机字节的来源：不引入 rand（本地缓存里没有），用时钟 + pid 做种子的 xorshift。
struct Rng(u64);

impl Rng {
    fn from_clock() -> Self {
        let nanos = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map(|d| d.as_nanos() as u64)
            .unwrap_or(0x9e3779b97f4a7c15);
        Self(nanos ^ (u64::from(std::process::id()) << 33) | 1)
    }
    fn next(&mut self) -> u64 {
        let mut x = self.0;
        x ^= x << 13;
        x ^= x >> 7;
        x ^= x << 17;
        self.0 = x;
        x
    }
}

// ---------- 地址 ----------

/// query 值里全是空格括号，必须百分号编码，否则握手行会被拦。
fn pct(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    for b in s.bytes() {
        match b {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'_' | b'.' | b'~' => out.push(b as char),
            _ => out.push_str(&format!("%{b:02X}")),
        }
    }
    out
}

/// 匿名身份的用户号：抖音网页端把它存在 localStorage，是个 19 位数字。
/// 这里从 ttwid 派生，保证同一身份每次重连都用同一个号（服务端会认这个连续性）。
pub fn user_unique_id(ttwid: &str) -> String {
    if ttwid.is_empty() {
        let mut rng = Rng::from_clock();
        return format!("7{:018}", rng.next() % 1_000_000_000_000_000_000u64);
    }
    let d = md5::md5_digest(ttwid.as_bytes());
    let mut n: u64 = 0;
    for b in &d[..8] {
        n = (n << 8) | u64::from(*b);
    }
    format!("{}", 7_000_000_000_000_000_000u64 + n % 999_999_999_999_999_999)
}

pub fn ws_query(room_id: &str, uid: &str, signature: &str) -> String {
    let params: Vec<(&str, String)> = vec![
        ("app_name", "douyin_web".into()),
        ("version_code", "180800".into()),
        ("webcast_sdk_version", "1.0.14-beta.0".into()),
        ("update_version_code", "1.0.14-beta.0".into()),
        ("compress", "gzip".into()),
        ("device_platform", "web".into()),
        ("cookie_enabled", "true".into()),
        ("screen_width", "1920".into()),
        ("screen_height", "1080".into()),
        ("browser_language", "zh-CN".into()),
        ("browser_platform", "MacIntel".into()),
        ("browser_name", "Mozilla".into()),
        ("browser_version", UA.into()),
        ("browser_online", "true".into()),
        ("tz_name", "Asia/Shanghai".into()),
        ("host", "https://live.douyin.com".into()),
        ("aid", "6383".into()),
        ("live_id", "1".into()),
        ("did_rule", "3".into()),
        ("endpoint", "live_pc".into()),
        ("support_wrds", "1".into()),
        ("identity", "audience".into()),
        ("need_persist_msg_count", "15".into()),
        ("insert_task_id", "".into()),
        ("live_reason", "".into()),
        ("room_id", room_id.into()),
        ("heartbeatDuration", "0".into()),
        ("user_unique_id", uid.into()),
        ("cursor", "".into()),
        ("internal_ext", "".into()),
        ("signature", signature.into()),
    ];
    params
        .iter()
        .map(|(k, v)| format!("{k}={}", pct(v)))
        .collect::<Vec<_>>()
        .join("&")
}

// ---------- 帧 ----------

fn dlog(msg: impl AsRef<str>) {
    if std::env::var("STUDIO_DM_DEBUG").is_ok() {
        eprintln!("[dm] {}", msg.as_ref());
    }
}

/// PushFrame 里的 payload（gzip 压缩的一坨 Response）。
fn push_frame_payload(frame: &[u8]) -> Result<Option<(u64, Vec<u8>)>> {
    let log_id = pb::num(frame, 2).unwrap_or(0);
    match pb::buf_of(frame, 8) {
        Some(p) if !p.is_empty() => Ok(Some((log_id, p))),
        _ => Ok(None),
    }
}

fn gunzip(data: &[u8]) -> Result<Vec<u8>> {
    if data.len() > 2 && data[0] == 0x1f && data[1] == 0x8b {
        let mut out = Vec::new();
        GzDecoder::new(data).read_to_end(&mut out).context("gzip 解压失败")?;
        Ok(out)
    } else {
        Ok(data.to_vec()) // 服务端偶尔发不压缩的
    }
}

fn ack_frame(log_id: u64, internal_ext: &str) -> Vec<u8> {
    let mut out = Vec::new();
    pb::put_varint(&mut out, (2u64 << 3) | 0);
    pb::put_varint(&mut out, log_id);
    if !internal_ext.is_empty() {
        pb::put_bytes(&mut out, 7, internal_ext.as_bytes());
    }
    out
}

fn ping_frame() -> Vec<u8> {
    let mut out = Vec::new();
    pb::put_bytes(&mut out, 7, b"hb");
    out
}

/// 把一条 method 的 payload 变成 Event。返回 None 表示这条不关心（高频噪音）。
fn event_of(method: &str, payload: &[u8], ts: u64) -> Option<Event> {
    let user = |field: u32| -> (u64, String) {
        let u = pb::buf_of(payload, field).unwrap_or_default();
        (pb::num(&u, 1).unwrap_or(0), pb::str_of(&u, 3).unwrap_or_default())
    };
    let (kind, text, price, uid, name) = match method {
        "WebcastChatMessage" => {
            let (uid, name) = user(2);
            (Kind::Chat, pb::str_of(payload, 3).unwrap_or_default(), 0.0, uid, name)
        }
        "WebcastGiftMessage" => {
            let (uid, name) = user(7);
            let gift = pb::buf_of(payload, 15).unwrap_or_default();
            // GiftStruct 里 describe(2) 是文案，name 在 16 位；两个都试，谁有用谁。
            let gname = pb::str_of(&gift, 16)
                .filter(|s| !s.is_empty())
                .or_else(|| pb::str_of(&gift, 2))
                .unwrap_or_else(|| "礼物".into());
            let n = pb::num(payload, 5).unwrap_or(1); // repeat_count
            let diamonds = pb::num(&gift, 12).unwrap_or(0); // diamond_count
            // 抖币 → 元：10 抖币 = 1 元
            (
                Kind::Gift,
                format!("{gname} x{n}"),
                diamonds as f64 / 10.0 * n as f64,
                uid,
                name,
            )
        }
        "WebcastMemberMessage" => {
            let (uid, name) = user(2);
            (Kind::Enter, "进场".into(), 0.0, uid, name)
        }
        "WebcastLikeMessage" => {
            let (uid, name) = user(5);
            let n = pb::num(payload, 2).unwrap_or(1);
            (Kind::Like, format!("点赞 x{n}"), 0.0, uid, name)
        }
        other => {
            dlog(format!("忽略 {other}"));
            return None;
        }
    };
    Some(Event { ts, kind, uid, user: name, text, price, medal: String::new() })
}

/// 解一个 Response，把里面每条消息过一遍回调；返回 need_ack 需要的 internal_ext。
fn parse_response(resp: &[u8], ts: u64, on: &mut dyn FnMut(&Event) -> bool) -> Result<String> {
    let mut ext = String::new();
    for (num, val) in pb::fields(resp)? {
        match (num, val) {
            (1, pb::FieldVal::Bytes(msg)) => {
                let method = pb::str_of(&msg, 1).unwrap_or_default();
                let payload = pb::buf_of(&msg, 2).unwrap_or_default();
                if let Some(ev) = event_of(&method, &payload, ts) {
                    if !on(&ev) {
                        bail!("采集被调用方叫停");
                    }
                }
            }
            (5, pb::FieldVal::Bytes(b)) => {
                ext = String::from_utf8(b).unwrap_or_default();
            }
            _ => {}
        }
    }
    Ok(ext)
}

// ---------- 主循环 ----------

/// 收一场直播的弹幕。`room_id` 是 19 位真实房间号（不是 web_rid 短号）。
pub fn watch_douyin(
    room_id: &str,
    ttwid: &str,
    opts: &Opts,
    on: &mut dyn FnMut(&Event) -> bool,
) -> Result<()> {
    let uid = user_unique_id(ttwid);
    let sig = signature(room_id, &uid);
    let query = ws_query(room_id, &uid, &sig);
    let mut headers: Vec<(&str, &str)> = vec![("Origin", "https://live.douyin.com")];
    let cookie = if ttwid.is_empty() {
        String::new()
    } else {
        format!("ttwid={ttwid}")
    };
    if !cookie.is_empty() {
        headers.push(("Cookie", &cookie));
    }
    let mut ws = Ws::connect_full(WS_HOST, &format!("{WS_PATH}?{query}"), &headers)
        .with_context(|| format!("连不上抖音弹幕：{WS_HOST}"))?;
    dlog(format!("已连上，room_id={room_id} uid={uid}"));

    let started = Instant::now();
    let mut last_ping = Instant::now();
    let mut frames = 0u64;
    loop {
        if let Some(secs) = opts.seconds {
            if started.elapsed() >= Duration::from_secs(secs) {
                return Ok(());
            }
        }
        if let Some(stop) = &opts.stop {
            if stop.load(std::sync::atomic::Ordering::Relaxed) {
                return Ok(());
            }
        }
        if last_ping.elapsed() >= Duration::from_secs(10) {
            ws.send_ping(&ping_frame())?;
            last_ping = Instant::now();
        }
        let frame = ws.recv()?;
        if frame.is_empty() {
            continue; // 800ms 没包，正常
        }
        frames += 1;
        let Ok(Some((log_id, payload))) = push_frame_payload(&frame) else {
            dlog(format!("帧 {} 没有 payload，{} 字节", frames, frame.len()));
            continue;
        };
        let raw = gunzip(&payload)?;
        if let Ok(ext) = parse_response(&raw, now_secs(), on) {
            if !ext.is_empty() {
                ws.send_bin(&ack_frame(log_id, &ext))?;
            }
        } else {
            // 回调叫停会让 parse_response 报错退出；这里区分不了，交给下一轮 stop 检查。
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn signature_matches_reference_implementation() {
        // 参考值来自 .scratch/ref2/webcast_signature.py：同一组固定随机量 +
        // 同一 bogusIndex，用 Python 算出来的字符串必须逐字符相同。
        // php 那边 rng 序列: 0.37->flag 37, 0.6117->tail 155, 0.89->key 226
        let got = signature_with("7382517534467115826", "7382524529011246630", 37, 155, 226, 1);
        assert_eq!(got.len(), 16, "签名固定 16 字符，实际 {got}");
        assert_eq!(got, "6/KTDbDeQX4Rp8wO");
    }

    #[test]
    fn stub_and_query_shape() {
        let q = ws_query("7382517534467115826", "7382524529011246630", "abc+/=");
        assert!(q.contains("room_id=7382517534467115826"));
        assert!(q.contains("user_unique_id=7382524529011246630"));
        // '+' 必须编码，否则服务端读到的是空格
        assert!(q.contains("signature=abc%2B%2F%3D"), "{q}");
    }

    #[test]
    fn user_id_derivation_is_stable_and_19_digits() {
        let a = user_unique_id("ttwid-abc");
        assert_eq!(a, user_unique_id("ttwid-abc"));
        assert_eq!(a.len(), 19, "{a}");
        assert_ne!(a, user_unique_id("ttwid-xyz"));
    }

    #[test]
    fn gzip_payload_roundtrip() {
        use flate2::write::GzEncoder;
        use std::io::Write;
        let mut e = GzEncoder::new(Vec::new(), flate2::Compression::default());
        e.write_all(b"hello").unwrap();
        let z = e.finish().unwrap();
        assert_eq!(gunzip(&z).unwrap(), b"hello");
        assert_eq!(gunzip(b"plain").unwrap(), b"plain");
    }

    #[test]
    fn chat_message_decodes() {
        // 手工拼 WebcastChatMessage{user{id=42,nickname=阿蓝}, content=你好}
        let mut user = Vec::new();
        pb::put_varint(&mut user, (1u64 << 3) | 0);
        pb::put_varint(&mut user, 42);
        pb::put_bytes(&mut user, 3, "阿蓝".as_bytes());
        let mut msg = Vec::new();
        pb::put_bytes(&mut msg, 2, &user);
        pb::put_bytes(&mut msg, 3, "你好".as_bytes());

        let ev = event_of("WebcastChatMessage", &msg, 1).unwrap();
        assert_eq!(ev.kind, Kind::Chat);
        assert_eq!(ev.uid, 42);
        assert_eq!(ev.user, "阿蓝");
        assert_eq!(ev.text, "你好");
    }

    #[test]
    fn response_yields_messages_and_ext() {
        let mut chat = Vec::new();
        pb::put_bytes(&mut chat, 1, b"WebcastChatMessage");
        pb::put_bytes(&mut chat, 2, b"");
        let mut resp = Vec::new();
        pb::put_bytes(&mut resp, 1, &chat);
        pb::put_bytes(&mut resp, 5, b"ext-cursor");

        let mut seen = 0;
        let ext = parse_response(&resp, 1, &mut |_| {
            seen += 1;
            true
        })
        .unwrap();
        assert_eq!(seen, 1);
        assert_eq!(ext, "ext-cursor");
    }
}