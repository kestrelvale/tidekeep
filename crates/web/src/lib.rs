//! 本地 Web GUI。一个进程同时是 HTTP 服务、哨兵和录制管理器。
//!
//! 不用 Tauri/Electron：那些要 node + 前端构建链，而这里界面只有一页，
//! 一个内嵌 HTML + 一个 HTTP 服务就够，产物是单个可执行文件。

use anyhow::{anyhow, Result};
use std::io::Read;
use std::sync::Arc;
use std::thread;
use std::time::Duration;
use studio_host::{load_modules, Host};
use tiny_http::{Header, Method, Response, Server};

const INDEX_HTML: &str = include_str!("index.html");

pub fn serve(host: Arc<Host>, port: u16, tick_secs: u64) -> Result<()> {
    let server = Server::http(("127.0.0.1", port)).map_err(|e| anyhow!("端口 {port} 起不来: {e}"))?;

    // 哨兵线程：只做探测和录制起停，不碰 HTTP
    {
        let host = Arc::clone(&host);
        thread::spawn(move || loop {
            host.tick();
            thread::sleep(Duration::from_secs(tick_secs));
        });
    }

    println!("GUI → http://127.0.0.1:{port}");
    println!("产物目录 → {}", host.root().display());

    let modules_dir = std::env::var("STUDIO_MODULES")
        .map(std::path::PathBuf::from)
        .unwrap_or_else(|_| std::path::PathBuf::from("modules"));

    for mut req in server.incoming_requests() {
        let path = req.url().split('?').next().unwrap_or("/").to_string();
        let method = req.method().clone();

        let result = match (&method, path.as_str()) {
            (Method::Get, "/") => req.respond(html(INDEX_HTML)),
            (Method::Get, "/api/state") => {
                let body = serde_json::json!({
                    "root": host.root().display().to_string(),
                    "rooms": host.snapshot(),
                    "sessions": host.sessions(),
                    "modules": load_modules(&modules_dir),
                });
                req.respond(json(&body))
            }
            (Method::Post, "/api/rooms/add") => {
                let body = read_body(&mut req);
                let url = body["url"].as_str().unwrap_or("").to_string();
                match host.add(&url) {
                    Ok(()) => {
                        thread::spawn({
                            let host = Arc::clone(&host);
                            move || host.tick()
                        });
                        req.respond(json(&serde_json::json!({"ok": true})))
                    }
                    Err(e) => req.respond(json(&serde_json::json!({"ok": false, "error": e.to_string()}))),
                }
            }
            (Method::Post, "/api/rooms/remove") => {
                let body = read_body(&mut req);
                let url = body["url"].as_str().unwrap_or("");
                match host.remove(url) {
                    Ok(()) => req.respond(json(&serde_json::json!({"ok": true}))),
                    Err(e) => req.respond(json(&serde_json::json!({"ok": false, "error": e.to_string()}))),
                }
            }
            (Method::Post, "/api/rooms/auto") => {
                let body = read_body(&mut req);
                let url = body["url"].as_str().unwrap_or("");
                let on = body["on"].as_bool().unwrap_or(false);
                match host.set_auto_record(url, on) {
                    Ok(()) => req.respond(json(&serde_json::json!({"ok": true}))),
                    Err(e) => req.respond(json(&serde_json::json!({"ok": false, "error": e.to_string()}))),
                }
            }
            _ => req.respond(Response::from_string("not found").with_status_code(404)),
        };

        if let Err(e) = result {
            eprintln!("响应失败: {e}");
        }
    }
    Ok(())
}

fn read_body(req: &mut tiny_http::Request) -> serde_json::Value {
    let mut s = String::new();
    let _ = req.as_reader().take(1 << 20).read_to_string(&mut s);
    serde_json::from_str(&s).unwrap_or(serde_json::Value::Null)
}

fn json(v: &serde_json::Value) -> Response<std::io::Cursor<Vec<u8>>> {
    Response::from_string(v.to_string()).with_header(ct("application/json; charset=utf-8"))
}

fn html(s: &str) -> Response<std::io::Cursor<Vec<u8>>> {
    Response::from_string(s).with_header(ct("text/html; charset=utf-8"))
}

fn ct(v: &str) -> Header {
    Header::from_bytes(&b"Content-Type"[..], v.as_bytes()).expect("header")
}
