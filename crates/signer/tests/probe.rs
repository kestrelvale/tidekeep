//! 签名宿主的自检必须真的跑得起来：这 7 项正是纯 JS 解释器（Jint/QuickJS/boa）做不到的，
//! 也是当初选 WKWebView 的全部理由。任何一项挂了，抖音那条链就整体不成立。

use std::process::Command;

#[test]
fn probe_selfcheck_passes() {
    let bin = env!("CARGO_BIN_EXE_signer-probe");
    let out = Command::new(bin)
        .arg("probe")
        .output()
        .expect("跑不起 signer-probe probe");
    let stdout = String::from_utf8_lossy(&out.stdout);
    let stderr = String::from_utf8_lossy(&out.stderr);
    assert!(
        out.status.success(),
        "probe 退出码非 0\nstdout:\n{stdout}\nstderr:\n{stderr}"
    );
    for want in [
        "js_engine",
        "dom",
        "navigator_ua",
        "canvas_2d",
        "canvas_fingerprint",
        "not_automated",
        "json_bridge",
    ] {
        assert!(stdout.contains(want), "自检缺少 {want}\n{stdout}");
    }
    assert!(
        !stdout.contains("✗") && !stdout.contains("失败"),
        "有自检项没过\n{stdout}"
    );
}
