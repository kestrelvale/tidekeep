//! 签名宿主：把平台的 JS 跑在真的 WebKit 里，用它自己的代码算出请求签名。
//!
//! 抖音的 `a_bogus`、`X-Bogus`、`msToken` 这类参数不是标准算法，是平台页面里那段混淆 JS
//! 现场算出来的，且依赖 `navigator` / `canvas` / `window` 这些只有真浏览器才有的东西。
//! 纯 JS 解释器（Jint / QuickJS / boa）在第一步 `document` 就挂了，所以宿主必须是 WebKit。
//!
//! 这里不反混淆、不翻译、不脱壳：加载真实页面，然后调用页面**自己**暴露的签名函数。
//! 平台换算法我们不用改代码——跟着页面走就行。
//!
//! 线程模型：WKWebView 只能在主线程用，所以本模块的 `Signer` 必须在主线程构造和使用。
//! 对外服务时，HTTP 线程把请求塞进队列，主线程泵 run loop 时执行，结果走 channel 回去。

use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{channel, Sender};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use anyhow::{anyhow, bail, Result};
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone)]
pub struct Config {
    /// 要加载的站点；`None` 用内置空白页（离线自检用）。
    pub base_url: Option<String>,
    pub width: f64,
    pub height: f64,
    /// 单次 JS 调用超时。
    pub timeout: Duration,
    /// 页面 readyState=complete 之后再等多久，让站点自己的脚本初始化完。
    pub settle: Duration,
    /// 自定义 UA。某些站点会给 WebKit 默认 UA 返回阉割版页面。
    pub user_agent: Option<String>,
    /// 站点就绪条件（JS 表达式，真值为真算就绪）。
    /// SPA 的 `readyState=complete` 早于业务脚本注入，光等 DOM 会拿到半个页面。
    pub wait_for: Option<String>,
    /// 额外在 document-start 注入的 JS（可选）。网络旁听钩子总是会装。
    pub inject: Option<String>,
}

impl Default for Config {
    fn default() -> Self {
        Self {
            base_url: None,
            width: 1280.0,
            height: 900.0,
            timeout: Duration::from_secs(30),
            settle: Duration::from_millis(800),
            user_agent: None,
            wait_for: None,
            inject: None,
        }
    }
}

/// 网络旁听钩子：document-start 注入，旁听页面**自己**发的请求。
///
/// 为什么不自己构造请求：抖音的 a_bogus 由页内 webmssdk 现算，参数集还带
/// webid / uifid / verifyFp / msToken，自己拼十次九次 "Sign Invalid"。
/// 让页面自己发、我们只旁听响应，签名与参数就永远是对的。
pub const NET_TAP_JS: &str = r#"
(function(){
  if (window.__studio_net) return;
  var arr = []; window.__studio_net = arr;
  var MAX = 40, MAXBODY = 524288;
  function push(url, status, body){
    try {
      if (typeof body !== "string") return;
      if (body.length > MAXBODY) body = body.slice(0, MAXBODY) + "...[truncated]";
      arr.push({ url: String(url), status: status, body: body, t: Date.now() });
      if (arr.length > MAX) arr.shift();
    } catch (e) {}
  }
  var of = window.fetch;
  if (of) {
    window.fetch = function(input, init){
      var url = (typeof input === "string") ? input : ((input && input.url) || "");
      var p = of.apply(this, arguments);
      try {
        p.then(function(r){
          try {
            var ct = (r.headers && r.headers.get && r.headers.get("content-type")) || "";
            if (ct.indexOf("json") >= 0 || ct.indexOf("text") >= 0) {
              r.clone().text().then(function(t){ push(url, r.status, t); }).catch(function(){});
            }
          } catch (e) {}
          return r;
        }).catch(function(){});
      } catch (e) {}
      return p;
    };
  }
  var xo = XMLHttpRequest.prototype.open, xs = XMLHttpRequest.prototype.send;
  XMLHttpRequest.prototype.open = function(m, u){ try { this.__su = u; } catch (e) {} return xo.apply(this, arguments); };
  XMLHttpRequest.prototype.send = function(){
    var x = this;
    try {
      x.addEventListener("loadend", function(){ try { push(x.__su, x.status, x.responseText); } catch (e) {} });
    } catch (e) {}
    return xs.apply(this, arguments);
  };
})();
"#;

const BLANK_PAGE: &str = r#"<!doctype html><html><head><meta charset="utf-8"><title>studio signer</title></head>
<body><div id="app"></div><script>window.__studio_signer = { ready: true };</script></body></html>"#;

#[cfg(target_os = "macos")]
mod imp {
    use super::*;

    use objc2::rc::Retained;
    use objc2::runtime::AnyObject;
    use objc2::MainThreadMarker;
    use objc2_foundation::{
        NSArray, NSDate, NSDictionary, NSHTTPCookie, NSError, NSRunLoop, NSString, NSURL,
        NSURLRequest,
    };
    use objc2_web_kit::{
        WKUserScript, WKUserScriptInjectionTime, WKWebView, WKWebViewConfiguration,
        WKWebsiteDataStore,
    };
    use std::ptr::NonNull;

