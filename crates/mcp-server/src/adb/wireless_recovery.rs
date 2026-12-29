//! Self-healing for wireless ADB transports.
//!
//! Android may tear down wireless debugging when the phone roams between
//! Wi-Fi radios or the network configuration changes. The TLS listener then
//! returns on a fresh random port while the host-side adb transport remains
//! offline (or disappears after adb's short reconnect window). This module
//! contains the conservative planner behind the app's recovery loop:
//!
//! - only devices already represented by an adb transport are trusted;
//! - `_adb-tls-connect` advertisements are probed before use because stale
//!   Bonjour records can outlive their listener;
//! - manually disconnected devices suppress recovery by stable mDNS identity
//!   and by every IPv4 address previously associated with that identity;
//! - retries are rate-limited per advertised endpoint, while a freshly
//!   randomized endpoint is tried immediately.

use super::adb_manager::{
    AdbDevice, MdnsService, explicit_endpoint_ip, has_mdns_conflict_suffix, mdns_connect_instance,
};
use std::collections::{BTreeMap, HashMap, HashSet};
use std::net::{Ipv4Addr, SocketAddrV4};
use std::time::{Duration, Instant};

/// Endpoint/identity pair whose last connect attempt is rate-limited.
#[derive(Clone, Debug, Eq, Hash, PartialEq)]
struct RecoveryKey {
    /// Canonical mDNS instance identity (conflict suffix removed).
    identity: String,
    /// Advertised IPv4 endpoint.
    endpoint: SocketAddrV4,
}

/// Rate-limit state for one endpoint/identity pair.
#[derive(Clone, Copy, Debug)]
struct RecoveryAttempt {
    /// Last time a connect was attempted.
    last: Instant,
    /// Number of attempts made for this endpoint.
    count: u32,
}

/// Trusted wireless-device memory and per-endpoint retry state.
///
/// Trust is intentionally host-derived: an endpoint/instance becomes known
/// only after the local adb server has had a transport for that device. An
/// arbitrary open `_adb-tls-connect` advertisement on the LAN is therefore
/// never enough for this planner to initiate a connection.
#[derive(Debug, Default)]
pub(crate) struct WirelessRecoveryState {
    /// IPv4 addresses observed on trusted wireless adb transports.
    known_ips: HashSet<Ipv4Addr>,
    /// Canonical mDNS identities mapped to every IPv4 address where they
    /// were observed. The address set lets manual-disconnect suppression
    /// survive DHCP moves in both directions.
    instance_ips: HashMap<String, HashSet<Ipv4Addr>>,
    /// Last connect attempt per identity+endpoint.
    attempts: HashMap<RecoveryKey, RecoveryAttempt>,
}

/// A concrete wireless-recovery action planned for the adb server.
#[derive(Clone, Debug, Eq, PartialEq)]
pub(crate) struct WirelessReconnectPlan {
    /// Fresh, TCP-reachable endpoint to pass to `adb connect`.
    pub endpoint: SocketAddrV4,
    /// Offline/stale adb transports that must be removed first so
    /// `host:connect` is not rejected as a duplicate.
    pub drop_serials: Vec<String>,
    /// Canonical mDNS identity being recovered (for diagnostics).
    pub identity: String,
    /// One-based attempt number for this identity+endpoint.
    pub attempt: u32,
}

/// Strip Bonjour normalization/conflict decoration from an mDNS instance.
///
/// Wireless adb uses a persistent device GUID (`persist.adb.wifi.guid`), so
/// the base instance identifies the physical phone even when Bonjour creates
/// `name (2)` after a stale record collision. The conflict-shape check in
/// [`has_mdns_conflict_suffix`] avoids treating arbitrary parentheses in a
/// hostname as a conflict suffix.
pub(crate) fn canonical_mdns_instance(instance: &str) -> &str {
    let normalized = instance
        .trim_end_matches('.')
        .trim_end_matches(".local")
        .trim_end_matches('.');
    if has_mdns_conflict_suffix(normalized) {
        normalized
            .rsplit_once(" (")
            .map_or(normalized, |(base, _)| base)
    } else {
        normalized
    }
}

