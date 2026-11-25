# 调研：YunX（云析）+ 开源下载引擎，能否支撑「直播刷屏下载」与「采集时下载资源」

> 调研日期 2026-11-25。证据来源：两个仓库浅克隆后的源码实读（`/tmp/yunx-desktop` 20MB / `tmp/yunx-android` 16MB，均 `--depth 1`）、GitHub API 元数据、grep 结果。
> 结论按【实测】= 读源码/跑命令确认；【推断】= 由结构推得。

---

## 1. 两个仓库是什么

| | CYQawa/YunX | tidain/YunX-Desktop |
|---|---|---|
| 定位 | 安卓端「网盘解析 + 视频平台解析下载 App」 | 同项目的官方 Windows 桌面版（Compose Multiplatform） |
| Star / Fork | 9,009 / 466 | 7,567 / 601 |
| 语言 | Kotlin（Android） | Kotlin（Compose Desktop + JCEF） |
| 许可 | **AGPL-3.0** | **AGPL-3.0** |
| 创建 / 最近 push | 2026-08-06 / 2026-11-13 | 2026-09-05 / 2026-11-13 |
| 规模 | 93MB 仓库 | 304 个 `.kt` / **93,574 行** |

【实测】两者同属一个项目，桌面版 README 明确写「与安卓版 CYQawa/YunX 同属云析项目」。桌面版不是移植玩具：93k 行 Kotlin，含 launcher、installer、browser-extension、docs。

**它做的事**（README + `docs/FEATURES.md`）：
- **网盘直链下载** 11 家：夸克 / UC / 迅雷 / 百度 / 139 / 123 / 115 / 光鸭 / 蓝奏云 / 蓝奏云优享版 + GitHub
- **视频平台解析** 7 家：B 站 / 小红书 / 抖音 / 微博 / 快手 / AcFun / Pixiv（`VideoPlatform` 枚举实读）
- **P2P**：磁力 / BT / ed2k（交给外挂 Gopeed 引擎）
- 浏览器插件（MV3）、中文口令解析、多账号、加密备份、免安装版

**它不是**：直播工具。见第 3 节。

---

## 2. 架构拆解（桌面版，值得抄的部分）

```
Compose Desktop UI
 ├─ data/network/video/   7 个 Parser + HeadlessWebView(JCEF)     ← 解析层
 ├─ data/download/        ChunkDownloader / HlsDownloader /        ← 下载层
 │                        DashMuxer / FfmpegMuxer / MotionPhotoWriter
 ├─ data/preview/         HlsFmp4Streamer / FfplayManager          ← 预览层（边下边播）
 ├─ data/gopeed/          GopeedEngine(728 行) + Provisioner       ← 外部 P2P 引擎
 ├─ data/bridge/          BrowserBridgeServer(本地回环 HTTP)        ← 浏览器扩展接入
 └─ browser-extension/    webRequest 嗅探 + downloads 接管 + popup
```

### 2.1 它自己撞上了和我们一模一样的墙（最有力的外部验证）

`HeadlessWebView.kt` 注释原文【实测】：

> 抖音作品页要由真实浏览器跑完 `acrawler` 反爬挑战 → 重载 → 挂载 → 自己发详情请求，**纯 HTTP 拿不到，必须用 JCEF（完整 Chromium）渲染**。

- 它维护一个**常驻、从不显示**的 `CefBrowser`，`document-start` 注入等价物（JCEF 用 `onLoadStart` 补注），JS 回读走 `CefMessageRouter`。
- 实测耗时（它自己的诊断日志）：首次 `headless_load_start → headless_ready` = **1.8~9.4s**；同进程第二次 1.8s，`ready → extract_ok` 仅 **0.2~0.5s**。→ 因此做了 **prewarm**（启动后后台预热 Cookie 与渲染进程）。
- 结论：**我们的「签名宿主 + 页面内请求」不是偏门打法，是这一行的标准解**。它用 JCEF，我们用 WKWebView，等价物。

> 可借鉴的一条优化：给 `crates/signer` 加 prewarm（启动即加载 www.douyin.com 并跑完挑战），把每次探测的 1.8~9.4s 摊到一次。

### 2.2 下载引擎（ChunkDownloader 660 行 + DownloadManager 3,863 行）

【实测】算法要点，全部是我们 `download()`（ureq 整文件 GET）缺的能力：