    /// 主线程独占的 WebKit 页面。`!Send`，不要跨线程移动。
    pub struct Signer {
        view: Retained<WKWebView>,
        cfg: Config,
    }

    impl Signer {
        /// 必须在主线程调用。
        pub fn new(cfg: Config) -> Result<Self> {
            let mtm = MainThreadMarker::new()
                .ok_or_else(|| anyhow!("WKWebView 只能在主线程构造（当前不是主线程）"))?;
            let _app = objc2_app_kit::NSApplication::sharedApplication(mtm);

            let conf = unsafe { WKWebViewConfiguration::new(mtm) };
            // 内存态数据存储：签名只需要一个干净的浏览器环境，不该在 ~/Library 里落盘
            // （本机沙箱也不允许写那儿）。要持久登录态时再换成带 dataDirectory 的 store。
            unsafe {
                let store = WKWebsiteDataStore::nonPersistentDataStore(mtm);
                conf.setWebsiteDataStore(&store);
            }
            // 网络旁听必须在页面自己的脚本之前挂上，否则 SPA 首次请求就漏了
            unsafe {
                let ucc = conf.userContentController();
                for src in [NET_TAP_JS.to_string(), cfg.inject.clone().unwrap_or_default()] {
                    if src.is_empty() {
                        continue;
                    }
                    let code = NSString::from_str(&src);
                    let script = WKUserScript::initWithSource_injectionTime_forMainFrameOnly(
                        mtm.alloc(),
                        &code,
                        WKUserScriptInjectionTime(0), // AtDocumentStart
                        true,
                    );
                    ucc.addUserScript(&script);
                }
            }
            let frame = objc2_core_foundation::CGRect::new(
                objc2_core_foundation::CGPoint::new(0.0, 0.0),
                objc2_core_foundation::CGSize::new(cfg.width, cfg.height),
            );
            let view = unsafe { WKWebView::initWithFrame_configuration(mtm.alloc(), frame, &conf) };
            if let Some(ua) = &cfg.user_agent {
                let s = NSString::from_str(ua);
                unsafe { view.setCustomUserAgent(Some(&s)) };
            }

            let mut cfg = cfg;
            if cfg.wait_for.is_none() {
                // 抖音的签名库是后注入的，页面显示"加载中"时它还没到
                if cfg.base_url.as_deref().map(|u| u.contains("douyin.com")) == Some(true) {
                    cfg.wait_for = Some(
                        "typeof (window.byted_acrawler && \
                          (window.byted_acrawler.sign || window.byted_acrawler.frontierSign)) === 'function'"
                            .into(),
                    );
                }
            }
            let me = Self { view, cfg };
            me.load()?;
            Ok(me)
        }

        fn load(&self) -> Result<()> {
            match &self.cfg.base_url {
                None => {
                    let html = NSString::from_str(BLANK_PAGE);
                    unsafe { self.view.loadHTMLString_baseURL(&html, None) };
                    self.wait_ready(None)?;
                }
                Some(url) => {
                    let ns = NSURL::URLWithString(&NSString::from_str(url))
                        .ok_or_else(|| anyhow!("URL 解析失败：{url}"))?;
                    let req = NSURLRequest::requestWithURL(&ns);
                    unsafe { self.view.loadRequest(&req) };
                    self.wait_ready(ns.host().map(|h| h.to_string()))?;
                }
            }
            std::thread::sleep(self.cfg.settle);
            Ok(())
        }

        pub fn navigate(&self, url: &str) -> Result<()> {
            let ns = NSURL::URLWithString(&NSString::from_str(url))
                .ok_or_else(|| anyhow!("URL 解析失败：{url}"))?;
            let req = NSURLRequest::requestWithURL(&ns);
            unsafe { self.view.loadRequest(&req) };
            self.wait_ready(ns.host().map(|h| h.to_string()))?;
            std::thread::sleep(self.cfg.settle);
            self.wait_site()?;
            Ok(())
        }

        pub fn current_url(&self) -> String {
            unsafe { self.view.URL() }
                .and_then(|u| u.absoluteString())
                .map(|s| s.to_string())
                .unwrap_or_default()
        }

        /// 等到**目标站点**的文档就绪。`host` 为 `None` 时（空白页）只要求 DOM 存在。
        ///
        /// 只查 readyState 会被初始的 about:blank 骗过去——它天生就是 complete，
        /// 于是导航还没提交我们就开始跑 JS，结果全落在空白页上。
        /// 等站点自己的就绪条件。`wait_for` 为空时直接跳过。
        pub fn wait_site(&self) -> Result<()> {
            let Some(expr) = self.cfg.wait_for.clone() else {
                return Ok(());
            };
            let deadline = Instant::now() + self.cfg.timeout;
            // 探测用短超时：页面加载中 evaluateJavaScript 不回调，
            // 用长超时会让一次探测就吃掉整个等待预算。
            let probe_timeout = Duration::from_millis(1500);
            loop {
                match self.eval_json_t(&expr, probe_timeout) {
                    Ok(v) if v.as_bool() == Some(true) => return Ok(()),
                    Ok(_) => {}
                    Err(_) => {}
                }
                if Instant::now() > deadline {
                    bail!("站点就绪条件没等到：{expr}（{}s）", self.cfg.timeout.as_secs());
                }
                self.pump(Duration::from_millis(100));
            }
        }

