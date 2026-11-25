# self-media studio

自媒体工作台。四件事：哨兵监听 → 内容抓取 → 分析分发 → 运营决策。

**当前状态：可跑的 macOS 版工具箱 v0.5。** 本地 Web GUI + 多房间哨兵 + 自动录制 + 实时弹幕 + 模块格子 + 许可证闸门，
外加**签名宿主**（WKWebView 跑平台自己的 JS，页面内发请求）和**抖音通道**——抖音已能查到开播状态、
拿到流地址并真的录下来。

![界面](docs/gui.png)

## 跑起来

工具链装在仓库内（`.rustup/` + `.cargo-home/`），因为这台机器的 Homebrew rustc 是 x86_64 构建、
和 arm64 的 CommandLineTools 链接不上。`./run.sh` 第一次跑会自动装，之后就是 cargo 的薄包装。

```sh
./run.sh test

# 图形界面（默认 127.0.0.1:7788，自动开浏览器）
./run.sh run --bin studio -- gui

# 命令行
./run.sh run --bin studio -- probe https://live.bilibili.com/6
./run.sh run --bin studio -- watch https://live.bilibili.com/6 --interval 60
./run.sh run --bin studio -- mod list
```

GUI 的根目录默认是 `sessions/`，可以 `--root` 换；`--interval` 是探测间隔（秒）。

## 结构

```
crates/core          数据形状 + Channel 契约 + 落盘布局（无平台知识）
crates/channel-bili  B 站通道（resolve / probe / stream）
crates/recorder      ffmpeg 子进程录制（分段 / 废段清理 / 断点续段）
crates/host          房间列表持久化 + 多房间哨兵 + 产物索引 + 模块清单
crates/web           本地 Web GUI（内嵌单页，不依赖 node/前端构建）
crates/channel-douyin 抖音通道（借道签名宿主，本地不拼签名/不拼 Cookie）
crates/signer        签名宿主：WKWebView + JavaScriptCore，页面内 eval/sign/fetch/cookies
crates/danmaku       弹幕采集（B 站 WS 长连接，手写 RFC6455 + 封包解析）
crates/dl            可插拔下载引擎（http-chunk 内置 / yt-dlp 外部）
crates/cli           studio gui | probe | watch | danmaku | collect | douyin | mod
modules/*/module.json  模块清单（带 license，供闸门检查）
```

界面不用 Tauri/Electron：那些要 node + 前端构建链，而这里只有一页，
一个内嵌 HTML + 一个 HTTP 服务就够，产物仍是单个可执行文件。

通道契约三个动词，够用为止：

| 动词 | 职责 |
|---|---|
| `resolve(url) -> Room` | 短链/短号归一成真实 room_id |
| `probe(Room) -> RoomState` | 一次探测：live / 标题 / 在线 / 开播时间 |
| `stream(Room) -> StreamSource` | 可喂 ffmpeg 的地址 + 必需请求头 |

弹幕是长连接、和状态探测不同传输层，等第二个平台落地再单独开 trait，不硬塞进这个。

## 落盘

```
sessions/<platform>/<room_id>/<started_at>/
    meta.json       Room + RoomState 快照
    video/part_0000.mkv   每段 1800s，-c copy 不转码
    danmaku.jsonl   未实现
    stats.jsonl     {"t","online_count","title"}
    transcript.jsonl
```

目录名用**开播时间**当 session id，进程崩了重跑同一个房间会拿回同一个目录，接着写就是断点续跑；
录制续段按已有段数往后编号，不覆盖旧文件。

容器默认 **mkv 不是 mp4**：进程被杀时 mp4 最后一段没有 moov atom 直接废，mkv 不会。

## 许可证闸门

`studio mod list` 会标出每个模块的许可证，AGPL / 非商用许可直接判「⛔ 不可分发」。
理由：这类项目被包进分发物会污染整个产品的授权，而选型阶段没人记得，所以让它一条命令就能看见。

## 签名宿主