/// Whether a service record advertises a wireless-debugging connect endpoint.
fn is_connect_service(service: &MdnsService) -> bool {
    service.reg_type.contains("_adb-tls-connect")
}

/// Delay before the next connect attempt after `previous_attempts` attempts
/// on the same endpoint. A randomized new port gets its own key and therefore
/// starts without delay; this table only prevents hammering one stale or
/// unreachable-but-open endpoint.
const fn retry_delay(previous_attempts: u32) -> Duration {
    match previous_attempts {
        0 => Duration::ZERO,
        1 => Duration::from_secs(3),
        2 => Duration::from_secs(5),
        3 => Duration::from_secs(10),
        4 => Duration::from_secs(30),
        _ => Duration::from_secs(60),
    }
}

/// Whether adb's state requires user intervention, making an automatic
/// reconnect useless until that state changes.
fn state_requires_user_action(state: &str) -> bool {
    matches!(state, "unauthorized" | "no permissions")
}

/// Parse an explicit `IPv4:port` adb serial as a socket address.
fn explicit_endpoint_addr(serial: &str) -> Option<SocketAddrV4> {
    serial.parse::<SocketAddrV4>().ok()
}

/// Whether adb is already connecting/authorizing toward the live endpoint.
///
/// mDNS-named transports were originally connected by instance name, so
/// adb's reconnect lambda re-resolves the current advertised endpoint and
/// can follow wireless debugging's random port by itself. Explicit
/// `ip:port` transports cannot: when their fixed endpoint differs from the
/// fresh advertisement they are merely hammering a dead port and recovery
/// must replace them.
fn reconnect_already_targets_endpoint(
    device: &AdbDevice,
    identity: &str,
    endpoint: SocketAddrV4,
) -> bool {
    if !matches!(device.state.as_str(), "connecting" | "authorizing") {
        return false;
    }
    if mdns_connect_instance(&device.serial)
        .is_some_and(|instance| canonical_mdns_instance(instance) == identity)
    {
        return true;
    }
    explicit_endpoint_addr(&device.serial) == Some(endpoint)
}

/// Whether `device` belongs to the physical host represented by `identity`
/// or one of its associated IPv4 addresses.
fn device_matches_identity(
    device: &AdbDevice,
    identity: &str,
    associated_ips: &HashSet<Ipv4Addr>,
) -> bool {
    if explicit_endpoint_ip(&device.serial).is_some_and(|ip| associated_ips.contains(&ip)) {
        return true;
    }
    mdns_connect_instance(&device.serial)
        .is_some_and(|instance| canonical_mdns_instance(instance) == identity)
}

/// Whether a manual-disconnect marker suppresses this recovery candidate.
///
/// Endpoint markers apply to the whole IPv4 host, not merely one random
/// port: wireless debugging randomizes the port on every restart, so exact
/// endpoint matching would make "Kill" ineffective. mDNS
/// markers apply by canonical identity, including conflict-renamed aliases.
fn manual_blocks_identity(
    manual_disconnects: &HashSet<String>,
    identity: &str,
    associated_ips: &HashSet<Ipv4Addr>,
) -> bool {
    manual_disconnects.iter().any(|serial| {
        if let Some(ip) = explicit_endpoint_ip(serial) {
            return associated_ips.contains(&ip);
        }
        mdns_connect_instance(serial)
            .is_some_and(|instance| canonical_mdns_instance(instance) == identity)
    })
}