        fn wait_ready(&self, host: Option<String>) -> Result<()> {
            let deadline = Instant::now() + self.cfg.timeout;
            let mut last: String;
            loop {
                let probe = "(function(){return {url:location.href,host:location.host,                             ready:document.readyState,body:!!document.body};})()";
                match self.eval_json_t(probe, Duration::from_millis(1500)) {
                    Ok(v) => {
                        let got_host = v.get("host").and_then(|h| h.as_str()).unwrap_or("");
                        let ready = v.get("ready").and_then(|r| r.as_str()) == Some("complete");
                        let body = v.get("body").and_then(|b| b.as_bool()) == Some(true);
                        let host_ok = match &host {
                            None => true,
                            Some(want) => got_host == want,
                        };
                        if ready && body && host_ok {
                            return Ok(());
                        }
                        last = format!(
                            "host={got_host} ready={} body={body}（期待 {host:?}）",
                            v.get("ready").and_then(|r| r.as_str()).unwrap_or("?")
                        );
                    }
                    Err(e) => last = format!("{e:#}"),
                }
                if Instant::now() > deadline {
                    bail!("页面加载超时 url={} 最后一次={last}", self.current_url());
                }
                self.pump(Duration::from_millis(50));
            }
        }

        /// 泵一会儿 run loop，让 WebKit 有机会回调。
        pub fn pump(&self, d: Duration) {
            NSRunLoop::currentRunLoop()
                .runUntilDate(&NSDate::dateWithTimeIntervalSinceNow(d.as_secs_f64()));
        }

        /// 把页面当前持有的 cookie 全取出来（名字, 值）。
        /// 平台的风控不只看签名，还要身份 cookie（抖音要 ttwid/uifid）——
        /// 所以签名和身份必须在同一个浏览器环境里取，不能一个走 WebKit 一个走裸 HTTP。
        pub fn cookies(&self) -> Result<Vec<(String, String)>> {
            let store = unsafe { self.view.configuration().websiteDataStore() };
            let jar = unsafe { store.httpCookieStore() };

            let slot: Arc<Mutex<Option<Vec<(String, String)>>>> = Arc::new(Mutex::new(None));
            let slot2 = slot.clone();
            let handler = block2::RcBlock::new(move |cookies: NonNull<NSArray<NSHTTPCookie>>| {
                let arr = unsafe { cookies.as_ref() };
                let out: Vec<(String, String)> = arr
                    .iter()
                    .map(|c| (c.name().to_string(), c.value().to_string()))
                    .collect();
                *slot2.lock().unwrap() = Some(out);
            });
            unsafe { jar.getAllCookies(&handler) };

            let deadline = Instant::now() + Duration::from_secs(5);
            while Instant::now() < deadline {
                if let Some(v) = slot.lock().unwrap().clone() {
                    return Ok(v);
                }
                self.pump(Duration::from_millis(20));
            }
            bail!("读取 cookie 超时")
        }

        /// 把账号里的 cookie 灌进这个浏览器环境。
        ///
        /// 抖音的风控认的是「浏览器身份整体」，登录态 cookie 光存文件没用——
        /// 不灌进来，页面里就是一个空白身份，签名、ttwid、登录态全对不上。
        pub fn set_cookies(&self, header: &str, domain: &str) -> Result<usize> {
            let store = unsafe { self.view.configuration().websiteDataStore() };
            let jar = unsafe { store.httpCookieStore() };
            let origin = format!("https://{}", domain.trim_start_matches('.'));
            let url = NSURL::URLWithString(&NSString::from_str(&origin))
                .ok_or_else(|| anyhow!("坏域名: {domain}"))?;

            let key = NSString::from_str("Set-Cookie");
            let mut baked: Vec<Retained<NSHTTPCookie>> = Vec::new();
            for part in header.split(';') {
                let Some((name, value)) = part.trim().split_once('=') else {
                    continue;
                };
                let (name, value) = (name.trim(), value.trim());
                if name.is_empty() {
                    continue;
                }
                // 一个 Set-Cookie 头只能装一条 cookie，所以一条一条造。
                let field =
                    NSString::from_str(&format!("{name}={value}; Domain={domain}; Path=/; Secure"));
                let dict = NSDictionary::from_slices(&[&*key], &[&*field]);
                let arr = NSHTTPCookie::cookiesWithResponseHeaderFields_forURL(&dict, &url);
                for c in arr.iter() {
                    baked.push(c.clone());
                }
            }
            if baked.is_empty() {
                bail!("没解析出任何 cookie");
            }
            let all = NSArray::from_retained_slice(&baked);
            // 完成回调必须是真 block：传 nil 会让 WebKit 调一个空指针，直接段错误。
            let done = Arc::new(AtomicBool::new(false));
            let d2 = done.clone();
            let block = block2::RcBlock::new(move || d2.store(true, Ordering::SeqCst));
            unsafe { jar.setCookies_completionHandler(&all, Some(&block)) };

            let deadline = Instant::now() + Duration::from_secs(3);
            while Instant::now() < deadline && !done.load(Ordering::SeqCst) {
                self.pump(Duration::from_millis(20));
            }
            if !done.load(Ordering::SeqCst) {
                bail!("写入 cookie 超时（{n} 条）", n = baked.len());
            }
            Ok(baked.len())
        }

