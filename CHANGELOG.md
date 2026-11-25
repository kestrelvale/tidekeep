# 版本记录

本文件记录每个版本「能干什么」，不记录「改了什么代码」——能力边界才是版本号的含义。

## v0.7 — 实时弹幕补齐抖音（两个平台都能听了）

v0.5 把 B 站弹幕打通，抖音那一路一直缺。本版补上：抖音弹幕跟 B 站**完全不是一套协议**，
WebSocket 之下的每一层都要自己实现。

- **签名**：`signature=frontierSign(md5(X-MS-STUB))`。STUB 是逐字节固定的模板，算法是 RC4 +
  抖音自定义 base64 表。纯 Rust 手写，并与 Python 参考实现逐字符对拍（单测里断言同一个输入
  得到同一个 16 字符签名）——签名对不上，连接会被静默掐掉，任何功能测试都测不出来。
- **protobuf**：离线环境没有 prost，手写字段遍历器（`crates/danmaku/src/pb.rs`）。
  字段号是**对着 `douyin.proto` 核过的**，不是猜的：礼物 `user=7 / repeatCount=5 / gift=15`、
  `GiftStruct.name=16 / diamondCount=12`，进场 `user=2`，点赞 `user=5 / count=2`。
  手写遍历的好处是 schema 增字段不会让整个解析炸掉。
- **帧**：`gzip(protobuf PushFrame → Response → Message[])`。必须回 ack
  （`PushFrame{logId, payloadType=7}`），并且每 10s 发 WS ping 保活，否则服务端直接掐连接。
- **身份**：`user_unique_id` 从 ttwid 派生（md5 取 19 位、以 7 开头、稳定），反复重连不换 ID。
- **统一出口**：抖音和 B 站落到同一个 `Event` / 同一个 `danmaku.jsonl`，字段一致：
  `chat` / `gift` / `super_chat` / `guard` / `enter` / `like`。
- **哨兵接上**：`studio watch <抖音直播>` 现在开播后同时录画面和弹幕，同一个 session 目录。
- 实测：单房间 30s 收到 16 条真弹幕；`watch --record` 60s 收到 58 条弹幕 + 54MB 画面。
- 丢弃的噪音 10 类（房间统计、在线榜、购物、电商等），只进 DEBUG 日志。

## v0.6 — 登录与密钥（两个平台的身份都落地了）

新增 `account` 模块 + `crates/account`：两平台各自的身份 cookie 现在能取、能存、能验、能用。

- **`studio login bili`**：B 站 TV 扫码登录。手机上打开打印出来的链接确认，轮询到成功自动落盘。
  签名 `sign = md5(参数串 + appsec)` + `md5_hex` 都是仓库里手写的（本机离线无 md5 crate）。
  状态码按语义分：`86101/86039` 未扫码、`86090` 已扫未确认、`86038` 失效 —— 前两个不是错误。
- **`studio login douyin`**：`--cookie "..."` 粘贴导入；不带参数则先建一份匿名身份（自取 `ttwid`，
  20 行，免签免登录），并打印怎么从浏览器取 cookie。
- **`studio whoami`**：真打接口验，不是看文件在不在。`✓` 登录态 / `○` 匿名可用 / `✗` 已失效。
  有账号但 nav 返 `-101` 会明说「SESSDATA 失效」，不装作登录。
- **`studio account list|rm|path`**：账号文件管理，存 `var/accounts/<平台>-<身份>.json`，unix 下 chmod 600。
- **身份真的用上了**（这是本版重点，只存不用等于没做）：
  - B 站：`BiliChannel::with_cookie`，通道所有请求带登录 cookie；弹幕也带，`uid` 取 `DedeUserID`——
    未登录时 `uid=0` 会被平台按匿名降采样，观众名打码成 `高***`，登录后才完整。
  - 抖音：signer 新增 `POST /cookies`，`DouyinChannel::with_identity` 把账号 cookie 灌进签名宿主的
    WKWebView。抖音认的是「一整份浏览器身份」，cookie 光躺硬盘上等于没有。
- **插件清单**：新增 `account`（provides `account`/`credentials.viewer`/`credentials.anchor`）与
  `credentials-open-platform`（**状态=未就绪，写明缺什么**：要平台资质审核拿到 app_secret）。
  加载器现在认清单里的 `missing` 字段，缺口会直接打在 `studio mod list` 上，不再显示成 ✓。
- **踩到的坑**：① 给 `setCookies:completionHandler:` 传 nil 完成回调 → WebKit 调空指针直接段错误，
  必须给真 block；② 猜的 B 站中控台接口（`xlive/app-blink/...`、`app-ucenter/...` 七个）全是 404，
  所以主播态只做「验登录」，文档里标注「中控台接口待抓包取证」——不编端点。