抖音这类平台的接口要 `a_bogus` / `X-Bogus` 类参数，算法靠平台下发的前端 JS 算。
江湖工具箱的做法是 MinApp：WebView2 渲染页面 + Esprima 解析 + Jint 在自家进程里执行那段 JS。
macOS 上的等价物就是 **WKWebView + JavaScriptCore**（系统自带），要跑的是平台自己的 JS，
而 JS 是明文——**不需要碰任何加壳二进制**。

```sh
# 起一个宿主（6790 换成你要的端口），页面停在目标站
./target/debug/signer-probe serve --port 7790 --url https://www.douyin.com/ --timeout 60

./target/debug/signer-probe probe                       # 7 项自检
./target/debug/signer-probe sign douyin-a-bogus '<query string>'
./target/debug/signer-probe cookies                     # 同会话 Cookie 头
```

宿主提供的 HTTP 接口：

| 接口 | 用途 |
|---|---|
| `GET /health` | 活着没 |
| `POST /eval` | 在页面里跑一段 JS（返回 JSON） |
| `POST /sign` | `{preset:"douyin-a-bogus", arg}`，顺带返回同会话 cookie |
| `POST /probe` | 不等就绪，直接问页面现在什么样（诊断用） |
| `POST /fetch` | `{url,method,headers,body}`：**在页面里**发请求 |
| `POST /navigate` | `{url}` 换页 |

### 关键结论：页面内发请求，而不是外面拼签名

实测同一接口三种打法：

| 打法 | 结果 |
|---|---|
| 外面裸请求 | `403 Blocked by ArgusSecurityPlugin Uifid Not Found` |
| 外面拼 `a_bogus` + 同会话 Cookie | 还是 403 |
| **在页面里 `fetch`** | **200，正常返回数据** |

抖音认的不是"签名 + Cookie 这堆参数"，而是**浏览器里那个身份整体**（指纹、cookie、页面自己挂的
fetch/XHR 钩子）。所以抖音通道的每一次请求都走 `POST /fetch`，本地不拼签名、不拼 Cookie。

两个已经踩过的坑，写下来免得重犯：

- 抖音会把 `www.douyin.com/` 送到 `/jingxuan`（精选版），那个页面**没有 `sign`，只有 `frontierSign`**。
  所以就绪条件是 `sign || frontierSign` 存在，而不是固定等某一个。
- WebKit **不接受 `evaluateJavaScript` 返回 Promise**（会报 unsupported type），
  所以异步结果先落在 `window.__studio_async` 上，外面轮询取。

```sh
# 抖音：URL → 状态 → 流地址，一条命令
STUDIO_SIGNER=http://127.0.0.1:7790 ./target/debug/studio douyin https://live.douyin.com/252427709285
```

## 两个插件 × 两个平台（v0.4）

框架按「插件竖切」，v0.4 先把两个插件做出来，平台各两家：

| 插件 | 干什么 | 抖音 | B 站 |
|---|---|---|---|
| `live-capture` | 哨兵 → 开播建 session → 分段录制（断流续录） | ✓ | ✓ |
| `content-collect` | 作品列表 + 整片下载 | ✓ | ✓ |

```sh
# 内容采集：一条命令通吃两平台（看 URL 自动选通道）
./target/debug/studio collect https://www.bilibili.com/video/BV1GJ411x7h7
./target/debug/studio collect https://space.bilibili.com/<mid> --limit 20 --download vods/
STUDIO_SIGNER=http://127.0.0.1:7790 \
  ./target/debug/studio collect https://www.douyin.com/user/<sec_uid> --limit 20 --download vods/

# 选下载引擎：auto（默认，先内置分片再 yt-dlp）/ http-chunk / ytdlp
./target/debug/studio collect <URL> --download vods/ --engine http-chunk
```

引擎清单写在 `modules/content-collect/module.json` 里：`http-chunk` 是内置（Range 分片 + 4 线程 +
磁盘对账续传），`yt-dlp` 是外部可选（缺件时明确报「缺 yt-dlp」，不静默降级）。引擎只影响新任务。