        /// 在页面里发请求并拿回响应体。
        pub fn page_fetch(
            &self,
            url: &str,
            method: &str,
            headers: &[(String, String)],
            body: Option<&str>,
        ) -> Result<serde_json::Value> {
            let raw = self.eval_raw(&page_fetch_js(url, method, headers, body))?;
            let v: serde_json::Value = serde_json::from_str(&raw)
                .map_err(|e| anyhow!("页面返回的不是 JSON（{e}）：{raw}"))?;
            if let Some(e) = v.get("error").and_then(|x| x.as_str()) {
                bail!("页面内请求失败：{e}");
            }
            Ok(v)
        }

        /// 拼成可以直接塞进 Cookie 请求头的字符串。
        pub fn cookie_header(&self) -> Result<String> {
            let all = self.cookies()?;
            Ok(all
                .iter()
                .map(|(k, v)| format!("{k}={v}"))
                .collect::<Vec<_>>()
                .join("; "))
        }

        /// 跑一段 JS，原样返回结果字符串（字符串值不剥引号）。
        pub fn eval_raw(&self, js: &str) -> Result<String> {
            self.eval_raw_t(js, self.cfg.timeout)
        }

        /// 带自定义超时：页面正在加载时 evaluateJavaScript 不会回调，
        /// 探测必须用短超时，否则每次探测都白等满 cfg.timeout。
        pub fn eval_raw_t(&self, js: &str, t: Duration) -> Result<String> {
            let done = Arc::new(AtomicBool::new(false));
            let slot: Arc<Mutex<Option<Result<String, String>>>> = Arc::new(Mutex::new(None));
            let (done2, slot2) = (done.clone(), slot.clone());

            let block = block2::RcBlock::new(move |obj: *mut AnyObject, err: *mut NSError| {
                let out = if !err.is_null() {
                    Err(unsafe { (*err).localizedDescription() }.to_string())
                } else if obj.is_null() {
                    Ok("undefined".to_string())
                } else {
                    let s: &NSString = unsafe { &*(obj.cast::<NSString>()) };
                    Ok(s.to_string())
                };
                if let Ok(mut g) = slot2.lock() {
                    *g = Some(out);
                }
                done2.store(true, Ordering::SeqCst);
            });

            let code = NSString::from_str(js);
            unsafe {
                self.view
                    .evaluateJavaScript_completionHandler(&code, Some(&block))
            };

            let deadline = Instant::now() + t;
            while !done.load(Ordering::SeqCst) {
                if Instant::now() > deadline {
                    bail!("JS 执行超时（{}ms）", t.as_millis());
                }
                self.pump(Duration::from_millis(10));
            }
            let out = slot.lock().ok().and_then(|mut g| g.take());
            match out {
                Some(Ok(s)) => Ok(s),
                Some(Err(e)) => Err(anyhow!("JS 报错：{e}")),
                None => bail!("JS 没有回调"),
            }
        }

        /// 跑一段 JS 表达式，把结果当 JSON 拿回来（对象/数组/数字都行）。
        pub fn eval_json(&self, expr: &str) -> Result<serde_json::Value> {
            self.eval_json_t(expr, self.cfg.timeout)
        }

        pub fn eval_json_t(&self, expr: &str, t: Duration) -> Result<serde_json::Value> {
            let wrapped = format!(
                "(function(){{try{{return JSON.stringify(({expr}));}}catch(e){{return JSON.stringify({{__error:String((e&&e.message)||e)}});}}}})()"
            );
            let raw = self.eval_raw_t(&wrapped, t)?;
            // wrapped 已经 JSON.stringify 过，raw 本身就是 JSON 文本，直接解析
            let v: serde_json::Value = serde_json::from_str(&raw)
                .unwrap_or(serde_json::Value::String(raw.clone()));
            if let Some(err) = v.get("__error").and_then(|e| e.as_str()) {
                bail!("JS 报错：{err}");
            }
            Ok(v)
        }

        /// 页面里有没有某个全局对象——判断站点签名入口在不在。
        pub fn has_global(&self, name: &str) -> Result<bool> {
            let v = self.eval_json(&format!("typeof window[{name:?}]"))?;
            Ok(v.as_str().map(|s| s != "undefined").unwrap_or(false))
        }