- 未登录抖音弹幕、抖音 `a_bogus` 纯算、密码/短信登录：都**没做**，文档写了原因。

## v0.5 — 实时弹幕（B 站）

新增 `danmaku` 模块 + `crates/danmaku`：B 站直播间弹幕实时采集，并且接进哨兵，开播自动开抓。

- **`studio danmaku <直播间URL> [--seconds N] [--out 文件]`**：stdout 纯 jsonl（`--out` 落文件），
  人眼视图写 stderr。事件五类：`chat` / `gift` / `super_chat` / `guard` / `enter` / `like`，
  字段 `ts/type/uid/user/text/price/medal`。人气值、在线榜、进场特效丢弃（噪音）。
- **哨兵联动**：`studio watch` 见到 B 站房间开播后起弹幕线程写 `<session>/danmaku.jsonl`，
  下播置 stop 收工；抖音房间明确打印「弹幕暂未接入」，不假装成功。
- **全手写长连接**：本机离线、缓存无 tokio / tungstenite / brotli，所以 RFC6455 握手 + 掩码帧、
  B 站 16 字节封包头、zlib 子包递归解包、心跳（30s）都是自己写的。protover=3(brotli) 明确报错不静默。
- **踩到的四个坑**：① `getDanmuInfo` 必须 wbi 签名 + buvid cookie，否则一律 `-352`
  （看着像封 IP，其实只是缺签名）——签名逻辑抽成 `crates/channel-bili/src/wbi.rs` 两边共用；
  ② `host_list` 6 个 CDN 要按序试，且必须等到 `op=8 / code=0` 才算连上；
  ③ 不能一字节一字节读帧，改 16KB 整块读再切帧，否则热门房间接收窗口塞死；
  ④ DANMU_MSG 的 `info[1]` 是文本字符串、`info[2]` 是 `[uid, 用户名, ...]`，不是数组套数组。
- **实测**：房间 545068（德云色，43 万在线）录 70s → 14.9MB mkv + `danmaku.jsonl` 5 条，
  字段完整（含粉丝牌）。房间 7734200 赛事房 25s 收到聊天/进场/点赞/人气各类事件。
- **已知限制**：未登录（uid=0）会被平台打码采样，用户名成 `高***`、条数少于真实值；要全量需登录态。

## v0.4 — 两个插件 × 两个平台（直播采集 + 直接内容采集）

框架不变，把两个插件真的做出来，各覆盖抖音 / B 站：

- **`live-capture`（哨兵 + 录制）**：`studio watch <直播间>` 两平台通用。开播建 session、
  `stats.jsonl` 记在线人数、`video/part_%04d.mkv` 分段录。录制加了三层保活：
  ffmpeg `-reconnect*`（传输层）→ Supervisor 子进程退出即**重新 resolve 地址**续录（退避 1→30s）
  → 段号连续。实测 B 站 147k 在线房间 70s → 5.0MB，h264+aac 可播。
  顺手修了个真事故：`-nostdin` 会让 ffmpeg 在父进程死后继续写盘，改成 stdin 管道当生命线，
  Ctrl-C 时管道关闭 → ffmpeg EOF 自退（实测无残留）。
- **`content-collect`（作品 + 下载）**：`studio collect <URL>` 看域名自动选通道。
  B 站：单作品走 view + playurl（wbi 空间列表已实现，但本机 IP 被风控 -352，见 README）；
  抖音：复用 v0.3 作品列表，并补了「页面 ready 才发请求」——loading 状态下页面内 fetch 直接
  `Load failed`。实测 `--download` 三条落到磁盘，ffprobe 时长与接口一致。
- **可插拔下载引擎**：`studio-dl` crate。`http-chunk`（Range 探测总长、8MiB 分片、4 线程、
  `.part` 目录对账续传、合并后校验长度再原子改名）与 `yt-dlp`（外部进程）二选一，
  `--engine auto|http-chunk|ytdlp`；缺件明确报错不降级。实测 B 站 213s 作品 → 50MB，ffprobe 212.3s。
- **模块清单**：新增 `modules/live-capture`、`modules/content-collect`，`studio mod list` 全绿。

## v0.3 — 抖音内容爬取（作品列表 + 下载）与网络旁听

- **内容爬取 `studio douyin posts <主页URL|sec_uid> [--limit N] [--download DIR]`**：
  分页到够为止（每页 18 条，`max_cursor` 翻页，`has_more` / 空页 / 游标不动三种条件收尾，
  翻页间歇 800ms 防限流）。每条只留运营决策会用的字段：发布时间、时长、点赞/评论/分享/收藏、
  播放地址、封面、是否置顶。
