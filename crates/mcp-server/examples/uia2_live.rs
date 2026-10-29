//! Live verification of the persistent UiAutomator2 server against a real
//! device/emulator. Covers: install flow + state transitions, forward +
//! `/status` + session + `/source`, XPath parity with `uiautomator dump`,
//! W3C tap/swipe, server + shell screenshots, `uiautomator dump` conflict,
//! adb restart recovery, enable/disable/restart controls, forward release,
//! and dump/screenshot timings.
//!
//! Run: `cargo run -p mcp-server --example uia2_live -- [serial]`

#![allow(
    clippy::print_stdout,
    clippy::unwrap_used,
    reason = "interactive example binary: stdout output and panics are intentional"
)]

use mcp_server::adb::AdbManager;
use mcp_server::ui::UiAutomatorBridge;
use mcp_server::ui::uia2_server::{UiAutomatorState, servers};
use mcp_server::ui::xml_parser::{UiNode, find_by_xpath, parse_ui_hierarchy};
use std::collections::BTreeSet;
use std::time::{Duration, Instant};

const SERIAL: &str = "emulator-5554";

/// Wait until `serial` reaches `Running`, driving `reconcile` like the
/// production diagnostics loop. Transient `Error` is tolerated — a failed
/// worker retries after backoff on the next reconcile.
fn wait_state(serial: &str, online: &[String], timeout: Duration) -> String {
    let deadline = Instant::now() + timeout;
    let mut last = String::new();
    loop {
        servers().reconcile(online);
        if let Some(s) = servers().status(serial) {
            last = format!("{:?} msg={:?}", s.state, s.message);
            if s.state == UiAutomatorState::Running {
                return last;
            }
        }
        if Instant::now() > deadline {
            return format!("TIMEOUT in {last}");
        }
        std::thread::sleep(Duration::from_millis(500));
    }
}

/// Signature set for parity checks: (tag, class, text, resource-id, bounds).
fn signatures(node: &UiNode, out: &mut BTreeSet<String>) {
    if node.tag == "hierarchy" {
        for c in &node.children {
            signatures(c, out);
        }
        return;
    }
    let sig = format!(
        "{}|{}|{}|{}|{}",
        node.tag,
        node.get_attr("class").unwrap_or(""),
        node.get_attr("text").unwrap_or(""),
        node.get_attr("resource-id").unwrap_or(""),
        node.get_attr("bounds").unwrap_or(""),
    );
    out.insert(sig);
    for c in &node.children {
        signatures(c, out);
    }
}

fn count_nodes(node: &UiNode) -> usize {
    usize::from(node.tag == "node") + node.children.iter().map(count_nodes).sum::<usize>()
}

/// `page_source` can transiently fail (accessibility window not ready,
/// session lost) — `mark_failed` then schedules a worker restart, which the
/// next `reconcile` executes. Poll like production's diagnostics loop does.
fn source_or_retry(serial: &str, online: &[String], timeout: Duration) -> String {
    let deadline = Instant::now() + timeout;
    loop {
        if let Some(xml) = servers().page_source(Some(serial)) {
            return xml;
        }
        servers().reconcile(online);
        assert!(
            Instant::now() <= deadline,
            "page_source still failing after {timeout:?}"
        );
        std::thread::sleep(Duration::from_secs(2));
    }
}

/// `adb forward --list` is a host-side request — the `adb_client` crate has
/// no API for it, so call the adb binary directly (it is on PATH here).
fn forwards(serial: &str) -> String {
    let out = std::process::Command::new("adb")
        .args(["-s", serial, "forward", "--list"])
        .output()
        .expect("adb forward --list");
    String::from_utf8_lossy(&out.stdout).to_string()
}

fn ps_uia2(adb: &AdbManager, serial: &str) -> String {
    adb.shell(Some(serial), "ps -A | grep uiautomator2")
        .output
        .unwrap_or_default()
}

/// `uiautomator dump` + parse, with retries — the dump occasionally produces
/// an empty file right after a screen transition.
fn shell_tree(adb: &AdbManager, serial: &str) -> UiNode {
    for _ in 0..5 {
        let dump = adb
            .shell(
                Some(serial),
                "uiautomator dump /sdcard/window_dump.xml && cat /sdcard/window_dump.xml",
            )
            .output
            .unwrap_or_default();
        let start = dump
            .find("<?xml")
            .or_else(|| dump.find("<hierarchy"))
            .unwrap_or(0);
        if let Ok(root) = parse_ui_hierarchy(&dump[start..])
            && count_nodes(&root) > 0
        {
            return root;
        }
        std::thread::sleep(Duration::from_millis(800));
    }
    panic!("uiautomator dump produced no tree");
}

