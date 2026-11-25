//! studio —— 哨兵 + 录制。
//!
//!   studio probe <url>                        查一次状态
//!   studio watch <url> [--root DIR]           哨兵：开播即建 session、录制（断流自动续录）
//!   studio collect <url> [--download DIR]     内容采集：作品列表 + 下载
//!   studio danmaku <直播间URL> [--seconds N]  弹幕实时采集（B 站）
//!   studio mod list                           列已装模块 + 许可证闸门
//!
//! 还没做：弹幕（长连接）、分析分发。

use anyhow::anyhow;
use channel_bili::BiliChannel;
use channel_douyin::DouyinChannel;
use std::io::Write;
use std::path::{Path, PathBuf};
use std::thread::sleep;
use std::time::Duration;
use std::sync::Arc;
use studio_core::{store, Channel, Collector, Content};
use studio_dl::{EngineKind, Job};
use studio_danmaku::{Event, Kind, Opts as DmOpts};

fn main() -> anyhow::Result<()> {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let Some(cmd) = args.first() else {
        eprintln!("{USAGE}");
        std::process::exit(2);
    };

    if cmd == "gui" {
        let port: u16 = opt(&args, "--port").and_then(|s| s.parse().ok()).unwrap_or(7788);
        let root = opt(&args, "--root").map(PathBuf::from).unwrap_or_else(|| PathBuf::from("sessions"));
        let tick: u64 = opt(&args, "--interval").and_then(|s| s.parse().ok()).unwrap_or(30);
        let host = std::sync::Arc::new(studio_host::Host::new(&root)?);
        if !args.iter().any(|a| a == "--no-open") {
            let url = format!("http://127.0.0.1:{port}");
            std::thread::spawn(move || {
                sleep(Duration::from_millis(400));
                let _ = std::process::Command::new("open").arg(url).status();
            });
        }
        return studio_web::serve(host, port, tick);
    }

    if cmd == "mod" {
        return mod_list(&args.get(1).cloned().unwrap_or_default());
    }

    if cmd == "douyin" {
        return douyin_cmd(&args);
    }

    if cmd == "collect" {
        return collect_cmd(&args);
    }

    if cmd == "danmaku" {
        return danmaku_cmd(&args);
    }

    let url = args.get(1).ok_or_else(|| anyhow!("缺少直播间 URL\n{USAGE}"))?;

    // 抖音通道自己不发请求，靠签名宿主在页面里发（风控只认浏览器里的身份）
    if url.contains("douyin.com") {
        let ch = DouyinChannel::new(signer_base(&args));
        if cmd == "watch" {
            let room = ch.resolve(url)?;
            let root = opt(&args, "--root").map(PathBuf::from).unwrap_or_else(|| PathBuf::from("sessions"));
            let interval: u64 = opt(&args, "--interval").and_then(|s| s.parse().ok()).unwrap_or(60);
            let record = !args.iter().any(|a| a == "--no-record");
            return watch(Arc::new(ch), room, &root, interval, record);
        }
        let room = ch.resolve(url)?;
        let state = ch.probe(&room)?;
        let stream = ch.stream(&room).ok().flatten();
        println!("{}", serde_json::to_string_pretty(&serde_json::json!({
            "signer": signer_base(&args), "room": room, "state": state,
            "stream": stream.map(|s| s.url),
        }))?);
        return Ok(());
    }

    let ch = BiliChannel::new();
    let room = ch.resolve(url)?;

    match cmd.as_str() {
        "probe" => {
            let state = ch.probe(&room)?;
            println!("{}", serde_json::to_string_pretty(&serde_json::json!({
                "room": room, "state": state
            }))?);
        }
        "watch" => {
            let root = opt(&args, "--root").map(PathBuf::from).unwrap_or_else(|| PathBuf::from("sessions"));
            let interval: u64 = opt(&args, "--interval").and_then(|s| s.parse().ok()).unwrap_or(60);
            let record = !args.iter().any(|a| a == "--no-record");
            watch(Arc::new(ch), room, &root, interval, record)?;
        }
        other => return Err(anyhow!("未知命令: {other}\n{USAGE}")),
    }
    Ok(())
}

