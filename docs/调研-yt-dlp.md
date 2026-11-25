# yt-dlp 调研（2026-11-25 实测）

> 对象：https://github.com/yt-dlp/yt-dlp
> 包版本：`2026.11.23`（PyPI，装在 `.scratch/venv`）；仓库统计取自 GitHub API 当天快照。

## 一句话

**yt-dlp 不是"一个下载器"，是"1752 个网站的接口配方库 + 一个下载执行器"。** 它的价值不在下载，在于那 1752 个 extractor 是全世界志愿者日更维护的站点适配层——这部分我们自己永远养不起。

## 1. 基本盘（实测数值）

| 项 | 数值 |
|---|---|
| Star / Fork | 210,414 / 18,626 |
| 许可 | **The Unlicense**（公有领域，随便商用、随便改、无署名要求） |
| 语言 / 运行时 | Python（`pyproject.toml` 要求 3.11+；本机 3.12.8 可用） |
| 提取器数量 | `--list-extractors` = **1752** |
| 官方站点表 | `supportedsites.md` = **1731** 个站点 |
| 发版节奏 | 每夜 nightly + 每日 `dev`，最新正式版 2026-11-23 |
| 仓库活跃度 | 最近 push 2026-11-24（日更级） |
| 血缘 | youtube-dl → youtube-dlc → yt-dlp（youtube-dl 已基本停滞） |

## 2. 它到底能干什么

### 2.1 下载（本职工作）

- **格式选择与合并**：`-f bv*+ba/b`、`-S res:1080,codec:h264`，音视频轨分开时用 ffmpeg 合并。
- **断点续传 / 分片并发**：`-c`、`-N 8`；也能挂外部下载器 `--downloader aria2c`（江湖工具箱用的就是 aria2c + yt-dlp 两套）。
- **后处理**：`-x --audio-format mp3`、`--remux-video mkv`、`--embed-subs`、`--embed-metadata`、`--split-chapters`。
- **输出模板**：`-o "%(uploader)s/%(upload_date)s-%(title)s.%(ext)s"`。

### 2.2 抓数据（对我们更值钱的部分）

- `-J` / `--dump-json` 输出完整元数据（标题、作者、时长、播放量、点赞、封面、字幕轨、每个 format 的 url/分辨率/码率）。
- `--print "%(view_count)s|%(like_count)s"` 直接按字段打印，可当命令行版 API。
- `--write-info-json --write-thumbnail --write-subs --sub-langs all` 落盘成套物料。
- 播放列表/合集/频道/收藏夹/搜索/空间/动态：B 站这一系几乎全有专用 extractor（`BilibiliSeriesList`、`BilibiliFavoritesList`、`BilibiliCollectionList`、`BilibiliSearch`、`BiliBiliDynamic`、`BilibiliSpaceVideo`、`BilibiliWatchlater`）。

### 2.3 直播

- `--live-from-start`：**从开播那一刻开始拉**（靠平台的回看/时间轴分段，B 站/YouTube/Twitch 支持），这正是"哨兵"想要的语义。
- `--wait-for-video 60`：等开播再下，等于一个简易哨兵。
- 82 个带 `live` 的 extractor（huya:live、DouyuTV、tiktok:live、Twitch、YouTube Live…）。

### 2.4 反爬的两个抓手

- `--cookies <file>` / `--cookies-from-browser chrome|safari|firefox`：直接复用浏览器会话。
- 插件体系（`yt-dlp-plugins` / PyPI 包 / `yt_dlp.extractor` 注册自定义 extractor），站点挂了可以自己写补丁不必等上游。

## 3. 今天在我们目标平台上的实测

| 目标 | 结果 | 说明 |
|---|---|---|
| B 站直播 `live.bilibili.com/6` | ✅ `extractor=BiliLive`、`is_live=True`、8 个 format | 可直接当开播探测器 + 流地址来源 |
| B 站视频 `BV1GJ411x7h7` | ✅ 15 个 format、时长正确 | 视频下载/元数据都通 |
| 抖音作品 `douyin.com/video/7689039509728960933` | ❌ `Fresh cookies (not necessarily logged in) are needed` | 有 `Douyin` extractor，但必须带新鲜 cookie |
| 抖音直播间 `live.douyin.com/884584565170` | ❌ `Unsupported URL` | **没有抖音直播 extractor** |
| 快手 | ❌ 站点表里查无 `Kuaishou` | 上游已不维护 |

印证了我们之前的结论：**抖音要靠"浏览器内请求"（我们的签名宿主），不是靠 cookie 拼参**——yt-dlp 也只到"要 cookie"这一步，再往后它没有招。

## 4. 在我们框架里的定位

**定位：下载与元数据适配器（provider），不是采集通道（channel）。**

- 做成 `trait Downloader` 的一个实现：`subprocess(yt-dlp) + --dump-json` 解析，覆盖 **B 站 / TikTok(含 live) / 小红书 / 微博 / 斗鱼 / 虎牙 / YouTube**。
- 抖音那条继续走 `signer` + `channel-douyin`（自己拼最小参数），抖音直播录制继续走 ffmpeg 拉 flv——yt-dlp 在这两个场景下帮不上。
- 依赖方式：**外部命令 + 版本探测**（`yt-dlp --version`），不要 vendored 进仓库（打包版 ~30 MB，且日更）；版本锁在配置里，升级走显式操作。
- 必须写解析兜底：yt-dlp 的 `-J` 结构偶尔变（`formats`/`requested_formats` 差异），解析层要容错并在失败时降级到 `--print` 取单字段。

## 5. 风险

- **破坏性变更频繁**：它每天合并，字段/参数偶有移除（如 `--sponsorblock-*` 迁名）。锁版本 + 集成测试（拿 3 个固定 B 站 URL 跑 `-J` 断言）是必须的。
- **不是"免登录万能钥匙"**：抖音、小红书等仍要 cookie；cookie 过期即失败，需要"重取 cookie"的运维路径（我们的签名宿主天然解决这个）。
- **合规**：Unlicense 对代码无约束，但**平台条款与内容版权是另一回事**——只下自己有权使用的内容。

## 6. 顺带一个对照

江湖工具箱把 `yt-dlp.exe`（PyInstaller 打的 Windows 单文件，13.9 MB）作为"兜底下载器"塞在 `MinApp/` 里，说明业内默认做法就是：**能调 yt-dlp 的平台交给它，不能调的（抖音直播）自己写**。我们的架构选择与之一致，只是把"自己写"的那部分换成了 Rust 通道 + 签名宿主。