- **Range 分片并发**：`HTTP Range` 分片 + 弹性区（"弹性块的文件名即它覆盖的区间"），按**字节顺序**分配保证分片物理相邻、连接复用。
- **续传**：`completedRanges` 从磁盘上乱序完成的弹性块恢复，跳过空缺继续下；暂停以**磁盘实际大小**回写进度，恢复不跳变。
- **慢连接抢占（preempt）**：某路速度远低于同伴 → 断开该连接、**换新连接从已收字节续传**（不丢数据、不退避）；`PREEMPT_MAX` 上限防抖。
- **重试分级**：`CHUNK_RETRIES=3`（瞬时 IO）+ `RANGE_RETRIES=4`（区间失败），指数退避。
- **完整性**：分片级 SHA-256（写时增量算，合并时逐片重算比对），可开全量 SHA-256；不一致拒绝保存。
- **退化路径**：服务端不支持 Range → 退全量单流；`unknownTotal`（无 Content-Length）单独处理。
- **任务持久化**：进度按时间节流落盘（Room），重启后任务与进度恢复；每任务一把互斥锁防暂停/恢复并发写。
- **线程数按平台**：网盘 10 / 视频平台 7 / 通用，最高 512。
- **安全**：`HlsRequestPolicy` 跨域剥 Cookie/Referer；`LogRedactor` 脱敏日志。

**注意许可证**：这套是 AGPL-3.0。**算法可以学，代码不能拷**（我们 MIT 分发会被污染）。在 Rust 里重写 ~300 行即可覆盖 80% 价值。

### 2.3 HLS 下载器与「边下边播」（直播相关，但**不是直播**）

- `HlsDownloader`【实测】：`MAX_SEGMENTS = 20,000`、`MAX_TOTAL_BYTES = 100GB`、`MAX_SEGMENT_BYTES = 512MB`、重定向 5 跳、播放列表 1MB 上限。**有限上限 ⇒ 只面向点播**，没有 `#EXT-X-MEDIA-SEQUENCE` 滑动窗口重载逻辑 ⇒ **不支持直播**。
- `HlsFmp4Streamer`【实测】：把 m3u8 分片实时解出 AU/音频帧 → **重新封装 fragmented MP4，边转边写**；`mvhd/mdhd` duration 写 0 = 直播形态；时间轴按源 PTS 归一（33bit 回绕展开、`EXT-X-DISCONTINUITY` 顺延）；已有 `#EXT-X-MAP` 时走直通模式。
- 它的用途：JavaFX 自带播放器不支持 m3u8（实测），所以自己造了「边下边播」重封装给预览用。**但它不是录制器**（输出给播放器，不落盘为可续录的文件）。
- **可借鉴**：这正是「边录边可播」的做法。我们已经在用 mkv（可播、断电不废），但若要做「边录边预览/边发矩阵」，fMP4 重封装是那条路。

---

## 3. 需求一：直播时「刷屏模式」下载视频 —— ❌ 两家都做不到

【实测，逐条排除了】：

| 查法 | 结果 |
|---|---|
| `grep -r '直播'` 桌面版全仓 | 仅 3 处：HLS 预览注释里的「直播形态」、`Fmp4Builder` 的「直播列表 EXTINF 只是已发布部分」、`HlsFmp4Streamer` 同上。**零产品级直播功能** |
| `grep -r 'live.douyin'`、`isLive` | 0 命中（两个仓库） |
| `grep -r '弹幕'` | 0 命中（两个仓库） |
| `grep -r '刷屏'` | 桌面版仅 1 处，是「防止通知刷屏」的注释。**这个词不是它的功能名** |
| Android 端 `VideoPlatform` | 只有点播平台枚举，无直播入口 |

**判定**：
- YunX = **点播/网盘下载器**。它连抖音直播的解析入口都没有，更谈不上边播边下。
- 它唯一沾边的是 `HlsFmp4Streamer`（流式重封装），但缺三件事：①播放列表持续重载（直播 sliding window）；②断流重连后**追加到同一文件**；③无限时长（上限 20k 段/100GB）。
- **所以「直播刷屏下载」不能靠 YunX 实现，也不能靠「把 YunX 当插件加载」实现。**

### 那谁能实现？（现状盘点）

| 方案 | 直播 | 抖音直播 | 说明 |
|---|---|---|---|
| **我们现有** `crates/recorder` | ✅ | ✅（实测拉 10s 成 10.1MB） | ffmpeg `-c copy` → mkv 分段；缺断流重连/追流 |
| yt-dlp | ✅ 部分 | ❌ 无 extractor | B 站 `BiliLive`、TikTok `tiktok:live`、Twitch/YouTube 可；抖音直播间 `Unsupported URL` |
| YunX（两个仓库） | ❌ | ❌ | 点播工具 |
| 江湖工具箱 | ✅ | ✅ | 但它也没有直播弹幕，且闭源加固 |