fn signer_base(args: &[String]) -> String {
    opt(args, "--signer")
        .or_else(|| std::env::var("STUDIO_SIGNER").ok())
        .unwrap_or_else(|| "http://127.0.0.1:7790".into())
}

/// `studio douyin <url>`（一次性查状态）/ `posts`（作品列表+下载）/ `watch`（哨兵）
fn douyin_cmd(args: &[String]) -> anyhow::Result<()> {
    let base = signer_base(args);
    let ch = DouyinChannel::new(base.clone());
    let sub = args.get(1).map(String::as_str).unwrap_or("");

    if sub == "posts" {
        let target = args.get(2).ok_or_else(|| anyhow!("用法: studio douyin posts <主页URL|sec_uid> [--limit N] [--download DIR]"))?;
        let limit: usize = opt(args, "--limit").and_then(|s| s.parse().ok()).unwrap_or(50);
        let posts = ch.posts(target, limit)?;
        println!("{}", serde_json::to_string_pretty(&posts)?);

        if let Some(dir) = opt(args, "--download") {
            let dir = PathBuf::from(dir);
            let mut ok = 0;
            for p in &posts {
                match ch.download(p, &dir) {
                    Ok(path) => {
                        ok += 1;
                        println!("下载 {} → {}", p.aweme_id, path.display());
                    }
                    // 图文作品没有播放地址，跳过不算失败
                    Err(e) => eprintln!("跳过 {}: {e}", p.aweme_id),
                }
            }
            eprintln!("下载完成：{ok}/{} 条 → {}", posts.len(), dir.display());
        }
        return Ok(());
    }

    let target = if sub == "watch" {
        args.get(2).ok_or_else(|| anyhow!("用法: studio douyin watch <直播间URL>"))?
    } else {
        sub
    };
    let room = ch.resolve(target)?;

    if sub == "watch" {
        let root = opt(args, "--root").map(PathBuf::from).unwrap_or_else(|| PathBuf::from("sessions"));
        let interval: u64 = opt(args, "--interval").and_then(|s| s.parse().ok()).unwrap_or(60);
        let record = !args.iter().any(|a| a == "--no-record");
        return watch(Arc::new(ch), room, &root, interval, record);
    }

    let state = ch.probe(&room)?;
    let stream = ch.stream(&room).ok().flatten();
    println!("{}", serde_json::to_string_pretty(&serde_json::json!({
        "signer": base, "room": room, "state": state,
        "stream": stream.map(|s| s.url),
    }))?);
    Ok(())
}

fn opt(args: &[String], name: &str) -> Option<String> {
    let i = args.iter().position(|a| a == name)?;
    args.get(i + 1).cloned()
}

/// 哨兵主循环。三件事：把「未开播 → 开播」变成新 session 目录；把录制交给 Supervisor
/// （它自己负责断流续录、重取地址）；把每次探测写进 stats.jsonl。
fn watch(
    ch: Arc<dyn Channel>,
    room: studio_core::Room,
    root: &Path,
    interval: u64,
    record: bool,
) -> anyhow::Result<()> {
    watch_with_danmaku(ch, room, root, interval, record, true)
}