**直播侧没有引擎选择**：唯一执行体是 ffmpeg，给第二个选项是假选项。

哨兵录制三层保活：ffmpeg 自带 `-reconnect`（传输层抖动）→ Supervisor 在子进程退出后重新
**取地址**再起一段（地址会过期，复用旧地址是断流主因）→ 段号连续，整场仍是同一个 session 目录。
实测：B 站 77 万在线房间录 70s → 5.0MB mkv，h264+aac，ffprobe 时长对得上；Ctrl-C 后 ffmpeg 自己退，
不留孤儿进程（stdin 管道当生命线）。

## 弹幕采集（B 站 + 抖音，v0.5 / v0.7）

B 站弹幕走 WebSocket 长连接。这台机器离线、缓存里没有 tokio / tungstenite，所以 RFC6455 握手、
掩码帧、B 站 16 字节封包、zlib 解包全部手写（`crates/danmaku`）。

```sh
# 单房间抓 60 秒，stdout 是纯 jsonl（人眼视图走 stderr）
./target/debug/studio danmaku https://live.bilibili.com/545068 --seconds 60 --out dm.jsonl

# 哨兵里自动开：开播建 session 后，B 站房间同时抓弹幕 → <session>/danmaku.jsonl
./target/debug/studio watch https://live.bilibili.com/545068
```

事件只有五类（`type` 字段）：`chat` / `gift` / `super_chat` / `guard` / `enter` / `like`。
人气值变动、在线榜、进场特效这些高频噪音直接丢——两小时直播几十万行全是噪音，运营决策用不上。

```json
{"ts":1795585915,"type":"chat","uid":3461565214886148,"user":"月藏雾I","text":"好猛的妮蔻","price":0.0,"medal":"德云色"}
```

四个坑（都是实测踩出来的，不是猜的）：

1. **`getDanmuInfo` 必须 wbi 签名 + buvid cookie**。不带 `w_rid` 一律 `-352 风控校验失败`，
   看起来像 IP 被封，其实只是没签名。签名逻辑抽到了 `crates/channel-bili/src/wbi.rs`，两边共用。
2. **`host_list` 有 6 个 CDN，必须按序试**，并且要等到 `op=8` 且 `code=0` 才算真连上——
   「连上了但一句话都没有」如果不校验鉴权回复，根本没法定位。
3. **不能一字节一字节读帧**。整块 16KB 读再逐帧切；否则热门房间一秒几百个包，接收窗口塞死，
   后面全是延迟。
4. **protover=3 是 brotli**，本机没有依赖，遇到明确报错（含 "brotli" 字样），不静默丢包。

一个已知限制：**未登录（uid=0）会被平台打码采样**——用户名变成 `高***`，`uid` 为 0，
条数明显少于真实弹幕（实测德云色 43 万在线房间 40s 只有 6 条）。要完整弹幕得带登录 cookie。

### 抖音弹幕（v0.7）

跟 B 站完全不是一套：`wss://webcast5-ws-web-hl.douyin.com/webcast/im/push/v2/`，
帧是 `gzip(protobuf PushFrame → Response → Message[])`，每个包都要签名和回 ack。

```sh
./target/debug/studio danmaku https://live.douyin.com/884584565170 --seconds 30 --out dm.jsonl
```

1. **签名 `signature=frontierSign(md5(X-MS-STUB))`**：STUB 是逐字节固定的模板（room_id / user_unique_id
   填进去），算法是 RC4 + 抖音自定义 base64 表。纯手写，并与 Python 参考实现对拍到字符串完全相同
   （单测 `signature_matches_reference_implementation` 逐字符断言）。
2. **protobuf 手写字段遍历**，不引入 prost（离线缓存里没有）：只要字段号对了，schema 增删字段不会
   让整个解析炸掉。字段号不是猜的——对着 `douyin.proto` 核过：礼物 `user=7 / repeatCount=5 / gift=15`、
   `GiftStruct.name=16 / diamondCount=12`，进场 `user=2`，点赞 `user=5 / count=2`。
