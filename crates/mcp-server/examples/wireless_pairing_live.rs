//! Live verification of manual wireless-debugging pairing against a real
//! Android device. Covers mDNS pairing-endpoint discovery, `adb pair` wire
//! framing, post-pair connect-endpoint ranking/discovery, `adb connect`, and
//! the final online-transport verification through the public `Diagnostics`
//! orchestration used by the Tauri wizard.
//!
//! The phone must have Wireless debugging enabled and its six-digit pairing
//! dialog open. Run:
//!
//! ```text
//! cargo run -p mcp-server --example wireless_pairing_live -- \
//!   <pairing-ip:pairing-port> <six-digit-code> [connect-ip:connect-port]
//! ```

#![allow(
    clippy::print_stdout,
    clippy::unwrap_used,
    reason = "interactive example binary: stdout output and panics are intentional"
)]

use mcp_server::adb::AdbManager;
use mcp_server::diagnostics::{Diagnostics, Snapshot};
use mcp_server::pairing::PairingStage;
use std::net::Ipv4Addr;
use std::time::{Duration, Instant};

const DISCOVERY_TIMEOUT: Duration = Duration::from_secs(20);
const POLL_INTERVAL: Duration = Duration::from_millis(250);

fn parse_endpoint(value: &str) -> (String, u16) {
    let (host, port) = value
        .rsplit_once(':')
        .unwrap_or_else(|| panic!("endpoint must have the form ipv4:port, got {value:?}"));
    let port = port
        .parse::<u16>()
        .unwrap_or_else(|_| panic!("endpoint port must be a u16, got {value:?}"));
    host.parse::<Ipv4Addr>()
        .unwrap_or_else(|_| panic!("endpoint host must be an IPv4 literal, got {value:?}"));
    (host.to_string(), port)
}

async fn wait_for_snapshot_value(
    diagnostics: &Diagnostics,
    timeout: Duration,
    mut pick: impl FnMut(&Snapshot) -> Option<String>,
) -> Option<String> {
    let deadline = Instant::now() + timeout;
    loop {
        let snapshot = diagnostics.build_snapshot().await;
        if let Some(value) = pick(&snapshot) {
            return Some(value);
        }
        if Instant::now() >= deadline {
            return None;
        }
        tokio::time::sleep(POLL_INTERVAL).await;
    }
}

#[tokio::main]
async fn main() {
    let args = std::env::args().collect::<Vec<_>>();
    assert!(
        (3..=4).contains(&args.len()),
        "usage: {} <pairing-ip:pairing-port> <pairing-code> [connect-ip:connect-port]",
        args.first().map_or("wireless_pairing_live", String::as_str)
    );

    let (entered_host, entered_port) = parse_endpoint(&args[1]);
    let pairing_code = args[2].clone();
    let connect_override = args.get(3).map(|endpoint| parse_endpoint(endpoint));

    let diagnostics = Diagnostics::new("wireless-pairing-live");
    diagnostics.set_transport(Some("wifi".to_string())).await;
    diagnostics.start_manual_pairing().await;
    println!(
        "manual pairing discovery started; entered pairing endpoint {entered_host}:{entered_port}"
    );

    let (pair_host, pair_port) =
        wait_for_snapshot_value(&diagnostics, DISCOVERY_TIMEOUT, |snapshot| {
            snapshot.suggested_pairing_address.clone()
        })
        .await
        .map_or_else(
            || {
                println!("mDNS pairing discovery timed out; falling back to the entered endpoint");
                (entered_host, entered_port)
            },
            |endpoint| {
                println!("mDNS pairing endpoint discovered: {endpoint}");
                parse_endpoint(&endpoint)
            },
        );

    let pair_output = diagnostics
        .wizard_manual_pair(pair_host.clone(), pair_port, pairing_code)
        .await
        .unwrap_or_else(|error| panic!("manual pair failed: {error}"));
    println!("pair accepted: {pair_output}");

    let (connect_host, connect_port) = if let Some(endpoint) = connect_override {
        endpoint
    } else {
        let endpoint = wait_for_snapshot_value(&diagnostics, DISCOVERY_TIMEOUT, |snapshot| {
            snapshot.suggested_connect_address.clone()
        })
        .await
        .unwrap_or_else(|| panic!("post-pair connect endpoint discovery timed out"));
        println!("post-pair connect endpoint discovered: {endpoint}");
        parse_endpoint(&endpoint)
    };

    diagnostics
        .wizard_connect(connect_host.clone(), connect_port)
        .await
        .unwrap_or_else(|error| panic!("wizard connect failed: {error}"));

    let snapshot = diagnostics.build_snapshot().await;
    assert_eq!(snapshot.wizard_progress.stage, PairingStage::Finished);
    assert_eq!(snapshot.phase, "finished");

    let endpoint = format!("{connect_host}:{connect_port}");
    let devices = AdbManager::new()
        .and_then(|manager| manager.list_devices())
        .unwrap_or_else(|error| panic!("adb device listing failed: {error}"));
    let device = devices
        .iter()
        .find(|device| device.serial == endpoint)
        .unwrap_or_else(|| panic!("connected endpoint {endpoint} is absent from adb devices"));
    assert_eq!(device.state, "device");

    println!(
        "live manual wireless pairing PASSED: pair={pair_host}:{pair_port} connect={endpoint} state={}",
        device.state
    );
}