**结论：直播追流这条我们自己已经有了地基，缺的是"追流"语义，不是缺一个开源项目。** 具体缺口（按价值排）：
1. **断流重连 + 续写同文件**：ffmpeg 退出后自动重开一段并让 `part_NNNN` 递增（我们已有 `next_index()` 与 `min_valid_secs` 废段清理，只差「异常退出即重启」的循环）。
2. **流地址过期重解析**：抖音 flv 地址带签名时效，长直播必换地址 → 探测侧定期重新 `stream()` 并把新 URL 喂给录制器（需要 recorder 支持"热切换源"）。
3. **边录边可读**：mkv 已可；若要边发矩阵再考虑 fMP4 重封装（借 YunX 的 PTS 归一思路）。
4. **弹幕同步**：两家都没有，得自研（WS + protobuf），开源参考 blivedm（B 站）/ dykb 类项目。

> 关于「刷屏模式」这个词：我在 YunX、江湖工具箱（12 模块 #US 字面量 13,499 条）里都搜不到它。按上下文我理解为**「直播进行中持续追流式下载（边播边下、断流续写）」**。如果你指的是别的（例如「边刷推荐流边批量下视频」），告我一句我再改方案。

---

## 4. 需求二：采集视频/数据时顺带下载资源 —— ✅ YunX 有标准答案

这是 YunX 最值钱的部分，且我们**已经完成了 80% 的铺垫**。

### 4.1 它的机制（【实测】`browser-extension/background.js` 681 行 + `BrowserBridgeServer.kt`）

1. **嗅探（只读）**：`chrome.webRequest.onHeadersReceived` 观察响应头 —— 按扩展名白名单（`mp4|m4v|mkv|webm|flv|f4v|mov|avi|wmv|ts|m3u8|mpd|mp3|m4a|aac|flac|wav|ogg|opus`）+ MIME 白名单（`video/`、`audio/`、`application/octet-stream` 等）+ 体积/文件名，记录候选。
2. **接管**：`chrome.downloads.onCreated` → 立刻 `cancel` + `erase`（防止浏览器自己下一份）→ 把请求 POST 到 `http://127.0.0.1:<port>/hook`。
3. **本地桥**：`BrowserBridgeServer` 提供 `/ping`（返回 app/api/token）、`/hook`、`/bili`（BVID + 清晰度 + 方式）、`/video`（页面链接）；带 **token 鉴权 + CORS 白名单**（`applyCors`，非法 origin 返回 403）。
4. **归还**：用户在弹窗点「归还浏览器下载」→ `chrome.downloads.download` 重新发起。
5. 能力清单还包括：`declarativeNetRequest` 域冷却、`contextMenus` 视频/音频右键「用云析下载此资源」、popup 里让用户单独选线程数（`DownloadPlatform.BROWSER`）。

### 4.2 我们已有 / 还缺

| 环节 | 我们 | 差距 |
|---|---|---|
| 页面内嗅探 | ✅ `crates/signer` 的 `NET_TAP_JS`（document-start hook fetch/XHR，`/net` 取回，上限 40 条/512KB） | 只旁听，**没有筛选与落盘** |
| 浏览器接管 | ❌ | 需要自研 MV3 扩展（小，~300 行）或不做 |
| 本地桥 | ✅ signer 的 HTTP 服务（7790） | 无 token/CORS 设计（本地回环，风险低但应加） |
| 下载执行 | ⚠️ `download()` = 单流 ureq GET，无分片/续传/校验 | **最大缺口** |
| 采集后自动下 | ❌ | `posts()` 只解析不下载（`download()` 需手动逐个调） |

**判定：可行，且不需要 YunX 的代码 —— 需要的是把它的三条设计在 Rust 侧重写。**
- 采集时自动下：给 `Post` 加 `auto_download` 策略（全量/按点赞阈值/按时间窗），`posts_from_sec` 解析完直接投递下载队列。
- 嗅探落盘：`NET_TAP` 里加一层「media 候选判定」（Content-Type/URL 后缀/大小）→ 直接进下载队列。这一条能白捡很多「页面自己发出来的、我们拼不出的」资源。

---

## 5. 开源下载引擎盘点（含许可证闸门）