fn watch_with_danmaku(
    ch: Arc<dyn Channel>,
    room: studio_core::Room,
    root: &Path,
    interval: u64,
    record: bool,
    danmaku: bool,
) -> anyhow::Result<()> {
    println!("哨兵启动: {} {} 每 {}s 探测一次，录制={}", room.platform, room.room_id, interval, record);

    let cfg = recorder::RecorderConfig::default();
    let mut session: Option<store::Session> = None;
    let mut sup: Option<recorder::Supervisor> = None;
    let mut dm: Option<(Arc<std::sync::atomic::AtomicBool>, std::thread::JoinHandle<()>)> = None;
    let mut was_live = false;

    loop {
        let state = match ch.probe(&room) {
            Ok(s) => s,
            Err(e) => {
                // 一次探测失败不该杀掉哨兵，否则网络抖一下就丢一整场
                eprintln!("[{}] 探测失败: {e}", now());
                sleep(Duration::from_secs(interval));
                continue;
            }
        };

        if state.live && !was_live {
            let started_at = state.started_at.unwrap_or_else(now);
            let s = store::open(root, &room, &state, started_at)?;
            println!("[{}] 开播 → {}", now(), s.dir.display());
            println!("[{}] 标题: {}", now(), state.title.as_deref().unwrap_or("-"));

            if record {
                let video_dir = s.dir.join("video");
                let (c, r) = (ch.clone(), room.clone());
                match recorder::Supervisor::spawn(video_dir.clone(), cfg.clone(), move || c.stream(&r)) {
                    Ok(v) => {
                        println!("[{}] 录制中（supervisor 保活）→ video/", now());
                        sup = Some(v);
                    }
                    Err(e) => eprintln!("[{}] 录制起不来: {e}", now()),
                }
            }
            // 弹幕和视频同一个 session 目录：一场直播的所有证据（画面 + 弹幕 + 人气）落在同一处
            if danmaku && room.platform == studio_core::Platform::Bilibili {
                let jsonl = s.dir.join("danmaku.jsonl");
                let room_id = room.room_id.clone();
                let flag = Arc::new(std::sync::atomic::AtomicBool::new(false));
                let f2 = flag.clone();
                let handle = std::thread::spawn(move || {
                    let mut file = match std::fs::OpenOptions::new().create(true).append(true).open(&jsonl) {
                        Ok(f) => f,
                        Err(e) => {
                            eprintln!("弹幕文件打不开: {e}");
                            return;
                        }
                    };
                    while !f2.load(std::sync::atomic::Ordering::SeqCst) {
                        let opts = DmOpts { seconds: None, stop: Some(f2.clone()) };
                        let r = studio_danmaku::watch_bili(&room_id, &opts, |e: &Event| {
                            if f2.load(std::sync::atomic::Ordering::SeqCst) {
                                return false;
                            }
                            if let Ok(line) = serde_json::to_string(e) {
                                use std::io::Write;
                                let _ = writeln!(file, "{line}");
                                let _ = file.flush();
                            }
                            true
                        });
                        if let Err(e) = r {
                            eprintln!("弹幕连接断开: {e}");
                        }
                        if f2.load(std::sync::atomic::Ordering::SeqCst) {
                            break;
                        }
                        sleep(Duration::from_secs(2));
                    }
                });
                dm = Some((flag, handle));
                println!("[{}] 弹幕采集 → danmaku.jsonl", now());
            } else if danmaku {
                println!("[{}] 抖音弹幕暂未接入（要 protobuf + 签名握手），本场只录画面", now());
            }
            session = Some(s);
        } else if !state.live && was_live {
            println!("[{}] 下播", now());
            if let Some(v) = sup.take() {
                let n = v.restarts.load(std::sync::atomic::Ordering::SeqCst);
                v.stop()?;
                println!("[{}] 收尾完成（本场重连 {n} 次）", now());
            } else if let Some(s) = &session {
                // 没在录也要清一次历史残段（上次异常退出留下的）
                let _ = recorder::prune(&s.dir.join("video"), cfg.extension, &cfg);
            }
            if let Some((flag, handle)) = dm.take() {
                flag.store(true, std::sync::atomic::Ordering::SeqCst);
                let _ = handle.join();
                println!("[{}] 弹幕收工", now());
            }
            session = None;
        }

        if let Some(s) = &session {
            s.append_jsonl("stats.jsonl", &serde_json::json!({
                "t": now(), "online_count": state.online_count, "title": state.title
            }))?;
            print!(
                "\r在线 {:>8}  录制:{}  {}   ",
                state.online_count.map(|n| n.to_string()).unwrap_or_else(|| "-".into()),
                if sup.is_some() { "是" } else { "否" },
                state.title.as_deref().unwrap_or("")
            );
            std::io::stdout().flush()?;
        }

        was_live = state.live;
        sleep(Duration::from_secs(interval));
    }
}