- **作品下载**：`--download DIR` 落 `<aweme_id>.mp4`，已存在且非空直接跳过（幂等）；
  图文作品没有播放地址 → 跳过并说明，不算失败。douyinvod 的 CDN 只认 UA/Referer，不必借道签名宿主。
  实测两条作品落到磁盘 4.7MB / 5.0MB，ffprobe 时长与接口 `duration` 一致。
- **接口配方（实测）**：`/aweme/v1/web/aweme/post/?sec_user_id=..&count=18&max_cursor=0
  &device_platform=webapp&aid=6383&channel=channel_pc_web` 就够，未登录也能出数据。
  少写 `device_platform/aid/channel` → `status_code 5`；多写 `publish_video_strategy_type` /
  `locate_query` 反而被 WAF 断连。旧版 `iesdouyin.com/web/api/v2/aweme/post/` 已废（200 空 body）。
- **网络旁听 `NET_TAP`**：签名宿主在 document-start 注入钩子，旁听页面**自己**发的 fetch/XHR
  响应（`POST /net`，可 `{"clear":true}` 起手）。用途：不猜参数、不拼签名，让站点自己发、我们只看结果。
- **`studio watch` 不再绑死 B 站**：改成吃 `Channel` trait 对象，抖音房间也能进哨兵循环。
  实测 `studio douyin watch <直播间>` → 开播建 `sessions/douyin/<room_id>/<探测时刻>`，按间隔探测。
  注意抖音房间对象里没有任何开播时间字段，session 目录名只能用首次探测时刻。
- 单测补到抖音通道 7 条（sec_uid 解析、作品字段解析、缺字段不 panic）。

## v0.2 — 抖音通道跑通（签名宿主 + 页面内请求）

- **签名宿主 `signer-probe`**：WKWebView + JavaScriptCore，跑平台自己的前端 JS。
  接口 `/health` `/eval` `/sign` `/probe` `/fetch` `/navigate` `/cookies`；`probe` 有 7 项自检
  （js_engine / dom / navigator_ua / canvas_2d / canvas_fingerprint / not_automated / json_bridge），
  全过才算「真 WebKit」。7 项全过是必要的：纯 JS 解释器过不了 `document` 这一项。
- **决定性结论**：抖音不认「外面拼好的 a_bogus + 同会话 Cookie」。同一接口三种打法，
  外面裸请求 403、外面拼签名仍 403、**在页面里 fetch 才 200**。风控认的是浏览器里那个身份整体，
  所以抖音通道的每一次请求都走 `POST /fetch`，本地不拼签名、不拼 Cookie。
- **抖音通道 `channel-douyin`**：resolve（`live.douyin.com/<web_rid>`、`v.douyin.com` 短链）/
  probe（状态、标题、在线人数、昵称）/ stream（flv 拉流地址）。
  `parse_count` 认 `1000+` / `1.2万` / `3亿` 三种写法。
- **端到端实测**：`studio douyin https://live.douyin.com/884584565170` → LA MER 直播中、在线 300、拿到 flv；
  该地址喂 ffmpeg 拉 10 秒 → 10.1MB、时长 10.083s、`-c copy` 成功。

## v0.1 — B 站哨兵 + 录制 + 本地 GUI

- **通道契约**三个动词：`resolve` / `probe` / `stream`。上层管线不认识平台，只认识这三个。
- **B 站通道 `channel-bili`**：只走公开 Web 接口换房间状态与 flv 地址；`room_ref()` 校验域名
  （否则 `space.bilibili.com/50329118` 会被当成房间 50329118）；开播时间手写北京时间解析。
- **录制 `recorder`**：ffmpeg 子进程 `-c copy` 零转码、默认 1800s 分段、停止走 SIGINT→等 30×500ms→kill、
  `prune()` 清废段、`next_index()` 续段。容器默认 mkv：mp4 被杀时没有 moov atom 直接废。
- **宿主管线 `host`**：房间列表持久化（`rooms.json`）、多房间轮询、开播即建 session、退出即收尾。
- **本地 GUI `web`**：一个内嵌单页 + tiny_http，不依赖 node / 前端构建，产物仍是单个可执行文件。
  带 6 个「待建」格子（作品下载 / 去水印 / 素材提取 / 弹幕 / 视频分析 / 矩阵分发）。
- **许可证闸门**：`studio mod list` 按模块清单里的 license 判「⛔ 不可分发」（AGPL / 非商用），
  选型阶段就能看见，而不是等打包才发现。
- **落盘布局**：`sessions/<platform>/<room_id>/<started_at>/`，目录名用开播时间 → 重跑拿回同一目录 = 断点续跑。