3. **必须回 ack**（`PushFrame{logId, payloadType=7}`），并且每 10s 发一次 WS ping 保活，否则服务端掐连接。
4. **`user_unique_id` 从 ttwid 派生**（md5 取 19 位、以 7 开头、稳定），这样同一个身份反复连不会每次
   换 ID 触发风控。

实测（LA MER 直播间 884584565170，真实 room_id 7711859197545417507）：30s 收到 16 条，
哨兵 `watch` 60s 收到 58 条弹幕 + 54MB 画面，弹幕与画面同目录。

被丢弃的噪音（只打 DEBUG 日志）：`WebcastRoomStatsMessage`、`WebcastRoomUserSeqMessage`、
`WebcastRoomRankMessage`、`WebcastLiveShoppingMessage`、`WebcastLiveEcomGeneralMessage` 等 10 类。

## 内容爬取（抖音，v0.3）

```sh
# 列作品（主页 URL 或裸 sec_uid 都行），最多 30 条
./target/debug/studio douyin posts https://www.douyin.com/user/<sec_uid> --limit 30
# 顺手把本体视频下到磁盘（幂等，已下过的跳过）
./target/debug/studio douyin posts https://www.douyin.com/user/<sec_uid> --limit 30 --download vods/
```

接口配方（实测，未登录可用）：

```
/aweme/v1/web/aweme/post/?sec_user_id=<sec>&count=18&max_cursor=<cursor>
  &device_platform=webapp&aid=6383&channel=channel_pc_web
```

少写 `device_platform/aid/channel` 会返 `status_code 5`；多写 `publish_video_strategy_type`
这类反而被 WAF 断连。别照抄页面自己那 40 个参数：那是给重放用，重放只会拿到 JS 挑战页。

## 还没做

- B 站空间列表走 wbi 签名，本机 IP 已被计数（-352 / -799）：单作品必达，主页列表要换 IP 或带登录 cookie
- B 站弹幕未登录会被打码/采样（`高***`、uid=0）：要全量得接登录态
- 搜索接口要登录态（`status_code 2483`），需要接登录
- 作品下载：可整段外包 Douyin_TikTok_Download_API（Apache-2.0，REST + MCP + Docker）
- 分析 / 分发 / 看板

## 登录与密钥（v0.6）

两个平台都没有「一个 API Key 走天下」这回事。所谓「两把密钥」，是两套**身份 cookie**加各自的签名：

| | 普通用户（观众态） | 直播后台（主播态） |
|---|---|---|
| B 站 | `SESSDATA`/`bili_jct`/`DedeUserID` + wbi 签名 | 主播号 cookie（结构相同，账号须有直播间）；中控台接口**待取证** |
| 抖音 | `ttwid`/`msToken`/`webid` + `a_bogus`/frontierSign | 创作者中心 cookie，或开放平台凭证（要资质） |

```bash
studio login bili                  # TV 扫码，手机确认
studio login douyin --cookie "..." # 浏览器 F12 → Network → 复制 Cookie
studio login douyin                # 不登录：自取 ttwid 建匿名身份
studio whoami                      # 真打接口验：✓ 登录 / ○ 匿名 / ✗ 失效
```

存 `var/accounts/<平台>-<身份>.json`（权限 600），cookie 不进日志、不上云。

**身份是会用上的，不是只存着**：B 站通道与弹幕都带登录 cookie（未登录弹幕打码成 `高***`）；
抖音在启动通道时把 cookie 灌进签名宿主的 WKWebView —— 抖音认的是「一整份浏览器身份」，
cookie 不灌进去就只是一份硬盘上的文本。

不做：`a_bogus` 纯算（核心是 SM3，要新依赖且慢，页面内请求更划算）、密码/短信登录（有滑块）。
开放平台做成独立插件 `credentials-open-platform`，现在**未就绪**，缺 app_secret（要平台审核）。