fn main() {
    env_logger::Builder::new()
        .filter_level(log::LevelFilter::Info)
        .format_timestamp_millis()
        .init();
    let serial = std::env::args()
        .nth(1)
        .unwrap_or_else(|| SERIAL.to_string());
    let adb = AdbManager::new().expect("adb manager");
    let bridge = UiAutomatorBridge::from_manager(AdbManager::new().unwrap());

    let online: Vec<String> = adb
        .list_devices()
        .expect("list_devices")
        .iter()
        .filter(|d| d.state == "device")
        .map(|d| d.serial.clone())
        .collect();
    assert!(online.contains(&serial), "{serial} not online: {online:?}");
    println!("== online devices: {online:?}");

    // --- 0. baseline shell dump (no UiAutomator2 server holding UiAutomation)
    println!("== [0] shell uiautomator dump baseline");
    let _ = adb.shell(
        Some(&serial),
        "am force-stop io.appium.uiautomator2.server.test; \
         am force-stop io.appium.uiautomator2.server",
    );
    // Drop forwards leaked by earlier interrupted runs.
    let _ = std::process::Command::new("adb")
        .args(["-s", &serial, "forward", "--remove-all"])
        .output();
    std::thread::sleep(Duration::from_secs(2));
    let _ = bridge.press_home(Some(&serial));
    std::thread::sleep(Duration::from_secs(1));
    let shell_root = shell_tree(&adb, &serial);
    let n_shell = count_nodes(&shell_root);
    let mut base_sigs = BTreeSet::new();
    signatures(&shell_root, &mut base_sigs);
    println!("   baseline nodes={n_shell} sigs={}", base_sigs.len());

    // --- 1. install flow + state transitions -------------------------------
    println!("== [1] reconcile -> install/start");
    servers().reconcile(&online);
    let mut last = String::new();
    let deadline = Instant::now() + Duration::from_secs(120);
    while Instant::now() < deadline {
        if let Some(s) = servers().status(&serial) {
            let cur = format!("{:?}", s.state);
            if cur != last {
                println!(
                    "   state: {cur} ver={:?} port={:?} msg={:?}",
                    s.version, s.local_port, s.message
                );
                last = cur;
            }
            if s.state == UiAutomatorState::Running {
                break;
            }
        }
        std::thread::sleep(Duration::from_millis(300));
    }
    let st = servers().status(&serial).expect("status");
    assert_eq!(
        st.state,
        UiAutomatorState::Running,
        "server did not reach Running: {st:?}"
    );
    let port = st.local_port.expect("local port");
    println!("   RUNNING version={:?} port={port}", st.version);

    // --- 2. packages + instrumentation + forward ---------------------------
    println!("== [2] packages/instrumentation/forward");
    let pkgs = adb
        .shell(Some(&serial), "pm list packages | grep uiautomator2")
        .output
        .unwrap_or_default();
    assert!(
        pkgs.contains("io.appium.uiautomator2.server"),
        "server apk missing: {pkgs}"
    );
    assert!(
        pkgs.contains("io.appium.uiautomator2.server.test"),
        "test apk missing: {pkgs}"
    );
    println!("   packages ok:\n{pkgs}");
    let ps = ps_uia2(&adb, &serial);
    println!("   ps: {ps}");
    assert!(!ps.trim().is_empty(), "instrumentation process not running");
    let fwd = forwards(&serial);
    println!("   forwards:\n{fwd}");
    assert!(
        fwd.contains(&format!("tcp:{port}")),
        "forward for port {port} missing: {fwd}"
    );

    // --- 3. XPath parity vs the baseline shell dump --------------------------
    // `uiautomator dump` cannot run while the server holds UiAutomation (see
    // step 7), so compare against the baseline captured before startup.
    println!("== [3] /source vs shell-dump baseline parity");
    let t = Instant::now();
    let xml = source_or_retry(&serial, &online, Duration::from_secs(45));
    let t_source = t.elapsed();
    let srv_root = mcp_server::ui::xml_parser::parse_server_hierarchy(&xml).expect("parse source");

    let n_srv = count_nodes(&srv_root);
    println!(
        "   nodes: server={n_srv} shell={n_shell}  source={}B",
        xml.len()
    );
    assert!(n_srv > 0, "empty hierarchy");

    let mut a = BTreeSet::new();
    signatures(&srv_root, &mut a);
    let common = a.intersection(&base_sigs).count();
    println!(
        "   signatures: server={} shell={} common={}",
        a.len(),
        base_sigs.len(),
        common
    );
    // Dynamic UI (clocks, indicators) can differ slightly; require >=80% overlap.
    let ratio = f64::from(u32::try_from(common).unwrap_or(u32::MAX))
        / f64::from(u32::try_from(a.len().min(base_sigs.len()).max(1)).unwrap_or(u32::MAX));
    assert!(ratio >= 0.8, "parity too low: {ratio:.0}%");

    for xp in [
        "//node",
        "//node[@clickable='true']",
        "//node[@class='android.widget.TextView']",
    ] {
        let sa = find_by_xpath(&srv_root, xp).len();
        let sb = find_by_xpath(&shell_root, xp).len();
        println!("   xpath {xp}: server={sa} shell={sb}");
    }
    println!("   timing: source={t_source:?}");

    // --- 4. tap + swipe via server ------------------------------------------
    println!("== [4] tap + swipe");
    let r = bridge.tap(Some(&serial), 540, 1200);
    println!(
        "   tap: success={} out={:?} err={:?}",
        r.success, r.output, r.error
    );
    assert!(r.success);
    std::thread::sleep(Duration::from_millis(400));
    let r = bridge.swipe(Some(&serial), 540, 1600, 540, 800, 300);
    println!(
        "   swipe: success={} out={:?} err={:?}",
        r.success, r.output, r.error
    );
    assert!(r.success);
    std::thread::sleep(Duration::from_millis(600));

    // --- 5. screenshot (server + shell_bytes) -------------------------------
    println!("== [5] screenshot");
    let t = Instant::now();
    let png = servers()
        .screenshot(Some(&serial))
        .expect("server screenshot");
    let t_srv_shot = t.elapsed();
    assert_eq!(&png[..8], b"\x89PNG\r\n\x1a\n", "server screenshot not PNG");
    let img = image::load_from_memory(&png).expect("decode png");
    println!(
        "   server: {}B {:?}x{:?} in {t_srv_shot:?}",
        png.len(),
        img.width(),
        img.height()
    );
    assert!(img.width() > 0 && img.height() > 0);

    let t = Instant::now();
    let raw = adb
        .shell_bytes(Some(&serial), "screencap -p")
        .expect("shell_bytes screencap");
    let t_shell_shot = t.elapsed();
    // adb shell may mangle binary (\r\n). Check PNG magic first.
    let magic_ok = raw.starts_with(b"\x89PNG\r\n\x1a\n");
    let decodable = image::load_from_memory(&raw).is_ok();
    println!(
        "   shell_bytes: {}B magic_ok={magic_ok} decodable={decodable} in {t_shell_shot:?}",
        raw.len()
    );

    // --- 6. dump_ui timing (server vs shell) --------------------------------
    println!("== [6] dump_ui timings");
    let t = Instant::now();
    let r1 = bridge.dump_ui(Some(&serial)).expect("server dump_ui");
    let t1 = t.elapsed();
    assert_eq!(
        count_nodes(&r1),
        count_nodes(&srv_root).max(1),
        "unexpected empty tree"
    );
    println!("   server path: {t1:?}");

    // --- 7. uiautomator dump conflict ---------------------------------------
    // The shell tool opens its own UiAutomation; while the appium server
    // holds one, the shell's snapshot typically starves (and can wedge the
    // server). Run it on a thread — `adb shell` has no client-side timeout.
    println!("== [7] uiautomator dump while server runs");
    let (tx, rx) = std::sync::mpsc::channel();
    let serial2 = serial.clone();
    std::thread::spawn(move || {
        let adb = AdbManager::new().unwrap();
        let t = Instant::now();
        let r = adb.shell(
            Some(&serial2),
            "uiautomator dump /sdcard/window_dump2.xml && echo DUMPED",
        );
        let _ = tx.send((r.success, r.output, t.elapsed()));
    });
    match rx.recv_timeout(Duration::from_secs(30)) {
        Ok((success, out, elapsed)) => println!(
            "   shell dump: success={success} {elapsed:?} out={:?}",
            out.map(|s| s[..s.len().min(80)].to_string())
        ),
        Err(_) => println!("   shell dump: blocked >30s while server holds UiAutomation"),
    }
    // Whether or not the dump wedged the server's UiAutomation, the health
    // path must recover: `mark_failed` -> reconcile -> stale detect -> restart.
    let xml = source_or_retry(&serial, &online, Duration::from_secs(90));
    println!("   /source after conflict: ok ({}B)", xml.len());

    // --- 8. restart ----------------------------------------------------------
    println!("== [8] restart");
    servers().restart(&serial).expect("restart");
    println!(
        "   after restart: {:?}",
        wait_state(&serial, &online, Duration::from_secs(60))
    );
    assert_eq!(
        servers().status(&serial).unwrap().state,
        UiAutomatorState::Running
    );
    assert!(servers().page_source(Some(&serial)).is_some());

    // --- 9. adb kill-server recovery ----------------------------------------
    println!("== [9] adb kill-server recovery");
    adb.kill_server();
    std::thread::sleep(Duration::from_secs(2));
    // The adb server restarts and the emulator reconnects asynchronously —
    // poll until it comes back.
    let mut online2 = Vec::new();
    let deadline = Instant::now() + Duration::from_secs(60);
    while Instant::now() < deadline {
        online2 = adb
            .list_devices()
            .unwrap_or_default()
            .iter()
            .filter(|d| d.state == "device")
            .map(|d| d.serial.clone())
            .collect();
        if online2.contains(&serial) {
            break;
        }
        std::thread::sleep(Duration::from_secs(2));
    }
    println!("   online after kill: {online2:?}");
    assert!(online2.contains(&serial));
    // Forwards die with the adb server.
    println!("   forwards after kill: {:?}", forwards(&serial));
    servers().reconcile(&online2);
    println!(
        "   after reconcile: {:?}",
        wait_state(&serial, &online2, Duration::from_secs(120))
    );
    assert_eq!(
        servers().status(&serial).unwrap().state,
        UiAutomatorState::Running
    );

    // --- 10. disable -> cleanup ----------------------------------------------
    println!("== [10] disable -> teardown");
    servers().set_enabled(false);
    std::thread::sleep(Duration::from_secs(4));
    let st = servers().status(&serial).expect("status after disable");
    assert_eq!(st.state, UiAutomatorState::Disabled);
    let cur_port = servers()
        .status(&serial)
        .and_then(|s| s.local_port)
        .map(|p| format!("tcp:{p}"));
    let fwd = forwards(&serial);
    let ps = ps_uia2(&adb, &serial);
    println!("   forwards after disable: {fwd:?} ps: {ps:?} ours={cur_port:?}");
    assert!(
        cur_port.is_none_or(|p| !fwd.contains(&p)),
        "forward not released: {fwd}"
    );
    assert!(ps.trim().is_empty(), "instrumentation still running: {ps}");
    // Shell fallback path now.
    let t = Instant::now();
    let r2 = bridge.dump_ui(Some(&serial)).expect("shell dump_ui");
    let t2 = t.elapsed();
    assert!(count_nodes(&r2) > 0);
    println!("   shell dump_ui: {t2:?} (server path was {t1:?})");

    // --- 11. enable -> recover -----------------------------------------------
    println!("== [11] enable -> running again");
    servers().set_enabled(true);
    servers().reconcile(std::slice::from_ref(&serial));
    println!(
        "   {:?}",
        wait_state(&serial, &online, Duration::from_secs(60))
    );
    assert_eq!(
        servers().status(&serial).unwrap().state,
        UiAutomatorState::Running
    );

    // --- 12. stop_all -> full cleanup -----------------------------------------
    println!("== [12] stop_all");
    let cur_port = servers()
        .status(&serial)
        .and_then(|s| s.local_port)
        .map(|p| format!("tcp:{p}"));
    servers().stop_all();
    std::thread::sleep(Duration::from_secs(3));
    let fwd = forwards(&serial);
    let ps = ps_uia2(&adb, &serial);
    println!("   forwards: {fwd:?} ps: {ps:?} ours={cur_port:?}");
    assert!(cur_port.is_none_or(|p| !fwd.contains(&p)));
    assert_eq!(ps.trim(), "");

    println!("== ALL CHECKS PASSED");
}