impl WirelessRecoveryState {
    /// Learn trust associations from adb transports currently known to the
    /// host. Offline transports count too: they are proof that this adb
    /// server (and normally the user/pairing keystore) already trusted the
    /// physical device before the phone-side listener disappeared.
    pub(crate) fn learn_transports(
        &mut self,
        devices: &[AdbDevice],
        services: &[MdnsService],
        manual_disconnects: &HashSet<String>,
    ) {
        for device in devices {
            if manual_disconnects.contains(&device.serial) {
                continue;
            }
            if let Some(instance) = mdns_connect_instance(&device.serial) {
                let identity = canonical_mdns_instance(instance).to_string();
                let service_ips: Vec<Ipv4Addr> = services
                    .iter()
                    .filter(|service| is_connect_service(service))
                    .filter(|service| canonical_mdns_instance(&service.name) == identity)
                    .map(|service| *service.addr.ip())
                    .collect();
                let ips = self.instance_ips.entry(identity).or_default();
                for ip in service_ips {
                    ips.insert(ip);
                    self.known_ips.insert(ip);
                }
            }
            if let Some(ip) = explicit_endpoint_ip(&device.serial) {
                self.known_ips.insert(ip);
                for service in services
                    .iter()
                    .filter(|service| is_connect_service(service) && *service.addr.ip() == ip)
                {
                    let identity = canonical_mdns_instance(&service.name).to_string();
                    self.instance_ips.entry(identity).or_default().insert(ip);
                }
            }
        }
    }

    /// Learn service identities for a host after the user deliberately
    /// connects to `ip`. The endpoint itself is user-supplied consent; only
    /// identities advertised by that same host are associated with it.
    pub(crate) fn learn_endpoint_services(&mut self, ip: Ipv4Addr, services: &[MdnsService]) {
        self.known_ips.insert(ip);
        for service in services
            .iter()
            .filter(|service| is_connect_service(service) && *service.addr.ip() == ip)
        {
            let identity = canonical_mdns_instance(&service.name).to_string();
            self.instance_ips.entry(identity).or_default().insert(ip);
        }
    }

    /// Whether this process has ever verified a wireless adb transport.
    /// Used to keep the independent Bonjour browse feeding recovery after
    /// adb drops the last wireless transport, without starting that browse
    /// for USB-only users.
    pub(crate) fn has_trusted_wireless_device(&self) -> bool {
        !self.known_ips.is_empty() || !self.instance_ips.is_empty()
    }

    /// Canonical mDNS identities ever associated with `ip`. Used when an
    /// explicit user reconnect re-enables auto-recovery for that physical
    /// host.
    pub(crate) fn identities_for_ip(&self, ip: Ipv4Addr) -> HashSet<String> {
        self.instance_ips
            .iter()
            .filter(|(_, ips)| ips.contains(&ip))
            .map(|(identity, _)| identity.clone())
            .collect()
    }

    /// Every IPv4 address ever associated with the same physical devices as
    /// `ip`, including `ip` itself. Wireless debugging identities survive
    /// DHCP moves, so this is the endpoint-marker set a deliberate user
    /// reconnect must clear. Identities without any learned address
    /// correlation contribute nothing beyond `ip`.
    pub(crate) fn endpoint_ips_for_ip(&self, ip: Ipv4Addr) -> HashSet<Ipv4Addr> {
        let mut endpoints = HashSet::from([ip]);
        for ips in self.instance_ips.values() {
            if ips.contains(&ip) {
                endpoints.extend(ips.iter().copied());
            }
        }
        endpoints
    }

    /// Number of attempts this state has made for `identity` at `endpoint`.
    /// Integration tests use this to prove one `Diagnostics` instance
    /// rate-limited itself without counting attempts made by an independent
    /// refresh that parallel tests may already have in flight.
    #[cfg(test)]
    pub(crate) fn attempt_count_for_test(
        &self,
        identity: &str,
        endpoint: SocketAddrV4,
    ) -> Option<u32> {
        self.attempts
            .get(&RecoveryKey {
                identity: identity.to_string(),
                endpoint,
            })
            .map(|attempt| attempt.count)
    }

