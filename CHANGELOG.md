# 版本记录

本文件记录每个版本「能干什么」，不记录「改了什么代码」——能力边界才是版本号的含义。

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