| 引擎 | 许可 | 规模 | 在我们框架里的角色 |
|---|---|---|---|
| **yt-dlp** | Unlicense（公有领域） | 1,752 extractor / 210k★ | **P0 直接接入**：外部命令 + `--dump-json`。覆盖 B 站全系 / TikTok(含 live) / 小红书 / 微博 / 斗鱼虎牙 |
| **aria2** | GPL-2.0 | — | 可选外部命令（江湖工具箱就这么用）；GPL 只在分发时约束，外部进程调用不污染我们代码 |
| **Gopeed** | **GPL-3.0** | 27,957★，Dart | 只有需要 BT/磁力/ed2k 才用；YunX 的用法是**运行时拉二进制 + 本地 HTTP** 外挂（`GopeedKernelProvisioner`）—— 这正是"外部引擎插件"的模板 |
| **ffmpeg / ffprobe** | LGPL/GPL 构建 | 本机已有 8.1.2 | 已在用（录制 `-c copy`） |
| **YunX ChunkDownloader** | **AGPL-3.0** | 660 行 + 3.8k 行管理器 | ⛔ **算法可学，代码不可拷**（会污染我们 MIT） |
| **StreamCap**（已在 ref/） | MIT | — | 分段/废段过滤已参考过 |

**闸门现状**：`crates/host` 的 `contaminating()` 已拦 AGPL / NON-COMMERCIAL。挂了 YunX / Gopeed / aria2 这类外部件的 `module.json` 必须把真实 license 写进去，让闸门自己判。

---

## 6. 该抄的三件设计（不是代码）

1. **分片下载器**（替代当前单流 GET）：
   - `HTTP Range` 切块 + 按字节序分配 + 建议 chunk 8~16MB、并发 4~8
   - 每块独立重试（瞬时 3 / 区间 4，指数退避）；服务端无 `Accept-Ranges` 退全量
   - `.part` 文件 + 已完成区间从**磁盘实际大小**恢复（不靠内存进度）
   - 分片 SHA-256（可选开销）+ 合并时校验
   - **慢连接抢占**：低于同伴中位数 1/3 的连接断开重连续传 —— 这条是它 3,863 行里最实用的经验
2. **边下边播重封装**（若要做边录边发/边预览）：TS → fMP4，`mvhd duration=0`，PTS 归一 + 33bit 回绕 + `EXT-X-DISCONTINUITY` 顺延；已有 `EXT-X-MAP` 直通。
3. **嗅探桥协议**：`/ping`(app+token) → `/hook`(候选 URL + headers + size) → 下载队列；token 校验 + CORS 白名单。

---

## 7. 落地路线（最小改动优先）

| 优先级 | 做什么 | 改动面 | 预估 |
|---|---|---|---|
| **P0** | `trait Downloader` + `YtDlpDownloader`（外部命令，`--version` 探测，锁版本）；`Post.auto_download` 策略 | `crates/core` + 新 `crates/dl` + `channel-douyin` | 0.5 天 |
| **P0** | `ChunkDownloader`（Rust 重写：Range + 续传 + 重试 + 校验冒烟测试） | 新 `crates/dl/src/chunk.rs` | 1 天 |
| **P1** | 录制追流：断流自动重开段 + 定期重解析流地址热切换 | `crates/recorder` | 0.5 天 |
| **P1** | `NET_TAP` → media 候选筛选 → 自动入下载队列 | `crates/signer` + `crates/dl` | 0.5 天 |
| **P2** | 自研 MV3 扩展（嗅探 + 接管 + 回环桥 token） | 新 `ext/sniffer/` | 1 天 |
| **P2** | 可选外挂 Gopeed（仅当要 BT/磁力） | `modules/dl-gopeed` | 0.5 天 |
| **P3** | 弹幕（两家都没有，纯自研；B 站可先用 blivedm 参考） | 新 `crates/danmaku-bili` | 2~3 天 |

**插件化写法**：以上都套现有 `modules/<name>/module.json`（`provides` / `requires` / `license`），`studio mod list` 的许可证闸门自动拦 AGPL/GPL 分发。

---

## 8. 结论（一句话版）

- **YunX 不能当插件直接加载**：Kotlin/Compose 桌面程序、AGPL-3.0、且**完全没有直播能力**。它的价值是三条设计（分片引擎 / 边下边播重封装 / 浏览器嗅探桥），适合**在 Rust 侧重写**。
- **需求一（直播刷屏下载）YunX 帮不上**；yt-dlp 能覆盖 B 站/TikTok 直播但不能覆盖抖音；抖音靠我们自己的 ffmpeg 追流 + signer 重解析，缺的只是断流重连 30 行逻辑。
- **需求二（采集时下载资源）是 YunX 的强项，而且我们已有 80% 的对应件**（NET_TAP ≈ 嗅探，signer ≈ 页面内请求），补一个分片下载器 + 自动入队即可闭环。
- **它的 JCEF 隐藏浏览器结论与我们完全一致**（"纯 HTTP 拿不到抖音，必须真实 Chromium"），这是外部独立验证，说明我们的架构方向不用改。