        /// 旁听到的页面请求（document-start 钩子收集的），最新的在后。
        pub fn net_entries(&self) -> Result<serde_json::Value> {
            let raw = self.eval_raw("JSON.stringify(window.__studio_net || [])")?;
            Ok(serde_json::from_str(&raw).unwrap_or(serde_json::Value::Array(vec![])))
        }

        /// 清空旁听缓存，用于「等这条请求」的轮询起手。
        pub fn net_clear(&self) -> Result<()> {
            self.eval_raw("window.__studio_net = window.__studio_net ? (window.__studio_net.length = 0, \"ok\") : \"no-tap\"")?;
            Ok(())
        }
    }
}

#[cfg(not(target_os = "macos"))]
mod imp {
    use super::*;
    pub struct Signer;
    impl Signer {
        pub fn new(_cfg: Config) -> Result<Self> {
            bail!("签名宿主目前只有 macOS 版（WKWebView）；其他平台等 Windows 版 WebView2")
        }
        pub fn navigate(&self, _url: &str) -> Result<()> {
            bail!("不支持的平台")
        }
        pub fn current_url(&self) -> String {
            String::new()
        }
        pub fn pump(&self, _d: Duration) {}
        pub fn eval_raw(&self, _js: &str) -> Result<String> {
            bail!("不支持的平台")
        }
        pub fn eval_json(&self, _expr: &str) -> Result<serde_json::Value> {
            bail!("不支持的平台")
        }
        pub fn has_global(&self, _name: &str) -> Result<bool> {
            bail!("不支持的平台")
        }
        pub fn cookies(&self) -> Result<Vec<(String, String)>> {
            bail!("不支持的平台")
        }
        pub fn net_entries(&self) -> Result<serde_json::Value> {
            bail!("不支持的平台")
        }
        pub fn net_clear(&self) -> Result<()> {
            bail!("不支持的平台")
        }
        pub fn cookie_header(&self) -> Result<String> {
            bail!("不支持的平台")
        }
        pub fn page_fetch(
            &self,
            _url: &str,
            _method: &str,
            _headers: &[(String, String)],
            _body: Option<&str>,
        ) -> Result<serde_json::Value> {
            bail!("不支持的平台")
        }
    }
}

/// 在目标站点的页面里发一次 fetch。
/// 这是抓平台数据的正确姿势：出了这个页面，cookie、指纹、页面自己挂的
/// fetch/XHR 钩子（webmssdk 那一层会顺手补签名）全都没有了，
/// 外面拿签名拼请求总要差一口气。
///
/// WebKit 不接受 evaluateJavaScript 返回 Promise（会报 unsupported type），
/// 所以结果先落在 window.__studio_async 上，外面轮询取。
pub fn page_fetch_js(url: &str, method: &str, headers: &[(String, String)], body: Option<&str>) -> String {
    let url = serde_json::to_string(url).unwrap_or_else(|_| "\"\"".into());
    let method = serde_json::to_string(method).unwrap_or_else(|_| "\"GET\"".into());
    let hdr: serde_json::Map<String, serde_json::Value> = headers
        .iter()
        .map(|(k, v)| (k.clone(), serde_json::Value::String(v.clone())))
        .collect();
    let hdr = serde_json::to_string(&hdr).unwrap_or_else(|_| "{}".into());
    let body = match body {
        Some(b) => serde_json::to_string(b).unwrap_or_else(|_| "null".into()),
        None => "null".into(),
    };
    format!(
        "(function(){{\n\
           window.__studio_async = null;\n\
           (async function(){{\n\
             try {{\n\
               const r = await fetch({url}, {{method:{method}, headers:{hdr}, body:{body}, credentials:'include'}});\n\
               const t = await r.text();\n\
               window.__studio_async = JSON.stringify({{status:r.status, len:t.length, body:t}});\n\
             }} catch (e) {{ window.__studio_async = JSON.stringify({{error:String((e&&e.message)||e)}}); }}\n\
           }})();\n\
           return 'started';\n\
         }})()"
    )
}

/// 取回 `page_fetch_js` 暂存的结果；还没好就返回 None。
pub const TAKE_ASYNC_JS: &str = "(function(){var v=window.__studio_async;window.__studio_async=null;return v===null?'__pending__':v;})()";

pub use imp::Signer;