/// 内容采集：作品列表 → 可选下载。下载走可插拔引擎（默认 auto：先内置分片，再 yt-dlp）。
fn collect_cmd(args: &[String]) -> anyhow::Result<()> {
    let url = args.get(1).ok_or_else(|| anyhow!("用法: studio collect <主页URL|作品URL> [--limit N] [--download DIR] [--engine auto|http-chunk|ytdlp]"))?;
    let limit: usize = opt(args, "--limit").and_then(|s| s.parse().ok()).unwrap_or(20);
    let engine: EngineKind = opt(args, "--engine").as_deref().unwrap_or("auto").parse()?;
    let as_json = args.iter().any(|a| a == "--json");

    let collector: Box<dyn Collector> = if url.contains("douyin.com") {
        Box::new(DouyinChannel::new(signer_base(args)))
    } else {
        Box::new(BiliChannel::new())
    };

    let items = collector.collect(url, limit)?;
    if items.is_empty() {
        println!("没取到作品（可能要登录，或链接不是主页/作品页）");
        return Ok(());
    }
    if as_json {
        println!("{}", serde_json::to_string_pretty(&items)?);
    } else {
        println!("{:<22} {:<10} {:<8} {:>9} {:>8} {}", "id", "时长", "点赞", "播放", "发布", "标题");
        for c in &items {
            println!(
                "{:<22} {:<10} {:<8} {:>9} {:>8} {}",
                c.id,
                format!("{}s", c.duration_ms / 1000),
                c.like,
                if c.play > 0 { c.play.to_string() } else { "-".into() },
                fmt_time(c.created_at),
                c.title.chars().take(30).collect::<String>()
            );
        }
        println!("共 {} 条", items.len());
    }

    if let Some(dir) = opt(args, "--download") {
        let dir = PathBuf::from(dir);
        std::fs::create_dir_all(&dir)?;
        let (mut ok, mut skip) = (0, 0);
        for c in &items {
            match download_one(&*collector, c, &dir, engine) {
                Ok(Some(p)) => {
                    ok += 1;
                    println!("✓ {} → {}", c.id, p.display());
                }
                Ok(None) => {
                    skip += 1;
                    eprintln!("跳过 {}（没有直链，可能图文或需登录）", c.id);
                }
                Err(e) => eprintln!("✗ {}: {e:#}", c.id),
            }
        }
        println!("下载完成：成功 {ok}，跳过 {skip}，失败 {}，目录 {}", items.len() - ok - skip, dir.display());
    }
    Ok(())
}

/// 弹幕采集：默认打到 stdout（一行一条），`--out` 落 jsonl。
fn danmaku_cmd(args: &[String]) -> anyhow::Result<()> {
    let url = args.get(1).ok_or_else(|| {
        anyhow!("用法: studio danmaku <直播间URL> [--seconds N] [--out danmaku.jsonl]")
    })?;
    let room = room_number(url).ok_or_else(|| anyhow!("不认识的直播间链接: {url}"))?;
    let seconds: Option<u64> = opt(args, "--seconds").and_then(|s| s.parse().ok());
    let mut sink: Box<dyn std::io::Write> = match opt(args, "--out") {
        Some(p) => Box::new(std::fs::File::create(&p)?),
        None => Box::new(std::io::stdout()),
    };

    let opts = DmOpts { seconds, stop: None };
    let mut n = 0u64;
    studio_danmaku::watch_bili(&room, &opts, |e: &Event| {
        n += 1;
        if let Ok(line) = serde_json::to_string(e) {
            let _ = writeln!(sink, "{line}");
        }
        // 人眼看的视图走 stderr，stdout 保持纯 jsonl 可管道
        match e.kind {
            Kind::Chat => eprintln!("[聊] {}: {}", e.user, e.text),
            Kind::Gift => eprintln!("[礼] {} {} ¥{:.1}", e.user, e.text, e.price),
            Kind::SuperChat => eprintln!("[SC ¥{:.0}] {}: {}", e.price, e.user, e.text),
            Kind::Guard => eprintln!("[舰] {} {}", e.user, e.text),
            _ => {}
        }
        true
    })?;
    let _ = sink.flush();
    eprintln!("共收到 {n} 条");
    Ok(())
}

