//! 自媒体工作台内核：数据形状 + 通道契约。
//!
//! 设计原则：插件按「采集通道」竖切，不按「功能 × 平台」切。
//! 一个通道负责把一个平台的直播状态/流地址/事件序列喂进统一的数据形状，
//! 上层的录制、分析、分发、看板只认这些形状，不认识任何平台。

use serde::{Deserialize, Serialize};
use std::fmt;
use std::str::FromStr;

pub mod store;

/// 当前 unix 秒。全工作台统一用这个，避免各处 SystemTime 样板。
pub fn now_secs() -> i64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_secs() as i64)
        .unwrap_or(0)
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Platform {
    Bilibili,
    Douyin,
    Other,
}

impl fmt::Display for Platform {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let s = match self {
            Platform::Bilibili => "bilibili",
            Platform::Douyin => "douyin",
            Platform::Other => "other",
        };
        f.write_str(s)
    }
}

impl FromStr for Platform {
    type Err = anyhow::Error;
    fn from_str(s: &str) -> Result<Self, Self::Err> {
        match s.to_ascii_lowercase().as_str() {
            "bilibili" | "bili" | "b站" => Ok(Platform::Bilibili),
            "douyin" | "抖音" => Ok(Platform::Douyin),
            "other" => Ok(Platform::Other),
            other => anyhow::bail!("未知平台: {other}"),
        }
    }
}

/// 一个直播间。`room_id` 必须是平台内部真实 ID，不是短号/别名——
/// 短号只在 `resolve` 那一刻存在，落盘一律存真实 ID。
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Room {
    pub platform: Platform,
    pub room_id: String,
    pub url: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub host_id: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub host_name: Option<String>,
}

/// 一次探测的结果。`live` 由通道自己判定，上层只做 diff。
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct RoomState {
    pub live: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub title: Option<String>,
    /// 在线人数/热度。各平台口径不同，只用于趋势，不做跨平台比较。
    #[serde(skip_serializing_if = "Option::is_none")]
    pub online_count: Option<u64>,
    /// 本场开播时间（unix 秒）。
    #[serde(skip_serializing_if = "Option::is_none")]
    pub started_at: Option<i64>,
}

/// 可直接喂给 ffmpeg 的流地址。
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct StreamSource {
    pub url: String,
    /// 必须随请求带上的头（Referer / User-Agent / Cookie），ffmpeg 用 `-headers` 传。
    pub headers: Vec<(String, String)>,
}

/// 通道契约。目前只有三个动词——第四个（弹幕/事件序列）等第二个平台落地时再加，
/// 因为弹幕是长连接、和状态探测不同传输层，硬塞进同一个 trait 只会把两边都拧歪。
pub trait Channel: Send + Sync {
    fn platform(&self) -> Platform;

    /// URL → Room。必须把短链、短号、分享链接都归一成真实 room_id。
    fn resolve(&self, url: &str) -> anyhow::Result<Room>;

    /// Room → 当前状态。每次调用就是一次网络请求，调用方负责限速。
    fn probe(&self, room: &Room) -> anyhow::Result<RoomState>;

    /// Room → 可录流地址。未开播返回 None（不是错误）。
    fn stream(&self, room: &Room) -> anyhow::Result<Option<StreamSource>>;
}

// ---------------------------------------------------------------------------
// 内容采集（第二类插件：直接内容采集）
//
// 和 Channel 分开的第二个 trait：Channel 是「一直会变的直播状态」，Collector 是
// 「一次取完的作品列表」。两者的失败语义、限速方式、调用节奏都不同，硬塞进一个
// trait 会让两边都变丑（同 dl-vod / dl-live 分开的理由）。
// ---------------------------------------------------------------------------

/// 一条作品/视频。字段是各平台的最小公约数，平台私有字段不进这里。
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Content {
    pub platform: Platform,
    /// 平台内稳定 ID（B 站 bvid、抖音 aweme_id）。落盘文件名用它。
    pub id: String,
    #[serde(default)]
    pub title: String,
    /// 发布时间（unix 秒），未知为 0
    #[serde(default)]
    pub created_at: i64,
    #[serde(default)]
    pub duration_ms: u64,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub play_url: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub cover: Option<String>,
    #[serde(default)]
    pub play: u64,
    #[serde(default)]
    pub like: u64,
    #[serde(default)]
    pub comment: u64,
    #[serde(default)]
    pub share: u64,
    #[serde(default)]
    pub collect: u64,
}

impl Content {
    pub fn new(platform: Platform, id: impl Into<String>) -> Self {
        Self {
            platform,
            id: id.into(),
            title: String::new(),
            created_at: 0,
            duration_ms: 0,
            play_url: None,
            cover: None,
            play: 0,
            like: 0,
            comment: 0,
            share: 0,
            collect: 0,
        }
    }
}

/// 内容采集通道。输入可以是作者主页 / 合集 / 单个作品链接。
pub trait Collector: Send + Sync {
    fn platform(&self) -> Platform;

    /// 拉取最多 `limit` 条。返回顺序按平台默认（一般新→旧）。
    fn collect(&self, input: &str, limit: usize) -> anyhow::Result<Vec<Content>>;

    /// 取可下载直链。有些平台列表接口不给直链，需要再请求一次（B 站要 cid）。
    /// 给不出（图文/需要登录）返回 None，不是错误。
    fn direct(&self, content: &Content) -> anyhow::Result<Option<StreamSource>>;
}