/// 一条请求：HTTP 线程塞进来，主线程执行。
enum Req {
    Eval {
        code: String,
        with_cookies: bool,
        skip_wait: bool,
        reply: Sender<Result<serde_json::Value>>,
    },
    Navigate { url: String, reply: Sender<Result<serde_json::Value>> },
    SetCookies {
        header: String,
        domain: String,
        reply: Sender<Result<serde_json::Value>>,
    },
    Raw { code: String, reply: Sender<Result<serde_json::Value>> },
    Net { clear: bool, reply: Sender<Result<serde_json::Value>> },
    Cookies { reply: Sender<Result<serde_json::Value>> },
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SignRequest {
    /// 要填进去的参数（比如被签名的 query string / url）
    #[serde(default)]
    pub arg: String,
    /// 直接给一段 JS 表达式，优先级高于 preset
    #[serde(default)]
    pub code: Option<String>,
    /// 现成签名器：目前有 `douyin-a-bogus`
    #[serde(default)]
    pub preset: Option<String>,
}

/// 抖音的签名入口。社区里 `a_bogus` 的算法抄来抄去，但页面自己一直在换；
/// 直接调页面自己的函数，换算法不用改我们。
pub fn douyin_a_bogus_js(arg: &str) -> String {
    let arg = serde_json::to_string(arg).unwrap_or_else(|_| "\"\"".into());
    format!(
        r#"(function(){{
  var a = {arg};
  var c = window.byted_acrawler;
  if (!c) return {{ ok: false, reason: "页面没有 byted_acrawler（被风控挡了，或页面还没跑起来）" }};
  // 抖音有多套签名入口，落在不同页面就挂不同的函数：
  // 首页信息流给 sign(arg) -> a_bogus；精选版给 frontierSign(str) -> X-Bogus。
  if (typeof c.sign === "function") {{
    try {{
      var r = c.sign({{ url: a }});
      if (typeof r === "string" && r) return {{ ok: true, value: r, name: "a_bogus", via: "byted_acrawler.sign" }};
      if (r && typeof r === "object") {{
        var v = r.a_bogus || r["X-Bogus"] || r["x-bogus"] || null;
        if (v) return {{ ok: true, value: v, name: "a_bogus", via: "byted_acrawler.sign(object)" }};
      }}
    }} catch (e) {{ /* 换下一个入口 */ }}
  }}
  if (typeof c.frontierSign === "function") {{
    try {{
      var r2 = c.frontierSign(a);
      if (typeof r2 === "string" && r2) return {{ ok: true, value: r2, name: "X-Bogus", via: "byted_acrawler.frontierSign" }};
      if (r2 && typeof r2 === "object") {{
        var v2 = r2["X-Bogus"] || r2["x-bogus"] || r2.a_bogus || null;
        if (v2) return {{ ok: true, value: v2, name: "X-Bogus", via: "byted_acrawler.frontierSign(object)" }};
      }}
    }} catch (e2) {{ return {{ ok: false, reason: String((e2 && e2.message) || e2) }}; }}
  }}
  return {{ ok: false, reason: "页面上没有可用的签名入口（sign / frontierSign）" }};
}})()"#
    )
}

fn preset_js(req: &SignRequest) -> Result<String> {
    if let Some(code) = &req.code {
        return Ok(code.clone());
    }
    match req.preset.as_deref() {
        Some("douyin-a-bogus") => Ok(douyin_a_bogus_js(&req.arg)),
        Some(other) => bail!("未知的签名器：{other}（现有：douyin-a-bogus）"),
        None => bail!("要么给 code，要么给 preset"),
    }
}

/// 起一个本地签名服务。**必须在主线程调用**，本函数自己泵 run loop，不返回。
pub fn serve(cfg: Config, port: u16) -> Result<()> {
    let signer = Signer::new(cfg)?;
    let (tx, rx) = channel::<Req>();
    let base = signer.current_url();

    let api = Api { tx, base: base.clone() };
    std::thread::spawn(move || {
        if let Err(e) = api.run(port) {
            eprintln!("签名服务退出：{e:#}");
            std::process::exit(1);
        }
    });

    println!("签名宿主已就绪：http://127.0.0.1:{port}  页面={base}");

    loop {
        while let Ok(req) = rx.try_recv() {
            match req {
                Req::Eval { code, with_cookies, skip_wait, reply } => {
                    // 页面可能在中途整页重载（风控脚本刷一次），签名库会短暂消失，
                    // 所以每次执行前都重新确认站点就绪，不要只在启动时查一次。
                    let ready = if skip_wait { Ok(()) } else { signer.wait_site() };
                    let out = match ready {
                        Ok(()) => signer.eval_json(&code),
                        Err(e) => Err(e),
                    };
                    // 签名和身份 cookie 必须出自同一份页面状态：
                    // 分开取就成了"用 A 会话的签名配 B 会话的 cookie"，平台一眼看穿。
                    let out = match (out, with_cookies) {
                        (Ok(mut v), true) => {
                            if let Ok(c) = signer.cookie_header() {
                                v = serde_json::json!({ "result": v, "cookies": c });
                            }
                            Ok(v)
                        }
                        (o, _) => o,
                    };
                    let _ = reply.send(out);
                }
                Req::Raw { code, reply } => {
                    let ready = signer.wait_site();
                    let out = match ready {
                        Ok(()) => signer.eval_raw(&code).map(serde_json::Value::String),
                        Err(e) => Err(e),
                    };
                    let _ = reply.send(out);
                }
                Req::Net { clear, reply } => {
                    if clear {
                        let _ = signer.net_clear();
                    }
                    let _ = reply.send(signer.net_entries());
                }
                Req::Cookies { reply } => {
                    let out = signer.cookie_header().map(|h| {
                        serde_json::json!({ "header": h, "header_len": h.len() })
                    });
                    let _ = reply.send(out);
                }
                Req::SetCookies { header, domain, reply } => {
                    let out = signer
                        .set_cookies(&header, &domain)
                        .map(|n| serde_json::json!({ "set": n }));
                    let _ = reply.send(out);
                }
                Req::Navigate { url, reply } => {
                    let r = signer
                        .navigate(&url)
                        .map(|_| serde_json::json!({ "url": signer.current_url() }));
                    let _ = reply.send(r);
                }
            }
        }
        signer.pump(Duration::from_millis(20));
    }
}

