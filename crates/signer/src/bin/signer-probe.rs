//! 签名宿主的命令行入口，也是它的自检工具。
//!
//!   signer-probe probe                      跑内置自检（证明"真 WebKit"该有的东西都在）
//!   signer-probe eval '<js 表达式>'           跑一段 JS，结果按 JSON 打印
//!   signer-probe has byted_acrawler          页面里有没有某个全局对象
//!   signer-probe sign douyin-a-bogus '<url>' 用现成签名器算一个
//!   signer-probe serve [--port 7790] [--url https://www.douyin.com/]

use std::time::Duration;

use anyhow::Result;
use serde_json::{json, Value};
use studio_signer::{douyin_a_bogus_js, serve, Config, Signer};

fn main() {
    if let Err(e) = run() {
        println!("{}", json!({ "ok": false, "error": format!("{e:#}") }));
        std::process::exit(1);
    }
}

fn flag(args: &[String], name: &str) -> Option<String> {
    let i = args.iter().position(|a| a == name)?;
    args.get(i + 1).cloned()
}

fn run() -> Result<()> {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let cmd = args.first().map(String::as_str).unwrap_or("probe");

    let mut cfg = Config::default();
    if let Some(u) = flag(&args, "--url") {
        cfg.base_url = Some(u);
    }
    if let Some(t) = flag(&args, "--timeout") {
        cfg.timeout = Duration::from_secs(t.parse().unwrap_or(30));
    }

    match cmd {
        "probe" => {
            let signer = Signer::new(cfg)?;
            let checks = self_check(&signer);
            let all_ok = checks
                .as_object()
                .map(|o| o.values().all(|v| v.get("ok") == Some(&json!(true))))
                .unwrap_or(false);
            println!(
                "{}",
                serde_json::to_string_pretty(&json!({
                    "ok": all_ok,
                    "url": signer.current_url(),
                    "checks": checks,
                }))?
            );
            if !all_ok {
                std::process::exit(2);
            }
        }
        "eval" => {
            let expr = args.get(1).cloned().unwrap_or_else(|| "1+1".into());
            let signer = Signer::new(cfg)?;
            println!("{}", serde_json::to_string_pretty(&signer.eval_json(&expr)?)?);
        }
        "has" => {
            let name = args.get(1).cloned().unwrap_or_else(|| "window".into());
            let signer = Signer::new(cfg)?;
            println!(
                "{}",
                serde_json::to_string_pretty(&json!({
                    "name": name,
                    "present": signer.has_global(&name)?,
                    "url": signer.current_url(),
                }))?
            );
        }
        "sign" => {
            let preset = args.get(1).cloned().unwrap_or_else(|| "douyin-a-bogus".into());
            let arg = args.get(2).cloned().unwrap_or_default();
            if preset != "douyin-a-bogus" {
                anyhow::bail!("未知签名器：{preset}（现有：douyin-a-bogus）");
            }
            // 签名器自带它要的页面，不用每次手写 --url
            if cfg.base_url.is_none() {
                cfg.base_url = Some("https://www.douyin.com/".into());
            }
            let signer = Signer::new(cfg)?;
            println!(
                "{}",
                serde_json::to_string_pretty(&json!({
                    "url": signer.current_url(),
                    "result": signer.eval_json(&douyin_a_bogus_js(&arg))?,
                }))?
            );
        }
        "cookies" => {
            if cfg.base_url.is_none() {
                cfg.base_url = Some("https://www.douyin.com/".into());
            }
            let signer = Signer::new(cfg)?;
            let all = signer.cookies()?;
            let names: Vec<&str> = all.iter().map(|(k, _)| k.as_str()).collect();
            println!(
                "{}",
                serde_json::to_string_pretty(&json!({
                    "url": signer.current_url(),
                    "count": all.len(),
                    "names": names,
                    "header": signer.cookie_header()?,
                }))?
            );
        }
        "serve" => {
            let port = flag(&args, "--port")
                .and_then(|p| p.parse().ok())
                .unwrap_or(7790);
            serve(cfg, port)?;
        }
        other => anyhow::bail!("不认识的子命令：{other}"),
    }
    Ok(())
}

/// 自检项就是"签名 JS 依赖的运行环境"，缺一样签名都算不出来。
fn self_check(signer: &Signer) -> Value {
    let mut out = serde_json::Map::new();
    let mut check = |name: &str, expr: &str, want: Value| {
        let got = signer.eval_json(expr).unwrap_or(Value::Null);
        let ok = got == want;
        out.insert(name.to_string(), json!({ "ok": ok, "got": got }));
    };

    check("js_engine", "1+1", json!(2));
    check("dom", "typeof document", json!("object"));
    check("navigator_ua", "navigator.userAgent.length > 20", json!(true));
    check(
        "canvas_2d",
        "document.createElement('canvas').getContext('2d') !== null",
        json!(true),
    );
    check(
        "canvas_fingerprint",
        "document.createElement('canvas').getContext('2d').getImageData(0,0,1,1).data.length",
        json!(4),
    );
    check("not_automated", "navigator.webdriver", json!(false));
    check("json_bridge", "JSON.stringify({a:[1,2]})", json!("{\"a\":[1,2]}"));
    Value::Object(out)
}
