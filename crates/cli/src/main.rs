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
use studio_core::{store, Channel, Collector, Content, Platform};
use studio_dl::{EngineKind, Job};
use studio_danmaku::{Event, Kind, Opts as DmOpts};
use studio_account::{self as account, Account, Kind as AccKind, Poll};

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

    if cmd == "login" {
        return login_cmd(&args);
    }

    if cmd == "whoami" {
        return whoami_cmd(&args);
    }

    if cmd == "account" {
        return account_cmd(&args);
    }

    let url = args.get(1).ok_or_else(|| anyhow!("缺少直播间 URL\n{USAGE}"))?;

    // 抖音通道自己不发请求，靠签名宿主在页面里发（风控只认浏览器里的身份）
    if url.contains("douyin.com") {
        let ch = douyin_channel(signer_base(&args));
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

    let ch = bili_channel();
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
    let ch = douyin_channel(base.clone());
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
            if danmaku {
                let jsonl = s.dir.join("danmaku.jsonl");
                let room_id = room.room_id.clone();
                let plat = room.platform;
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
                        let opts = DmOpts { seconds: None, stop: Some(f2.clone()), cookie: bili_cookie() };
                        let mut on = |e: &Event| {
                            if f2.load(std::sync::atomic::Ordering::SeqCst) {
                                return false;
                            }
                            if let Ok(line) = serde_json::to_string(e) {
                                use std::io::Write;
                                let _ = writeln!(file, "{line}");
                                let _ = file.flush();
                            }
                            true
                        };
                        // 两家协议各自独立，只有落盘格式统一（同一个 Event/jsonl）
                        let r = if plat == Platform::Douyin {
                            studio_danmaku::douyin::watch_douyin(&room_id, &ttwid(), &opts, &mut on)
                        } else {
                            studio_danmaku::watch_bili(&room_id, &opts, &mut on)
                        };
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
        Box::new(douyin_channel(signer_base(args)))
    } else {
        Box::new(bili_channel())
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
        anyhow!("用法: studio danmaku <直播间URL> [--seconds N] [--out danmaku.jsonl] [--signer URL]")
    })?;
    let seconds: Option<u64> = opt(args, "--seconds").and_then(|s| s.parse().ok());
    let mut sink: Box<dyn std::io::Write> = match opt(args, "--out") {
        Some(p) => Box::new(std::fs::File::create(&p)?),
        None => Box::new(std::io::stdout()),
    };

    let mut n = 0u64;
    let mut on = |e: &Event| {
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
    };

    if url.contains("douyin.com") || url.contains("iesdouyin.com") {
        // 抖音要 19 位真实房间号，短号得经签名宿主换一次
        let base = opt(args, "--signer").unwrap_or_else(|| "http://127.0.0.1:7790".into());
        let ch = douyin_channel(base);
        let room = ch.resolve(url)?;
        eprintln!("抖音房间 {}（真实号 {}）", room.url, room.room_id);
        let opts = DmOpts { seconds, stop: None, cookie: String::new() };
        studio_danmaku::douyin::watch_douyin(&room.room_id, &ttwid(), &opts, &mut on)?;
    } else {
        let room = room_number(url).ok_or_else(|| anyhow!("不认识的直播间链接: {url}"))?;
        let opts = DmOpts { seconds, stop: None, cookie: bili_cookie() };
        studio_danmaku::watch_bili(&room, &opts, &mut on)?;
    }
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
        let (mark, tail) = if !m.missing.is_empty() {
            ("未就绪", format!("  缺：{}", m.missing.join("；")))
        } else if m.installed {
            ("✓", String::new())
        } else {
            ("缺依赖", format!("  缺：{}", m.requires.join("；")))
        };
        println!(
            "{:<16} {:<12} {:<12} {:<26} {}{}",
            m.name,
            m.license,
            m.isolation,
            m.provides.join(","),
            if m.blocked { "⛔ 不可分发" } else { mark },
            tail,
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


// ---------------------------------------------------------------- 账号 / 登录

/// 抖音匿名身份的那把 cookie。弹幕 WS 只认它（不认 UA）。
fn ttwid() -> String {
    douyin_cookie()
        .split(';')
        .filter_map(|p| p.trim().strip_prefix("ttwid="))
        .map(|v| v.trim().to_string())
        .next()
        .unwrap_or_default()
}

fn douyin_cookie() -> String {
    account::cookie_header_best(&account::default_dir(), Platform::Douyin)
}

/// 抖音通道：有账号就先把 cookie 灌进签名宿主，之后才算登录身份。
fn douyin_channel(base: impl Into<String>) -> DouyinChannel {
    let base = base.into();
    let cookie = douyin_cookie();
    if cookie.is_empty() {
        return DouyinChannel::new(base);
    }
    match DouyinChannel::with_identity(base.clone(), &cookie) {
        Ok(ch) => {
            eprintln!("（已把抖音登录 cookie 灌进签名宿主）");
            ch
        }
        Err(e) => {
            eprintln!("⚠ 抖音登录 cookie 没灌进去（{e:#}），本次按匿名身份跑");
            DouyinChannel::new(base)
        }
    }
}

fn bili_cookie() -> String {
    account::cookie_header_best(&account::default_dir(), Platform::Bilibili)
}

/// 有登录态就用登录态：高码率流、受限房、未打码弹幕都靠它。
fn bili_channel() -> BiliChannel {
    let cookie = bili_cookie();
    if !cookie.is_empty() {
        eprintln!("（已带上 B 站登录 cookie）");
    }
    BiliChannel::with_cookie(cookie)
}

fn platform_arg(args: &[String]) -> anyhow::Result<Platform> {
    let raw = args
        .get(1)
        .filter(|s| !s.starts_with("--"))
        .cloned()
        .or_else(|| opt(args, "--platform"))
        .ok_or_else(|| anyhow!("要给平台：bili | douyin"))?;
    raw.parse::<Platform>()
}

fn kind_arg(args: &[String]) -> anyhow::Result<AccKind> {
    match opt(args, "--kind") {
        Some(k) => k.parse::<AccKind>(),
        None => Ok(AccKind::Viewer),
    }
}

/// 登录成功后统一收尾：自检一遍（补 uid/名字）、落盘、把结果说到人话。
fn finish_login(acc: &mut Account, dir: &Path) -> anyhow::Result<()> {
    match account::whoami(acc) {
        Ok(w) => {
            if w.logged_in {
                println!("✓ 身份已验证：{}", w.name.as_deref().unwrap_or("(无昵称)"));
                if let Some(u) = w.uid.clone() {
                    println!("  uid={u}");
                    acc.uid = Some(u);
                }
                if let Some(n) = w.name.clone() {
                    acc.name = Some(n);
                }
                if !w.detail.is_empty() {
                    println!("  {}", w.detail);
                }
            } else {
                println!("⚠ cookie 存了，但自检说没登录：{}", w.detail);
            }
        }
        Err(e) => println!("⚠ 自检没跑通：{e}（cookie 照样存，之后可以用 `studio whoami` 复查）"),
    }
    let p = account::save(acc, dir)?;
    println!(
        "已存：{}（{} 个 cookie，权限 600）",
        p.display(),
        acc.cookies.len()
    );
    Ok(())
}

fn login_cmd(args: &[String]) -> anyhow::Result<()> {
    let platform = platform_arg(args)?;
    let kind = kind_arg(args)?;
    let dir = account::default_dir();

    // 路线 1：粘贴浏览器里的 Cookie —— 两个平台都支持，最省事。
    if let Some(hdr) = opt(args, "--cookie") {
        let mut acc = Account::parse_header(platform, kind, &hdr);
        if acc.is_empty() {
            return Err(anyhow!("--cookie 里没解析出任何键值（要形如 \"SESSDATA=xx; bili_jct=yy\"）"));
        }
        // 抖音缺 ttwid 就顺手补一个：没有它连匿名请求都过不了风控。
        if platform == Platform::Douyin && acc.get("ttwid").is_none() {
            match account::douyin_ttwid(&account::http()) {
                Ok(t) => {
                    acc.cookies.insert("ttwid".into(), t);
                    println!("补了一个 ttwid（自取，不用登录）");
                }
                Err(e) => println!("⚠ ttwid 自取失败：{e}（先存着，跑起来可能 403）"),
            }
        }
        return finish_login(&mut acc, &dir);
    }

    match platform {
        Platform::Bilibili => bili_qr_login(kind, &dir),
        Platform::Douyin => {
            // 抖音登录有滑块，程序化不划算；匿名身份（ttwid）才是能自助的那把，
            // 登录态请用 `--cookie` 从浏览器粘过来。
            let mut acc = account::douyin_anon(&account::http(), &dir)?;
            println!("抖音匿名身份已生成（ttwid），够探测直播间 / 拉流 / 看公开数据。");
            println!("要登录态（作品全量、后台流量）请：");
            println!("  浏览器登录 douyin.com → F12 Network → 任取一条请求 → 复制 Cookie 整行 →");
            println!("  studio login douyin --cookie \"<粘贴>\"");
            finish_login(&mut acc, &dir)
        }
        Platform::Other => Err(anyhow!("这个平台还没有登录路径")),
    }
}

fn bili_qr_login(kind: AccKind, dir: &Path) -> anyhow::Result<()> {
    let http = account::http();
    let qr = account::bili_qr_start(&http)?;
    println!("B 站扫码登录（{}）", kind);
    println!("手机上打开下面这个链接确认登录（用 B 站 App 扫码也行）：");
    println!("  {}", qr.url);
    println!("等待扫码…（180s 内有效）");

    let deadline = std::time::Instant::now() + Duration::from_secs(180);
    let mut said_scanned = false;
    loop {
        if std::time::Instant::now() > deadline {
            return Err(anyhow!("二维码超时（180s），重跑一次 `studio login bili`"));
        }
        sleep(Duration::from_secs(2));
        match account::bili_qr_poll(&http, &qr)? {
            Poll::Waiting => {}
            Poll::Scanned => {
                if !said_scanned {
                    println!("已扫码，等手机上点「确认登录」…");
                    said_scanned = true;
                }
            }
            Poll::Expired => return Err(anyhow!("二维码失效了，重跑一次 `studio login bili`")),
            Poll::Done(mut acc) => {
                acc.kind = kind;
                return finish_login(&mut acc, dir);
            }
        }
    }
}

fn whoami_cmd(args: &[String]) -> anyhow::Result<()> {
    let dir = account::default_dir();
    let only_platform = opt(args, "--platform")
        .or_else(|| args.get(1).filter(|s| !s.starts_with("--")).cloned())
        .map(|s| s.parse::<Platform>())
        .transpose()?;
    let only_kind = opt(args, "--kind").map(|s| s.parse::<AccKind>()).transpose()?;

    let mut accs = account::list(&dir)?;
    accs.retain(|a| only_platform.is_none_or(|p| a.platform == p));
    accs.retain(|a| only_kind.is_none_or(|k| a.kind == k));
    if accs.is_empty() {
        println!("{} 里没有匹配的账号。先 `studio login bili` 或 `studio login douyin`。", dir.display());
        return Ok(());
    }

    let mut bad = 0;
    for acc in &accs {
        match account::whoami(acc) {
            Ok(w) => {
                let flag = if w.logged_in {
                    "✓"
                } else if w.usable {
                    "○"
                } else {
                    bad += 1;
                    "✗"
                };
                println!(
                    "{flag} {:<8} {:<6} {:<16} uid={:<12} {}",
                    acc.platform.to_string(),
                    acc.kind.as_str(),
                    w.name.unwrap_or_else(|| "-".into()),
                    w.uid.unwrap_or_else(|| "-".into()),
                    w.detail
                );
            }
            Err(e) => {
                bad += 1;
                println!("✗ {:<8} {:<6} 检查失败：{e}", acc.platform.to_string(), acc.kind.as_str());
            }
        }
    }
    if bad > 0 {
        println!("\n{bad} 把已失效。重新 `studio login <平台> --cookie ...` 覆盖即可。");
    }
    println!("\n✓=登录态  ○=匿名（可用）  ✗=失效");
    println!("抖音登录态只能在 signer 的浏览器里真验证，这里看 cookie 在不在位。");
    Ok(())
}

fn account_cmd(args: &[String]) -> anyhow::Result<()> {
    let dir = account::default_dir();
    match args.get(1).map(String::as_str) {
        Some("list") | None => {
            let accs = account::list(&dir)?;
            if accs.is_empty() {
                println!("（空）{}", dir.display());
            }
            for a in accs {
                println!(
                    "{:<8} {:<6} uid={:<12} name={:<16} {} 个 cookie  {}",
                    a.platform.to_string(),
                    a.kind.as_str(),
                    a.uid.unwrap_or_else(|| "-".into()),
                    a.name.unwrap_or_else(|| "-".into()),
                    a.cookies.len(),
                    account::path_of(&dir, a.platform, a.kind).display()
                );
            }
        }
        Some("rm") => {
            let platform = platform_arg(&args[1..].to_vec().into_iter().collect::<Vec<_>>())
                .or_else(|_| opt(args, "--platform").ok_or_else(|| anyhow!("要给 --platform"))?.parse())?;
            let kind = kind_arg(args)?;
            if account::remove(&dir, platform, kind)? {
                println!("已删 {platform}-{kind}");
            } else {
                println!("没有 {platform}-{kind}");
            }
        }
        Some("path") => println!("{}", dir.display()),
        Some(other) => return Err(anyhow!("account 只认 list / rm / path，不认 {other}")),
    }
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
  studio login <bili|douyin> [--kind viewer|anchor]       登录：B 站扫码 / 抖音自取匿名身份
                        [--cookie \"k=v; k2=v2\"]          或直接粘贴浏览器 Cookie
  studio whoami [--platform bili|douyin] [--kind K]       自检：这把 cookie 还活着吗、是谁
  studio account list | rm --platform P [--kind K]        账号列表 / 删除
  studio mod list                                         列模块与许可证状态";