/// 一次性的：加载页面、跑一段 JS、返回结果。
pub fn eval_once(cfg: Config, expr: &str) -> Result<serde_json::Value> {
    let signer = Signer::new(cfg)?;
    signer.eval_json(expr)
}

struct Api {
    tx: Sender<Req>,
    base: String,
}

/** 不带就绪检查的默认探针：看看页面到底停在哪。 */
const DEFAULT_PROBE: &str = "({href:location.href,ready:document.readyState,title:document.title,len:document.body?document.body.innerHTML.length:0,ac:typeof window.byted_acrawler,sign:typeof (window.byted_acrawler||{}).sign})";

impl Api {
    fn run(&self, port: u16) -> Result<()> {
        let server = tiny_http::Server::http(("127.0.0.1", port))
            .map_err(|e| anyhow!("端口 {port} 起不来：{e}"))?;
        for mut req in server.incoming_requests() {
            let method = req.method().as_str().to_string();
            let path = req.url().split('?').next().unwrap_or("/").to_string();

            let mut body = String::new();
            if method == "POST" {
                let _ = req.as_reader().read_to_string(&mut body);
            }

            let out = match path.as_str() {
                "/health" => serde_json::json!({
                    "ok": true, "host": "webkit", "base": self.base
                }),
                "/cookies" if !body.trim().is_empty() => self.set_cookies(&body),
                "/cookies" => self.cookies(),
                "/net" => {
                    let clear = body.contains("clear");
                    self.net(clear)
                }
                "/probe" => self.probe_raw(if body.is_empty() { DEFAULT_PROBE } else { &body }),
                "/fetch" => self.page_fetch(&body),
                "/eval" | "/sign" => match self.sign_request(&body) {
                    Ok(code) => self.eval_with(&code, path == "/sign"),
                    Err(e) => err_json(e),
                },
                "/navigate" => {
                    let v: serde_json::Value =
                        serde_json::from_str(&body).unwrap_or(serde_json::Value::Null);
                    let url = v.get("url").and_then(|u| u.as_str()).unwrap_or("").to_string();
                    self.navigate(&url)
                }
                _ => serde_json::json!({ "ok": false, "error":
                    "路由：GET /health  POST /eval {code|preset,arg}  POST /sign  POST /navigate {url}" }),
            };

            let text = serde_json::to_string(&out).unwrap_or_else(|_| "{}".into());
            let resp = tiny_http::Response::from_string(text).with_header(
                tiny_http::Header::from_bytes("Content-Type", "application/json; charset=utf-8")
                    .expect("静态头"),
            );
            let _ = req.respond(resp);
        }
        Ok(())
    }

    /// 请求体 → 要跑的 JS。裸 body 当 code 用，省得外面套 JSON。
    fn sign_request(&self, body: &str) -> Result<String> {
        match serde_json::from_str::<SignRequest>(body) {
            Ok(sr) if sr.code.is_some() || sr.preset.is_some() => preset_js(&sr),
            _ => Ok(body.to_string()),
        }
    }

    fn eval_with(&self, code: &str, with_cookies: bool) -> serde_json::Value {
        let (tx, rx) = channel();
        let req = Req::Eval { code: code.to_string(), with_cookies, skip_wait: false, reply: tx };
        if self.tx.send(req).is_err() {
            return err_json(anyhow!("主线程已退出"));
        }
        wait(rx)
    }

    fn navigate(&self, url: &str) -> serde_json::Value {
        let (tx, rx) = channel();
        if self.tx.send(Req::Navigate { url: url.to_string(), reply: tx }).is_err() {
            return err_json(anyhow!("主线程已退出"));
        }
        wait(rx)
    }