/// live.bilibili.com/123456 → "123456"
fn room_number(url: &str) -> Option<String> {
    let tail = url.split("live.bilibili.com/").nth(1)?;
    let digits: String = tail.chars().take_while(|c| c.is_ascii_digit()).collect();
    (!digits.is_empty()).then_some(digits)
}

fn download_one(
    ch: &dyn Collector,
    c: &Content,
    dir: &Path,
    engine: EngineKind,
) -> anyhow::Result<Option<PathBuf>> {
    let Some(src) = ch.direct(c)? else { return Ok(None) };
    let dest = dir.join(format!("{}.mp4", c.id));
    let job = Job::new(c.id.clone(), src.url, dest).with_headers(src.headers);
    Ok(Some(studio_dl::download(&job, engine)?))
}

fn fmt_time(ts: i64) -> String {
    if ts <= 0 {
        return "-".into();
    }
    // 只打印日期，避免为这一处引时间库
    let days = ts / 86400;
    let (mut y, mut d) = (1970i64, days);
    loop {
        let leap = (y % 4 == 0 && y % 100 != 0) || y % 400 == 0;
        let len = if leap { 366 } else { 365 };
        if d < len {
            break;
        }
        d -= len;
        y += 1;
    }
    let leap = (y % 4 == 0 && y % 100 != 0) || y % 400 == 0;
    let months = [31, if leap { 29 } else { 28 }, 31, 30, 31, 30, 31, 31, 30, 31, 30, 31];
    let (mut m, mut dd) = (0, d + 1);
    for (i, l) in months.iter().enumerate() {
        if dd <= *l {
            m = i + 1;
            break;
        }
        dd -= l;
    }
    format!("{y:04}-{m:02}-{dd:02}")
}

/// 模块清单 + 许可证闸门。读 modules/*/module.json，逻辑在 studio-host 里，
/// GUI 用的是同一份实现，不重复一遍。
fn mod_list(sub: &str) -> anyhow::Result<()> {
    if !sub.is_empty() && sub != "list" {
        return Err(anyhow!("用法: studio mod list"));
    }
    let dir = std::env::var("STUDIO_MODULES")
        .map(PathBuf::from)
        .unwrap_or_else(|_| PathBuf::from("modules"));

    let mods = studio_host::load_modules(&dir);
    println!("{:<16} {:<12} {:<12} {:<26} {}", "模块", "许可证", "隔离", "提供", "状态");

    let mut blocked = 0;
    for m in &mods {
        if m.blocked {
            blocked += 1;
        }
        println!(
            "{:<16} {:<12} {:<12} {:<26} {}",
            m.name,
            m.license,
            m.isolation,
            m.provides.join(","),
            if m.blocked {
                "⛔ 不可分发"
            } else if m.installed {
                "✓"
            } else {
                "缺依赖"
            }
        );
    }
    println!(
        "\n许可证闸门：{}",
        if blocked == 0 {
            "全绿".to_string()
        } else {
            format!("{blocked} 个模块会污染分发授权")
        }
    );
    Ok(())
}

fn now() -> i64 {
    studio_core::now_secs()
}

const USAGE: &str = "\
用法:
  studio gui [--port 7788] [--root DIR] [--interval 秒]   开本地界面（哨兵 + 录制 + 模块）
  studio probe <直播间URL>                                查一次状态
  studio douyin <直播间URL> [--signer URL]                抖音：走签名宿主查一次状态 + 流地址
  studio watch <直播间URL> [--root DIR] [--interval 秒]    哨兵轮询 + 录制（断流自动续录）
  studio danmaku <直播间URL> [--seconds N] [--out 文件]    弹幕实时采集（B 站）
  studio collect <URL> [--limit N] [--download DIR]       内容采集：作品列表 / 下载
                        [--engine auto|http-chunk|ytdlp] [--json] [--signer URL]
  studio mod list                                         列模块与许可证状态";