    /// Drop all retry state for `identity` after any transport for the
    /// physical device is online again.
    fn reset_attempts(&mut self, identity: &str) {
        self.attempts.retain(|key, _| key.identity != identity);
    }

    /// Plan fresh `adb connect ip:port` actions for trusted wireless devices
    /// whose adb transport is offline or absent while a live advertisement
    /// proves that the phone-side TLS listener is back.
    ///
    /// The planner mutates retry state when it emits a plan. This makes the
    /// first immediate refresh a no-op even if the blocking adb exchange has
    /// not produced a device-list update yet. `endpoint_open` is injectable
    /// because TCP probing is the only ground truth that distinguishes a live
    /// advertisement from a stale Bonjour record.
    pub(crate) fn plan_reconnects(
        &mut self,
        devices: &[AdbDevice],
        services: &[MdnsService],
        manual_disconnects: &HashSet<String>,
        now: Instant,
        endpoint_open: impl Fn(SocketAddrV4) -> bool,
    ) -> Vec<WirelessReconnectPlan> {
        let mut groups: BTreeMap<String, Vec<&MdnsService>> = BTreeMap::new();
        for service in services
            .iter()
            .filter(|service| is_connect_service(service))
        {
            let identity = canonical_mdns_instance(&service.name);
            if !identity.is_empty() {
                groups
                    .entry(identity.to_string())
                    .or_default()
                    .push(service);
            }
        }

        let mut plans = Vec::new();
        for (identity, grouped_services) in groups {
            let mut associated_ips: HashSet<Ipv4Addr> = grouped_services
                .iter()
                .map(|service| *service.addr.ip())
                .collect();
            if let Some(learned_ips) = self.instance_ips.get(&identity) {
                associated_ips.extend(learned_ips.iter().copied());
            }

            // A previously trusted IP address alone is not proof of identity:
            // DHCP can hand it to a different device while the original phone
            // is away. Recovery requires the stable wireless-debugging
            // instance to have been correlated with a host-side transport.
            let trusted = self.instance_ips.contains_key(&identity);
            if !trusted || manual_blocks_identity(manual_disconnects, &identity, &associated_ips) {
                continue;
            }

            let matching: Vec<&AdbDevice> = devices
                .iter()
                .filter(|device| device_matches_identity(device, &identity, &associated_ips))
                .collect();
            if matching.iter().any(|device| device.state == "device") {
                self.reset_attempts(&identity);
                continue;
            }
            if matching
                .iter()
                .any(|device| state_requires_user_action(&device.state))
            {
                continue;
            }

            let mut seen_endpoints = HashSet::new();
            let mut candidates: Vec<&MdnsService> = grouped_services
                .iter()
                .copied()
                .filter(|service| seen_endpoints.insert(service.addr))
                .filter(|service| endpoint_open(service.addr))
                .collect();
            if candidates.is_empty() {
                continue;
            }
            candidates.sort_by(|left, right| {
                has_mdns_conflict_suffix(&left.name)
                    .cmp(&has_mdns_conflict_suffix(&right.name))
                    .then_with(|| left.addr.ip().cmp(right.addr.ip()))
                    .then_with(|| left.addr.port().cmp(&right.addr.port()))
            });
            let endpoint = candidates
                .first()
                .expect("candidates is non-empty after the empty check")
                .addr;
            if matching
                .iter()
                .any(|device| reconnect_already_targets_endpoint(device, &identity, endpoint))
            {
                continue;
            }
            let key = RecoveryKey {
                identity: identity.clone(),
                endpoint,
            };
            let rate_limited = self.attempts.get(&key).is_some_and(|attempt| {
                now.saturating_duration_since(attempt.last) < retry_delay(attempt.count)
            });
            if rate_limited {
                continue;
            }

            let attempt = self
                .attempts
                .get(&key)
                .map_or(1, |attempt| attempt.count.saturating_add(1));
            self.attempts.insert(
                key,
                RecoveryAttempt {
                    last: now,
                    count: attempt,
                },
            );

            let mut drop_serials: Vec<String> = matching
                .iter()
                .filter(|device| device.state != "device")
                .map(|device| device.serial.clone())
                .collect();
            drop_serials.sort();
            drop_serials.dedup();
            plans.push(WirelessReconnectPlan {
                endpoint,
                drop_serials,
                identity,
                attempt,
            });
        }
        plans
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn device(serial: &str, state: &str) -> AdbDevice {
        AdbDevice {
            serial: serial.to_string(),
            state: state.to_string(),
            product: None,
            model: None,
            device: None,
        }
    }

    fn service(name: &str, ip: Ipv4Addr, port: u16) -> MdnsService {
        MdnsService {
            name: name.to_string(),
            reg_type: "_adb-tls-connect._tcp".to_string(),
            addr: SocketAddrV4::new(ip, port),
        }
    }

    fn test_ip() -> Ipv4Addr {
        Ipv4Addr::new(192, 0, 2, 10)
    }

    fn open_only(ports: HashSet<u16>) -> impl Fn(SocketAddrV4) -> bool {
        move |addr| ports.contains(&addr.port())
    }

    #[test]
    fn learns_explicit_endpoint_and_recovers_new_wireless_port() {
        let ip = test_ip();
        let mut state = WirelessRecoveryState::default();
        let manual = HashSet::new();
        let initial_services = vec![service("adb-phone-abc123", ip, 40001)];
        state.learn_transports(
            &[device(&format!("{ip}:5555"), "device")],
            &initial_services,
            &manual,
        );

        let offline = vec![device(&format!("{ip}:5555"), "offline")];
        let moved_services = vec![service("adb-phone-abc123", ip, 40002)];
        let plans = state.plan_reconnects(
            &offline,
            &moved_services,
            &manual,
            Instant::now(),
            open_only(HashSet::from([40002])),
        );

        assert_eq!(plans.len(), 1);
        assert_eq!(plans[0].endpoint, SocketAddrV4::new(ip, 40002));
        assert_eq!(plans[0].drop_serials, vec![format!("{ip}:5555")]);
        assert_eq!(plans[0].identity, "adb-phone-abc123");
    }

    #[test]
    fn never_connects_an_unknown_wireless_advertisement() {
        let ip = test_ip();
        let mut state = WirelessRecoveryState::default();
        let manual = HashSet::new();
        let services = vec![
            service("", ip, 40000),
            service("adb-stranger-abc123", ip, 40001),
        ];

        let plans = state.plan_reconnects(
            &[],
            &services,
            &manual,
            Instant::now(),
            open_only(HashSet::from([40000, 40001])),
        );

        assert_eq!(plans, Vec::new());
    }

    #[test]
    fn trusted_ip_alone_does_not_trust_an_uncorrelated_advertisement() {
        let ip = test_ip();
        let mut state = WirelessRecoveryState::default();
        let manual = HashSet::new();
        state.learn_transports(&[device(&format!("{ip}:5555"), "device")], &[], &manual);
        assert!(state.has_trusted_wireless_device());

        // The explicit transport disappeared before any mDNS advertisement
        // could be correlated with it. Even though this advertiser reuses the
        // same IPv4 address (possible after DHCP reassignment), its stable
        // identity was never represented by a host-side adb transport.
        let services = vec![service("adb-stranger-dhcp123", ip, 40001)];
        let plans = state.plan_reconnects(
            &[],
            &services,
            &manual,
            Instant::now(),
            open_only(HashSet::from([40001])),
        );

        assert_eq!(plans, Vec::new());
    }

    #[test]
    fn online_associated_transport_suppresses_and_resets_recovery() {
        let ip = test_ip();
        let serial = format!("{ip}:40001");
        let mut state = WirelessRecoveryState::default();
        let manual = HashSet::new();
        let services = vec![service("adb-phone-abc123", ip, 40001)];
        state.learn_transports(&[device(&serial, "offline")], &services, &manual);
        let first = state.plan_reconnects(
            &[device(&serial, "offline")],
            &services,
            &manual,
            Instant::now(),
            open_only(HashSet::from([40001])),
        );
        assert_eq!(first.len(), 1);

        let plans = state.plan_reconnects(
            &[device(&serial, "device")],
            &services,
            &manual,
            Instant::now(),
            open_only(HashSet::from([40001])),
        );

        assert_eq!(plans, Vec::new());
        assert_eq!(state.attempts.len(), 0);
    }

    #[test]
    fn manual_disconnect_suppresses_by_ip_and_mdns_identity() {
        let ip = test_ip();
        let other_ip = Ipv4Addr::new(192, 0, 2, 11);
        let mut state = WirelessRecoveryState::default();
        let empty_manual = HashSet::new();
        let services = vec![service("adb-phone-abc123", ip, 40001)];
        state.learn_transports(
            &[device(&format!("{ip}:5555"), "device")],
            &services,
            &empty_manual,
        );

        let manual_ip = HashSet::from([format!("{ip}:5555")]);
        assert!(
            state
                .plan_reconnects(
                    &[],
                    &services,
                    &manual_ip,
                    Instant::now(),
                    open_only(HashSet::from([40001])),
                )
                .is_empty(),
            "an explicit endpoint marker must cover later random ports on that host"
        );

        let manual_identity =
            HashSet::from(["adb-phone-abc123 (2)._adb-tls-connect._tcp".to_string()]);
        assert!(
            state
                .plan_reconnects(
                    &[],
                    &services,
                    &manual_identity,
                    Instant::now(),
                    open_only(HashSet::from([40001])),
                )
                .is_empty(),
            "a conflict-renamed mDNS marker must suppress the canonical identity"
        );

        let unrelated_manual = HashSet::from([format!("{other_ip}:5555")]);
        assert_eq!(
            state
                .plan_reconnects(
                    &[],
                    &services,
                    &unrelated_manual,
                    Instant::now(),
                    open_only(HashSet::from([40001])),
                )
                .len(),
            1,
            "an unrelated manual marker must not suppress recovery"
        );
    }

    #[test]
    fn conflict_renamed_aliases_share_one_canonical_identity() {
        assert_eq!(
            canonical_mdns_instance("adb-phone-abc123"),
            "adb-phone-abc123"
        );
        assert_eq!(
            canonical_mdns_instance("adb-phone-abc123 (2)"),
            "adb-phone-abc123"
        );
        assert_eq!(
            canonical_mdns_instance("adb-phone-abc123.local."),
            "adb-phone-abc123"
        );
        assert_eq!(
            canonical_mdns_instance("adb-phone-abc123 (2).local."),
            "adb-phone-abc123"
        );
    }

    #[test]
    fn conflicted_serial_is_dropped_before_connecting_live_alias() {
        let ip = test_ip();
        let conflicted_serial = "adb-phone-abc123 (2)._adb-tls-connect._tcp";
        let mut state = WirelessRecoveryState::default();
        let manual = HashSet::new();
        let initial_services = vec![service("adb-phone-abc123 (2)", ip, 40001)];
        state.learn_transports(
            &[device(conflicted_serial, "device")],
            &initial_services,
            &manual,
        );

        let services = vec![
            service("adb-phone-abc123", ip, 40002),
            service("adb-phone-abc123", ip, 40003),
            service("adb-phone-abc123 (2)", ip, 40001),
        ];
        let plans = state.plan_reconnects(
            &[device(conflicted_serial, "offline")],
            &services,
            &manual,
            Instant::now(),
            open_only(HashSet::from([40001, 40002, 40003])),
        );

        assert_eq!(plans.len(), 1);
        assert_eq!(plans[0].endpoint, SocketAddrV4::new(ip, 40002));
        assert_eq!(plans[0].drop_serials, vec![conflicted_serial.to_string()]);
    }

    #[test]
    fn retries_back_off_per_endpoint_but_new_port_is_immediate() {
        let ip = test_ip();
        let mut state = WirelessRecoveryState::default();
        let manual = HashSet::new();
        let services = vec![service("adb-phone-abc123", ip, 40001)];
        state.learn_transports(
            &[device(&format!("{ip}:5555"), "device")],
            &services,
            &manual,
        );
        let now = Instant::now();
        let first = state.plan_reconnects(
            &[],
            &services,
            &manual,
            now,
            open_only(HashSet::from([40001, 40002])),
        );
        assert_eq!(first.len(), 1);
        assert!(
            state
                .plan_reconnects(
                    &[],
                    &services,
                    &manual,
                    now,
                    open_only(HashSet::from([40001, 40002])),
                )
                .is_empty(),
            "the same endpoint must be rate-limited"
        );

        let moved = vec![service("adb-phone-abc123", ip, 40002)];
        let immediate = state.plan_reconnects(
            &[],
            &moved,
            &manual,
            now,
            open_only(HashSet::from([40001, 40002])),
        );
        assert_eq!(immediate.len(), 1, "a fresh random port is retried at once");

        let later = state.plan_reconnects(
            &[],
            &services,
            &manual,
            now + Duration::from_secs(4),
            open_only(HashSet::from([40001])),
        );
        assert_eq!(
            later.len(),
            1,
            "the first backoff expires after three seconds"
        );
        assert_eq!(later[0].attempt, 2);
    }

    #[test]
    fn unreachable_or_transient_states_do_not_plan_reconnect() {
        let ip = test_ip();
        let mut state = WirelessRecoveryState::default();
        let manual = HashSet::new();
        let serial = "adb-phone-abc123._adb-tls-connect._tcp";
        let services = vec![service("adb-phone-abc123", ip, 40001)];
        state.learn_transports(&[device(serial, "device")], &services, &manual);

        assert!(
            state
                .plan_reconnects(
                    &[device(serial, "offline")],
                    &services,
                    &manual,
                    Instant::now(),
                    open_only(HashSet::new()),
                )
                .is_empty(),
            "stale advertisements with closed endpoints are ignored"
        );
        assert!(
            state
                .plan_reconnects(
                    &[device(serial, "connecting")],
                    &services,
                    &manual,
                    Instant::now(),
                    open_only(HashSet::from([40001])),
                )
                .is_empty(),
            "adb's in-flight mDNS reconnect must not be kicked"
        );
    }

    #[test]
    fn trusted_wireless_memory_survives_transport_disappearance() {
        let ip = test_ip();
        let mut state = WirelessRecoveryState::default();
        assert!(!state.has_trusted_wireless_device());
        state.learn_transports(
            &[device(&format!("{ip}:5555"), "device")],
            &[],
            &HashSet::new(),
        );
        assert!(state.has_trusted_wireless_device());
    }

    #[test]
    fn retry_delay_table_progresses_to_one_minute() {
        assert_eq!(retry_delay(0), Duration::ZERO);
        assert_eq!(retry_delay(1), Duration::from_secs(3));
        assert_eq!(retry_delay(2), Duration::from_secs(5));
        assert_eq!(retry_delay(3), Duration::from_secs(10));
        assert_eq!(retry_delay(4), Duration::from_secs(30));
        assert_eq!(retry_delay(5), Duration::from_secs(60));
        assert_eq!(retry_delay(u32::MAX), Duration::from_secs(60));
    }

    #[test]
    fn explicit_user_connect_consent_trusts_advertised_identity() {
        let ip = test_ip();
        let mut state = WirelessRecoveryState::default();
        let manual = HashSet::new();
        let services = vec![service("adb-phone-consent123", ip, 40001)];

        state.learn_endpoint_services(ip, &services);
        let plans = state.plan_reconnects(
            &[],
            &services,
            &manual,
            Instant::now(),
            open_only(HashSet::from([40001])),
        );

        assert_eq!(plans.len(), 1);
        assert_eq!(plans[0].identity, "adb-phone-consent123");
        assert!(state.identities_for_ip(ip).contains("adb-phone-consent123"));
    }

    #[test]
    fn endpoint_ips_follow_identity_across_a_dhcp_move() {
        let old_ip = test_ip();
        let new_ip = Ipv4Addr::new(192, 0, 2, 11);
        let mut state = WirelessRecoveryState::default();
        state.learn_transports(
            &[device(&format!("{old_ip}:5555"), "device")],
            &[service("adb-phone-dhcp123", old_ip, 40001)],
            &HashSet::new(),
        );
        state.learn_endpoint_services(new_ip, &[service("adb-phone-dhcp123", new_ip, 40002)]);
        state.learn_endpoint_services(
            Ipv4Addr::new(192, 0, 2, 99),
            &[service(
                "adb-phone-other",
                Ipv4Addr::new(192, 0, 2, 99),
                40003,
            )],
        );

        assert_eq!(
            state.endpoint_ips_for_ip(new_ip),
            HashSet::from([old_ip, new_ip])
        );
    }

    #[test]
    fn unauthorized_transport_waits_for_user_action() {
        let ip = test_ip();
        let serial = "adb-phone-auth123._adb-tls-connect._tcp";
        let mut state = WirelessRecoveryState::default();
        let manual = HashSet::new();
        let services = vec![service("adb-phone-auth123", ip, 40001)];
        state.learn_transports(&[device(serial, "device")], &services, &manual);

        let plans = state.plan_reconnects(
            &[device(serial, "unauthorized")],
            &services,
            &manual,
            Instant::now(),
            open_only(HashSet::from([40001])),
        );

        assert_eq!(plans, Vec::new());
    }

    #[test]
    fn multiple_independent_devices_produce_deterministically_sorted_plans() {
        let first_ip = test_ip();
        let second_ip = Ipv4Addr::new(192, 0, 2, 11);
        let mut state = WirelessRecoveryState::default();
        let manual = HashSet::new();
        let services = vec![
            service("adb-phone-zed", second_ip, 40002),
            service("adb-phone-alpha", first_ip, 40001),
        ];
        state.learn_transports(
            &[
                device(&format!("{first_ip}:5555"), "device"),
                device(&format!("{second_ip}:5555"), "device"),
            ],
            &services,
            &manual,
        );

        let plans = state.plan_reconnects(
            &[],
            &services,
            &manual,
            Instant::now(),
            open_only(HashSet::from([40001, 40002])),
        );

        assert_eq!(plans.len(), 2);
        assert_eq!(plans[0].identity, "adb-phone-alpha");
        assert_eq!(plans[1].identity, "adb-phone-zed");
    }

    #[test]
    fn stale_explicit_connecting_transport_is_replaced() {
        let ip = test_ip();
        let mut state = WirelessRecoveryState::default();
        let manual = HashSet::new();
        let stale = format!("{ip}:5555");
        let services = vec![service("adb-phone-abc123", ip, 40001)];
        state.learn_transports(&[device(&stale, "device")], &services, &manual);

        let plans = state.plan_reconnects(
            &[device(&stale, "connecting")],
            &services,
            &manual,
            Instant::now(),
            open_only(HashSet::from([40001])),
        );

        assert_eq!(plans.len(), 1);
        assert_eq!(plans[0].drop_serials, vec![stale]);

        let live = format!("{ip}:40001");
        assert!(
            state
                .plan_reconnects(
                    &[device(&live, "connecting")],
                    &services,
                    &manual,
                    Instant::now(),
                    open_only(HashSet::from([40001])),
                )
                .is_empty(),
            "an explicit transport already connecting to the live endpoint is left alone"
        );
    }
}