    fn page_fetch(&self, body: &str) -> serde_json::Value {
        #[derive(serde::Deserialize)]
        struct ReqFetch {
            #[serde(default)]
            url: String,
            #[serde(default = "default_method")]
            method: String,
            #[serde(default)]
            headers: std::collections::BTreeMap<String, String>,
            #[serde(default)]
            body: Option<String>,
        }
        fn default_method() -> String {
            "GET".into()
        }
        let Ok(f) = serde_json::from_str::<ReqFetch>(body) else {
            return err_json(anyhow!("/fetch 需要 JSON：{{\"url\":\"...\"}}"));
        };
        if f.url.is_empty() {
            return err_json(anyhow!("/fetch 缺 url"));
        }
        let headers: Vec<(String, String)> = f.headers.into_iter().collect();
        let js = page_fetch_js(&f.url, &f.method, &headers, f.body.as_deref());
        // eval_raw 回的是 {ok,value} 信封，这里按信封取
        let started = self.eval_raw(&js);
        match started.get("ok").and_then(|v| v.as_bool()) {
            Some(true) => {}
            _ => return started,
        }
        // 等服务端就绪那类慢请求，给足 60s
        let deadline = Instant::now() + Duration::from_secs(60);
        loop {
            if Instant::now() > deadline {
                return err_json(anyhow!("页面内请求超时"));
            }
            std::thread::sleep(Duration::from_millis(200));
            let got = self.eval_raw(TAKE_ASYNC_JS);
            let Some(raw) = got.get("value").and_then(|v| v.as_str()).map(str::to_string) else {
                continue;
            };
            if raw == "__pending__" || raw.is_empty() {
                continue;
            }
            return match serde_json::from_str::<serde_json::Value>(&raw) {
                Ok(v) => serde_json::json!({ "ok": true, "value": v }),
                Err(_) => serde_json::json!({ "ok": true, "value": raw }),
            };
        }
    }

    /// 原样执行（给异步 JS 用：它返回 Promise，WebKit 会等它 resolve）。
    fn eval_raw(&self, code: &str) -> serde_json::Value {
        let (tx, rx) = channel();
        if self.tx.send(Req::Raw { code: code.to_string(), reply: tx }).is_err() {
            return err_json(anyhow!("主线程已退出"));
        }
        wait(rx)
    }

    /// 诊断用：不等就绪，直接问页面现在什么样。
    fn probe_raw(&self, code: &str) -> serde_json::Value {
        let (tx, rx) = channel();
        let req = Req::Eval { code: code.to_string(), with_cookies: false, skip_wait: true, reply: tx };
        if self.tx.send(req).is_err() {
            return err_json(anyhow!("主线程已退出"));
        }
        wait(rx)
    }

    fn net(&self, clear: bool) -> serde_json::Value {
        let (tx, rx) = channel();
        if self.tx.send(Req::Net { clear, reply: tx }).is_err() {
            return err_json(anyhow!("主线程已退出"));
        }
        wait(rx)
    }

    fn cookies(&self) -> serde_json::Value {
        let (tx, rx) = channel();
        if self.tx.send(Req::Cookies { reply: tx }).is_err() {
            return err_json(anyhow!("主线程已退出"));
        }
        wait(rx)
    }

    fn set_cookies(&self, body: &str) -> serde_json::Value {
        let v: serde_json::Value = match serde_json::from_str(body) {
            Ok(v) => v,
            Err(e) => return err_json(anyhow!("body 不是 JSON: {e}")),
        };
        let header = v.get("header").and_then(|x| x.as_str()).unwrap_or("").to_string();
        let domain = v
            .get("domain")
            .and_then(|x| x.as_str())
            .unwrap_or(".douyin.com")
            .to_string();
        if header.is_empty() {
            return err_json(anyhow!("缺 header"));
        }
        let (tx, rx) = channel();
        if self.tx.send(Req::SetCookies { header, domain, reply: tx }).is_err() {
            return err_json(anyhow!("主线程已退出"));
        }
        wait(rx)
    }
}

fn wait(rx: std::sync::mpsc::Receiver<Result<serde_json::Value>>) -> serde_json::Value {
    match rx.recv_timeout(Duration::from_secs(180)) {
        Ok(Ok(v)) => serde_json::json!({ "ok": true, "value": v }),
        Ok(Err(e)) => err_json(e),
        Err(_) => err_json(anyhow!("等待主线程超时")),
    }
}

fn err_json(e: anyhow::Error) -> serde_json::Value {
    serde_json::json!({ "ok": false, "error": format!("{e:#}") })
}

#[cfg(test)]
mod js_tests {
    use super::*;

    #[test]
    fn page_fetch_js_shape() {
        let js = page_fetch_js("/a?b=1", "GET", &[("x".into(), "y".into())], None);
        // 花括号要成对，否则 evaluateJavaScript 只会回一句 "A JavaScript exception occurred"
        assert_eq!(js.matches('{').count(), js.matches('}').count(), "{js}");
        assert!(js.contains("credentials:'include'"), "{js}");
        assert!(js.contains(r#"headers:{"x":"y"}"#), "{js}");
        assert!(js.contains("window.__studio_async"), "{js}");
    }

    #[test]
    fn page_fetch_js_with_body() {
        let js = page_fetch_js("https://x/y", "POST", &[], Some(r#"{"k":1}"#));
        assert!(js.contains(r#"body:"{\"k\":1}""#), "{js}");
        assert_eq!(js.matches('{').count(), js.matches('}').count(), "{js}");
    }
}
