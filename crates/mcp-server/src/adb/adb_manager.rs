//! ADB manager — wraps `adb_client` crate for device communication.
//!
//! Replaces the TypeScript `adbClient.ts` which used `@yume-chan/adb`.
//! `adb_client` is a pure-Rust ADB protocol implementation that communicates
//! with the local ADB server over TCP (port 5037), no external `adb` binary needed.

use adb_client::ADBDeviceExt;
use adb_client::server::ADBServer;
use adb_client::server_device::ADBServerDevice;
use parking_lot::Mutex;
use std::io::{Read, Write};
use std::net::{Ipv4Addr, SocketAddrV4, TcpStream};
use std::time::{Duration, Instant};

/// Production ADB server address — test builds always resolve the dead
/// `127.0.0.1:1` port instead, so this constant only exists without
/// `cfg(test)`/`test-util`.
#[cfg(not(any(test, feature = "test-util")))]
const ADB_ADDR: SocketAddrV4 = SocketAddrV4::new(Ipv4Addr::LOCALHOST, 5037);

/// Read timeout for each `host:pair:` stage. The first stage is the
/// request envelope (instant); the second waits for the phone's TLS
/// pairing handshake, which can take several seconds on a busy LAN.
const PAIR_STAGE_TIMEOUT: Duration = Duration::from_secs(30);

/// One service instance discovered by the ADB server's mDNS daemon
/// (`host:mdns:services`): `<name>\t<reg-type>\t<ip>:<port>` per line.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct MdnsService {
    /// Service instance name (e.g. `studio-a1b2c3d4e5` for our QR code,
    /// `adb-<serial>-<rand>` for `_adb-tls-connect` endpoints).
    pub name: String,
    /// Registration type, e.g. `_adb-tls-pairing._tcp` or
    /// `_adb-tls-connect._tcp`.
    pub reg_type: String,
    /// IPv4 address + port the service was discovered on.
    pub addr: SocketAddrV4,
}

/// Parse `host:mdns:services` output into [`MdnsService`]s. Lines are
/// `name\treg-type\tip:port`; anything else (IPv6 endpoints, stray blank
/// lines, unexpected formats) is logged and skipped — one malformed line
/// must not sink the whole listing.
fn parse_mdns_services(body: &str) -> Vec<MdnsService> {
    body.lines()
        .filter(|line| !line.trim().is_empty())
        .filter_map(|line| {
            let mut fields = line.split('\t');
            let (name, reg_type, addr) = (
                fields.next(),
                fields.next(),
                fields
                    .next()
                    .and_then(|a| a.trim().parse::<SocketAddrV4>().ok()),
            );
            if let (Some(name), Some(reg_type), Some(addr)) = (name, reg_type, addr) {
                Some(MdnsService {
                    name: name.to_string(),
                    reg_type: reg_type.to_string(),
                    addr,
                })
            } else {
                log::trace!("[MDNS] skipping unparseable service line: {line:?}");
                None
            }
        })
        .collect()
}

/// Suffix marking an mDNS auto-connected transport serial
/// (`adb-<id>._adb-tls-connect._tcp`).
const MDNS_CONNECT_SUFFIX: &str = "._adb-tls-connect._tcp";

/// Whether `serial` is an mDNS auto-connected wireless transport. Such
/// serials do not contain `ip:port`, but they are WiFi/TLS transports, not
/// USB — including conflict-renamed instances containing spaces.
pub(crate) fn is_mdns_connect_serial(serial: &str) -> bool {
    serial.ends_with(MDNS_CONNECT_SUFFIX)
}

/// Whether `serial` can be sent to the ADB server as a device selector.
///
/// Serials are opaque, length-prefixed protocol fields rather than shell
/// arguments. In addition to USB serials and `ip:port` endpoints, mDNS
/// auto-connect serials copy Bonjour instance names verbatim, including
/// conflict suffixes such as ` (2)` and any punctuation or non-ASCII text
/// the device name may carry. Control characters are the only unsafe
/// content: they can corrupt logs and line-oriented diagnostics, and cannot
/// appear in serials reported by `adb devices` anyway.
pub fn is_valid_serial(serial: &str) -> bool {
    !serial.is_empty() && !serial.chars().any(char::is_control)
}

/// The mDNS instance name embedded in an auto-connected wireless transport
/// serial, without the `_adb-tls-connect` registration-type suffix.
pub(crate) fn mdns_connect_instance(serial: &str) -> Option<&str> {
    serial.strip_suffix(MDNS_CONNECT_SUFFIX)
}

/// Parse the `host:devices-l` reply body into [`AdbDevice`]s.
///
/// Deliberately lenient — `adb_client`'s `DeviceLong` regex hard-fails the
/// whole listing on any line it cannot match (a `(no serial number)`
/// transport mid-handshake, or a `product:`/`model:` group missing
/// `device:`), which surfaced as `list_devices: Regex parsing error:
/// missing field` and emptied the session list. Here each line parses
/// independently; unparseable lines are logged and skipped.
fn parse_devices_long(body: &str) -> Vec<AdbDevice> {
    body.lines()
        .filter(|line| !line.trim().is_empty())
        .filter_map(|line| {
            let line = line.trim_end();
            parse_devices_long_line(line).or_else(|| {
                log::trace!("[ADB] devices-l: skipping unparseable line: {line:?}");
                None
            })
        })
        .collect()
}

/// The single-word connection states adb can print in `devices -l`
/// (`adb.cpp`'s `to_string(ConnectionState)`). `no permissions` is handled
/// separately because adb appends free-form udev guidance to it.
fn standard_device_state(word: &str) -> Option<&'static str> {
    match word {
        "device" => Some("device"),
        "unauthorized" => Some("unauthorized"),
        "offline" => Some("offline"),
        "bootloader" => Some("bootloader"),
        "host" => Some("host"),
        "recovery" => Some("recovery"),
        "rescue" => Some("rescue"),
        "sideload" => Some("sideload"),
        "authorizing" => Some("authorizing"),
        "connecting" => Some("connecting"),
        "detached" => Some("detached"),
        "any" => Some("any"),
        _ => None,
    }
}

/// Tokenize `line` into `(start_byte, end_byte, token)` triples using adb's
/// space/tab separators. Byte offsets let the parser reconstruct a serial
/// that itself contains spaces.
fn whitespace_tokens(line: &str) -> Vec<(usize, usize, &str)> {
    let mut tokens = Vec::new();
    let mut start = None;
    for (index, ch) in line.char_indices() {
        if ch.is_whitespace() {
            if let Some(token_start) = start.take() {
                tokens.push((token_start, index, &line[token_start..index]));
            }
        } else if start.is_none() {
            start = Some(index);
        }
    }
    if let Some(token_start) = start {
        tokens.push((token_start, line.len(), &line[token_start..]));
    }
    tokens
}

/// Locate the connection-state token scanning backwards. adb deliberately
/// puts `transport_id` last and the optional metadata after the state, so
/// the last state-shaped token is the real state even when the serial
/// contains spaces (mDNS conflict names such as `adb-x (2)._adb-tls…`).
/// Returns `(state_start, state_end, canonical_state)`.
fn locate_device_state(tokens: &[(usize, usize, &str)]) -> Option<(usize, usize, &'static str)> {
    for index in (0..tokens.len()).rev() {
        let (start, end, word) = tokens[index];
        if let Some(state) = standard_device_state(word) {
            return Some((start, end, state));
        }
        if word == "permissions" && index > 0 && tokens[index - 1].2 == "no" {
            return Some((tokens[index - 1].0, end, "no permissions"));
        }
    }
    None
}

/// Parse one `host:devices-l` line: `<serial> <state> [devpath]
/// [product:…] [model:…] [device:…] [transport_id:N]`. adb formats the
/// serial with `%-22s` — a minimum width, not a delimiter — and wireless
/// mDNS serials can themselves contain spaces. The serial/state boundary is
/// therefore found by scanning backwards for adb's closed set of states,
/// never by splitting at the first whitespace.
fn parse_devices_long_line(line: &str) -> Option<AdbDevice> {
    // Normalize tabs (the fake test server emits them) so tokenization sees
    // one separator shape. Offsets remain valid because the replacement is
    // one byte for one byte.
    let line = line.trim().replace('\t', " ");
    let line = line.trim();
    if line.is_empty() || line.starts_with('*') {
        return None;
    }
    // `(no serial number)` — a transport still inside its TLS/mDNS
    // handshake. It has no usable serial (and `adb -s` cannot target it),
    // so it is skipped rather than surfaced as an untargetable session.
    if line.starts_with("(no serial number)") {
        return None;
    }
    let tokens = whitespace_tokens(line);
    let (state_start, state_end, state) = locate_device_state(&tokens)?;
    let serial = line[..state_start].trim_end();
    if serial.is_empty() {
        return None;
    }
    let mut cursor = line[state_end..].trim_start();

    let mut product = None;
    let mut model = None;
    let mut device = None;
    while !cursor.is_empty() {
        if let Some(value) = cursor.strip_prefix("product:") {
            let (v, next) = take_field_value(value, &[" model:", " device:", " transport_id:"]);
            product = Some(v);
            cursor = next;
        } else if let Some(value) = cursor.strip_prefix("model:") {
            let (v, next) = take_field_value(value, &[" device:", " transport_id:"]);
            model = Some(v);
            cursor = next;
        } else if let Some(value) = cursor.strip_prefix("device:") {
            let (v, next) = take_field_value(value, &[" transport_id:"]);
            device = Some(v);
            cursor = next;
        } else {
            // Devpath or unknown token — skip to the next whitespace run.
            match cursor.find(char::is_whitespace) {
                Some(i) => cursor = &cursor[i..],
                None => break,
            }
        }
        cursor = cursor.trim_start();
    }

    Some(AdbDevice {
        serial: serial.to_string(),
        state: state.to_string(),
        product: product.and_then(reported),
        model: model.and_then(reported),
        device: device.and_then(reported),
    })
}

/// Split a `key:value` field's value from the remainder of the line: the
/// value runs until the earliest `marker` (each carries its leading space)
/// or end of input. The returned cursor starts at the marker so the next
/// `key:` prefix is still recognizable.
fn take_field_value<'a>(value: &'a str, markers: &[&str]) -> (String, &'a str) {
    let end = markers
        .iter()
        .filter_map(|m| value.find(m))
        .min()
        .unwrap_or(value.len());
    (value[..end].trim().to_string(), &value[end..])
}

/// `Some(ip)` when `serial` is an explicit `IPv4:port` adb endpoint — the
/// serial adb assigns to `adb connect ip:port`. mDNS serials
/// (`adb-…​._adb-tls-connect._tcp`) and USB/emulator serials return `None`.
pub(crate) fn explicit_endpoint_ip(serial: &str) -> Option<Ipv4Addr> {
    let (host, port) = serial.rsplit_once(':')?;
    if port.parse::<u16>().is_err() {
        return None;
    }
    host.parse::<Ipv4Addr>().ok()
}

/// Whether an mDNS instance `name` (the daemon may append `.local` or a
/// trailing dot) refers to `instance`.
fn mdns_name_matches(name: &str, instance: &str) -> bool {
    name == instance
        || name
            .trim_end_matches('.')
            .trim_end_matches(".local")
            .trim_end_matches('.')
            == instance
}

/// Whether the instance carries Bonjour's conflict-renaming suffix
/// (`name (2)`). Only used as a tie-breaker; reachability decides first.
pub(crate) fn has_mdns_conflict_suffix(instance: &str) -> bool {
    let Some(without_paren) = instance.strip_suffix(')') else {
        return false;
    };
    let Some((_, number)) = without_paren.rsplit_once(" (") else {
        return false;
    };
    !number.is_empty() && number.chars().all(|ch| ch.is_ascii_digit())
}

/// Resolve the advertised endpoint for an `_adb-tls-connect` transport
/// serial. The serial preserves Bonjour conflict suffixes verbatim, so the
/// instance lookup must never strip or normalize them away.
pub(crate) fn mdns_connect_endpoint(
    services: &[MdnsService],
    serial: &str,
) -> Option<SocketAddrV4> {
    let instance = mdns_connect_instance(serial)?;
    services
        .iter()
        .find(|service| {
            service.reg_type.contains("_adb-tls-connect")
                && mdns_name_matches(&service.name, instance)
        })
        .map(|service| service.addr)
}

/// Whether a TCP connect to the advertised mDNS endpoint succeeds. A stale
/// Bonjour record can survive for minutes after wireless debugging moved to
/// another port; the open endpoint is the only one adb can re-establish.
pub(crate) fn tcp_endpoint_open(addr: SocketAddrV4) -> bool {
    TcpStream::connect_timeout(&std::net::SocketAddr::V4(addr), Duration::from_millis(150)).is_ok()
}

/// One resolved `_adb-tls-connect` transport considered by the cleanup
/// planner.
struct MdnsTransport<'a> {
    /// Transport serial exactly as adb reports it.
    serial: &'a str,
    /// mDNS instance name without the registration-type suffix.
    instance: &'a str,
    /// Advertised IPv4 endpoint.
    addr: SocketAddrV4,
    /// Whether adb completed the transport handshake.
    online: bool,
}

/// Plan which duplicate mDNS transports to disconnect.
///
/// The same phone can be visible through several `_adb-tls-connect`
/// instances after wireless debugging changes port and Bonjour conflict
/// resolution appends `" (2)"`. Instances advertised at the same IPv4
/// address are necessarily on the same host. An online explicit `ip:port`
/// transport remains the preferred path (the wizard deliberately created
/// it). Otherwise, when several mDNS transports are online, the cleanup
/// keeps the currently reachable advertisement and drops the others. When
/// reachability cannot be established for any candidate, the planner is
/// deliberately conservative and leaves every transport untouched.
fn plan_mdns_duplicate_disconnects(
    devices: &[AdbDevice],
    services: &[MdnsService],
    endpoint_open: impl Fn(SocketAddrV4) -> bool,
) -> Vec<String> {
    let explicit_ips: std::collections::HashSet<Ipv4Addr> = devices
        .iter()
        .filter(|device| device.state == "device")
        .filter_map(|device| explicit_endpoint_ip(&device.serial))
        .collect();

    let mut dropped = Vec::new();
    let mut transports = Vec::new();
    for device in devices {
        let Some(instance) = device.serial.strip_suffix(MDNS_CONNECT_SUFFIX) else {
            continue;
        };
        let Some(service) = services.iter().find(|service| {
            service.reg_type.contains("_adb-tls-connect")
                && mdns_name_matches(&service.name, instance)
        }) else {
            continue;
        };
        if explicit_ips.contains(service.addr.ip()) {
            dropped.push(device.serial.clone());
            continue;
        }
        let online = device.state == "device";
        transports.push(MdnsTransport {
            serial: &device.serial,
            instance,
            addr: service.addr,
            online,
        });
    }

    let mut by_ip: std::collections::BTreeMap<Ipv4Addr, Vec<&MdnsTransport<'_>>> =
        std::collections::BTreeMap::new();
    for transport in &transports {
        by_ip
            .entry(*transport.addr.ip())
            .or_default()
            .push(transport);
    }
    for group in by_ip.values() {
        let online: Vec<_> = group.iter().filter(|transport| transport.online).collect();
        if online.len() < 2 {
            continue;
        }
        // Probing opens a short TCP connection, so do it only after the
        // group is known to contain duplicate online candidates.
        let reachable: Vec<_> = online
            .iter()
            .filter(|transport| endpoint_open(transport.addr))
            .copied()
            .collect();
        if reachable.is_empty() {
            continue;
        }
        let canonical = reachable
            .iter()
            .min_by(|left, right| {
                has_mdns_conflict_suffix(left.instance)
                    .cmp(&has_mdns_conflict_suffix(right.instance))
                    .then_with(|| left.serial.cmp(right.serial))
            })
            .copied()
            .expect("reachable is non-empty after the empty check");
        for transport in online {
            if transport.serial != canonical.serial {
                dropped.push(transport.serial.to_string());
            }
        }
    }
    dropped.sort();
    dropped.dedup();
    dropped
}

/// Whether `instance` is the mDNS connect instance of the device whose
/// pair-reply guid is `guid` — exact match, or the same instance carrying
/// Bonjour's conflict-renaming suffix (`adb-x (2)`). A bare
/// `starts_with` would false-positive on guid prefixes (`adb-abc` vs
/// `adb-abcdef`), so the suffix must match the conflict shape exactly.
fn is_guid_connect_instance(instance: &str, guid: &str) -> bool {
    if mdns_name_matches(instance, guid) {
        return true;
    }
    let Some(rest) = instance.strip_prefix(guid) else {
        return false;
    };
    has_mdns_conflict_suffix(instance) && rest.starts_with(" (")
}

/// Choose the `_adb-tls-connect` endpoint to auto-connect after pairing
/// with the device at `preferred_ip`.
///
/// Hard rules, in order:
///
/// 1. **Never leave the paired host.** Only advertisements on
///    `preferred_ip` are eligible — an open wireless-debugging endpoint
///    elsewhere on the LAN is somebody else's device, and connecting to
///    it silently would be a security/UX misfire. No eligible candidate
///    means "no suggestion" — the wizard falls back to manual entry.
/// 2. **A single eligible candidate wins unprobed** — there is nothing
///    to disambiguate, and a probe would only add failure modes.
/// 3. **Duplicates are probed.** Wireless debugging re-registers its
///    connect service on a new port while the stale record takes minutes
///    to expire, so several same-host candidates usually mean exactly
///    one is alive. Probing opens a short TCP connection per candidate —
///    cheap, and the only ground truth available. When every probe fails
///    the result is inconclusive (a congested LAN can drop 150ms
///    connects), so all candidates stay in the ranking rather than
///    giving up on auto-connect entirely.
///
/// Survivors are ranked by, in descending precedence: identity with the
/// just-paired device (`guid` from the pair reply matches the connect
/// instance name — the strongest signal adb provides), registration
/// freshness (first seen after the pair completed beats anything older —
/// the live registration is always re-published post-pair), canonicity
/// (no conflict suffix), and finally the lowest port for determinism.
pub(crate) fn choose_connect_endpoint(
    services: &[MdnsService],
    first_seen: &std::collections::HashMap<SocketAddrV4, Instant>,
    preferred_ip: Ipv4Addr,
    guid: Option<&str>,
    paired_at: Instant,
    endpoint_open: impl Fn(SocketAddrV4) -> bool,
) -> Option<SocketAddrV4> {
    let eligible: Vec<&MdnsService> = services
        .iter()
        .filter(|s| s.reg_type.contains("_adb-tls-connect"))
        .filter(|s| *s.addr.ip() == preferred_ip)
        .collect();
    if eligible.len() <= 1 {
        return eligible.first().map(|s| s.addr);
    }
    let reachable: Vec<&MdnsService> = eligible
        .iter()
        .copied()
        .filter(|s| endpoint_open(s.addr))
        .collect();
    let pool: &[&MdnsService] = if reachable.is_empty() {
        &eligible
    } else {
        &reachable
    };
    pool.iter()
        .max_by_key(|s| {
            let identity = guid.is_some_and(|g| is_guid_connect_instance(&s.name, g));
            let fresh = first_seen
                .get(&s.addr)
                .is_some_and(|seen| *seen >= paired_at);
            let canonical = !has_mdns_conflict_suffix(&s.name);
            // `max_by_key` picks the greatest key; bools order false < true,
            // and `Reverse` makes the lowest port the deterministic winner.
            (identity, fresh, canonical, std::cmp::Reverse(s.addr.port()))
        })
        .map(|s| s.addr)
}

/// Classification of a failed `host:pair` exchange, driving the wizard's
/// recovery action: retry silently with a re-scanned endpoint, restart
/// the adb server, or surface a typed user-facing message.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum PairFailure {
    /// The phone reports `Wrong password or connection was dropped` —
    /// either a mistyped pairing code or an endpoint that died
    /// mid-handshake (the pairing dialog was reopened on the phone,
    /// minting a new port, after the address was auto-filled).
    WrongPasswordOrDropped,
    /// The endpoint never accepted the pairing connection — a stale
    /// advertisement, or the phone left the network. Re-scanning for the
    /// fresh advertisement is the correct repair; restarting the adb
    /// server fixes nothing.
    EndpointUnreachable,
    /// The local adb server or its pairing stack failed — a server
    /// restart is the plausible repair.
    ServerFault,
    /// No recognized marker — report verbatim.
    Unknown,
}

/// Classify a `host:pair` failure string (the adb server's reply body or
/// a client-side wire error) into a [`PairFailure`]. Matching is
/// case-insensitive on the exact phrases adb uses (AOSP `adb_wifi.cpp` /
/// `pairing_client.cpp`): `Wrong password or connection was dropped`,
/// `unable to start pairing client` (the server-side client could not
/// establish the connection — in practice an endpoint problem) and the
/// OS-level endpoint errors embedded in replies.
pub(crate) fn classify_pair_failure(error: &str) -> PairFailure {
    let lower = error.to_lowercase();
    if lower.contains("wrong password or connection was dropped")
        || lower.contains("incorrect pairing code")
    {
        PairFailure::WrongPasswordOrDropped
    } else if lower.contains("unable to create pairing client")
        || lower.contains("adb server unreachable")
    {
        PairFailure::ServerFault
    } else if lower.contains("unable to start pairing client")
        || lower.contains("no route to host")
        || lower.contains("connection refused")
        || lower.contains("unable to connect")
        || lower.contains("cannot connect")
        || lower.contains("timed out")
        || lower.contains("host is down")
        || lower.contains("network is unreachable")
    {
        PairFailure::EndpointUnreachable
    } else {
        PairFailure::Unknown
    }
}

/// Extract the device guid from a successful pair reply.
///
/// The reply reads `Successfully paired to 192.168.1.2:37357
/// [guid=adb-24121FDH20001N-zoXAul]`; the guid is the device's
/// `_adb-tls-connect` mDNS instance name, which makes it the strongest
/// identity signal when ranking connect endpoints.
pub(crate) fn parse_pair_guid(message: &str) -> Option<&str> {
    let start = message.rfind("[guid=")? + "[guid=".len();
    let end = message[start..].find(']')? + start;
    let guid = &message[start..end];
    if guid.is_empty() { None } else { Some(guid) }
}

/// One framed reply from the ADB smart-socket protocol: a 4-byte status
/// (`OKAY`/`FAIL`) followed — for `FAIL`, and for `OKAY` when the command
/// carries a body — by a 4-hex-char length and payload.
#[derive(Debug)]
struct WireReply {
    /// `true` when the status word was `OKAY`.
    ok: bool,
    /// Body bytes (error text on `FAIL`, data on `OKAY`).
    body: Vec<u8>,
}

/// Whether an `OKAY` reply frame carries a length-prefixed body — a
/// property of the command's contract, not of the reply itself.
#[derive(Clone, Copy)]
enum OkayBody {
    /// `OKAY` is followed by `{4 hex len}{body}` (most `host:*` queries).
    WithBody,
    /// `OKAY` is bare — the command's result arrives in a later frame
    /// (`host:pair:`'s request envelope works this way).
    Bare,
}

/// Open a TCP connection to the ADB server and send a framed request
/// (`{4 hex len}{command}`). Returns the stream ready for reading replies.
fn wire_send(command: &str, connect_timeout: Duration) -> std::io::Result<TcpStream> {
    wire_send_to(adb_server_addr(), command, connect_timeout)
}

/// [`wire_send`] against an explicit server address — callers whose
/// address is not [`adb_server_addr`] (the device watcher has its own
/// test override) go through here.
fn wire_send_to(
    addr: SocketAddrV4,
    command: &str,
    connect_timeout: Duration,
) -> std::io::Result<TcpStream> {
    let start = Instant::now();
    let mut stream = TcpStream::connect_timeout(&std::net::SocketAddr::V4(addr), connect_timeout)?;
    stream.set_nodelay(true)?;
    let framed = format!("{:04X}{command}", command.len());
    stream.write_all(framed.as_bytes())?;
    log::trace!(
        "[NET] → {} ({} bytes, connect+write {:?})",
        net_brief(command),
        framed.len(),
        start.elapsed()
    );
    Ok(stream)
}

/// Read one status frame plus an optional length-prefixed body.
///
/// A `FAIL` status is always followed by `{4 hex len}{error text}`. An
/// `OKAY` status carries a body only when the command returns data —
/// `okay_body` must match the command's contract (most `host:*` queries
/// use [`OkayBody::WithBody`]; `host:pair:`'s request envelope uses
/// [`OkayBody::Bare`], because an OKAY there is bare and the pairing
/// result arrives in a second frame).
fn wire_read_frame(
    stream: &mut TcpStream,
    okay_body: OkayBody,
    read_timeout: Duration,
) -> std::io::Result<WireReply> {
    stream.set_read_timeout(Some(read_timeout))?;
    let mut status = [0u8; 4];
    stream.read_exact(&mut status)?;
    let ok = match &status {
        b"OKAY" => true,
        b"FAIL" => false,
        other => {
            let text = String::from_utf8_lossy(other);
            return Err(std::io::Error::new(
                std::io::ErrorKind::InvalidData,
                format!("unexpected ADB status word: {other:?} ({text:?})"),
            ));
        }
    };
    if ok && matches!(okay_body, OkayBody::Bare) {
        log::trace!("[NET] ← OKAY (status only)");
        return Ok(WireReply {
            ok,
            body: Vec::new(),
        });
    }
    // `FAIL` always has a length-prefixed body; `OKAY` only when
    // `okay_body` requested it.
    let mut len_buf = [0u8; 4];
    stream.read_exact(&mut len_buf)?;
    let len_str = std::str::from_utf8(&len_buf).map_err(|e| {
        std::io::Error::new(
            std::io::ErrorKind::InvalidData,
            format!("non-UTF8 length prefix {len_buf:?}: {e}"),
        )
    })?;
    // The 4-hex-char prefix caps bodies at `ffff` (65535 bytes) — always
    // safe to allocate as-is.
    let len = usize::from_str_radix(len_str, 16).map_err(|e| {
        std::io::Error::new(
            std::io::ErrorKind::InvalidData,
            format!("non-hex length prefix {len_str:?}: {e}"),
        )
    })?;
    let mut body = vec![0u8; len];
    stream.read_exact(&mut body)?;
    log::trace!(
        "[NET] ← {} {} bytes: {}",
        if ok { "OKAY" } else { "FAIL" },
        len,
        net_brief(&String::from_utf8_lossy(&body))
    );
    Ok(WireReply { ok, body })
}

/// Read the *result* frame of `host:pair:` — asymmetric on the wire:
/// a successful pairing arrives as a bare `{4 hex len}{body}` with NO
/// status word, while a failed one is `FAIL` + `{4 hex len}{body}`
/// (captured live: `OKAY0045Successfully paired…` vs
/// `OKAYFAIL0027Failed: …`). `OKAY`+len+body is accepted too in case a
/// server version reports success with an explicit status word.
fn wire_read_pair_result_frame(
    stream: &mut TcpStream,
    read_timeout: Duration,
) -> std::io::Result<WireReply> {
    stream.set_read_timeout(Some(read_timeout))?;
    let mut word = [0u8; 4];
    stream.read_exact(&mut word)?;
    let mut len_buf = word;
    let ok = match &word {
        b"OKAY" => {
            stream.read_exact(&mut len_buf)?;
            true
        }
        b"FAIL" => {
            stream.read_exact(&mut len_buf)?;
            false
        }
        _ => true,
    };
    let len_str = std::str::from_utf8(&len_buf).map_err(|e| {
        std::io::Error::new(
            std::io::ErrorKind::InvalidData,
            format!("non-UTF8 pair result prefix {len_buf:?}: {e}"),
        )
    })?;
    let len = usize::from_str_radix(len_str, 16).map_err(|e| {
        std::io::Error::new(
            std::io::ErrorKind::InvalidData,
            format!("unexpected pair result word {word:?} ({len_str:?}): {e}"),
        )
    })?;
    let mut body = vec![0u8; len];
    stream.read_exact(&mut body)?;
    log::trace!(
        "[NET] ← pair result {} {} bytes: {}",
        if ok { "OKAY" } else { "FAIL" },
        len,
        net_brief(&String::from_utf8_lossy(&body))
    );
    Ok(WireReply { ok, body })
}

/// Read one length-prefixed data frame (`{4 hex chars}{body}`) carrying no
/// status word — the frame shape `host:track-devices` streams after its
/// initial `OKAY` acknowledgement.
fn wire_read_data_frame(
    stream: &mut TcpStream,
    read_timeout: Duration,
) -> std::io::Result<Vec<u8>> {
    stream.set_read_timeout(Some(read_timeout))?;
    let mut len_buf = [0u8; 4];
    stream.read_exact(&mut len_buf)?;
    let len_str = std::str::from_utf8(&len_buf).map_err(|e| {
        std::io::Error::new(
            std::io::ErrorKind::InvalidData,
            format!("non-UTF8 length prefix {len_buf:?}: {e}"),
        )
    })?;
    // The 4-hex-char prefix caps bodies at `ffff` (65535 bytes) — always
    // safe to allocate as-is.
    let len = usize::from_str_radix(len_str, 16).map_err(|e| {
        std::io::Error::new(
            std::io::ErrorKind::InvalidData,
            format!("non-hex length prefix {len_str:?}: {e}"),
        )
    })?;
    let mut body = vec![0u8; len];
    stream.read_exact(&mut body)?;
    Ok(body)
}

/// Test-only hook consulted by [`AdbManager::new`]: `Some((skip, action))`
/// lets `skip` constructions succeed before `action` applies once, then the
/// hook disarms itself. `AdbManager::new` is infallible in production, so the
/// `Err` arms at every call site are unreachable without this seam.
///
/// Tests must arm the hook immediately before the call they want to fail and
/// must hold `testutil::fake_adb_lock` (i.e. own a `FakeAdb` or the guard
/// directly) so no concurrent `new()` can consume the hook.
#[cfg(test)]
#[derive(Clone, Copy)]
enum NewHook {
    /// Return `Err` from `new()`.
    Fail,
    /// Panic inside `new()` (exercises `spawn_blocking` join-error paths).
    Panic,
}

#[cfg(test)]
static ADB_NEW_HOOK: parking_lot::Mutex<Option<(usize, NewHook)>> = parking_lot::Mutex::new(None);

#[cfg(test)]
fn injected_new_panic() -> ! {
    panic!("test-injected AdbManager::new panic");
}

#[cfg(test)]
fn arm_new_hook(skip: usize, hook: NewHook) {
    *ADB_NEW_HOOK.lock() = Some((skip, hook));
}

/// Let the next [`AdbManager::new`] call fail.
#[cfg(test)]
pub(crate) fn adb_new_fail_next() {
    arm_new_hook(0, NewHook::Fail);
}

/// Let `skip` [`AdbManager::new`] calls succeed, then fail the next one.
#[cfg(test)]
pub(crate) fn adb_new_fail_after(skip: usize) {
    arm_new_hook(skip, NewHook::Fail);
}

/// Let `skip` [`AdbManager::new`] calls succeed, then panic on the next one.
#[cfg(test)]
pub(crate) fn adb_new_panic_after(skip: usize) {
    arm_new_hook(skip, NewHook::Panic);
}

/// Disarm the [`AdbManager::new`] hook (test cleanup after a panicking path).
#[cfg(test)]
pub(crate) fn adb_new_hook_clear() {
    *ADB_NEW_HOOK.lock() = None;
}

/// Test-only override for [`AdbManager::shell`]'s return value: when armed,
/// the next `shell()` call *for the same device serial* returns it verbatim.
/// `AdbResult::ok` never carries an error in production, so results like
/// `success: true` + `error: Some` (surfaced by tools as a `warning`) are
/// unreachable without this seam. The `usize` is a skip count: `skip`
/// matching shell calls pass through to the real implementation before the
/// override fires once, then disarms. The serial key keeps a concurrently
/// running test from consuming an override armed by another test.
#[cfg(test)]
static SHELL_RESULT_OVERRIDE: parking_lot::Mutex<Option<(usize, String, AdbResult)>> =
    parking_lot::Mutex::new(None);

/// Arm the [`AdbManager::shell`] result override for the next `shell()` call
/// on `serial`.
#[cfg(test)]
pub(crate) fn adb_shell_result_next(serial: &str, result: AdbResult) {
    adb_shell_result_after(serial, 0, result);
}

/// Arm the [`AdbManager::shell`] result override so it fires on the
/// `skip + 1`-th `shell()` call on `serial` (earlier calls for that serial
/// hit the real implementation).
#[cfg(test)]
pub(crate) fn adb_shell_result_after(serial: &str, skip: usize, result: AdbResult) {
    *SHELL_RESULT_OVERRIDE.lock() = Some((skip, serial.to_string(), result));
}

/// Test-only: panic inside the next [`AdbManager::shell`] call. Tools that
/// build their `UiAutomatorBridge`/`AdbManager` *outside* a `spawn_blocking`
/// closure cannot reach [`adb_new_panic_after`] inside it — this seam panics
/// on the first shell call the blocking closure makes instead, exercising
/// the same `JoinError` arms.
#[cfg(test)]
static SHELL_PANIC_NEXT: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

/// Arm the [`AdbManager::shell`] panic for the next call.
#[cfg(test)]
pub(crate) fn adb_shell_panic_next() {
    SHELL_PANIC_NEXT.store(true, std::sync::atomic::Ordering::SeqCst);
}

/// Disarm the [`AdbManager::shell`] panic (test cleanup).
#[cfg(test)]
pub(crate) fn adb_shell_panic_clear() {
    SHELL_PANIC_NEXT.store(false, std::sync::atomic::Ordering::SeqCst);
}

/// Test-only override for [`AdbManager::pull`]'s return value: when armed, the
/// next `pull()` call *for the same device serial* returns it verbatim
/// *before* `File::create` runs, so a `success: true` result leaves no local
/// file for the caller to read. This exercises error arms (e.g. `fs::read`
/// failure, `error: None` fallbacks) that the real pull path cannot reach.
/// The serial key keeps a concurrently running test from consuming an
/// override armed by another test.
#[cfg(test)]
static PULL_RESULT_OVERRIDE: parking_lot::Mutex<Option<(String, AdbResult)>> =
    parking_lot::Mutex::new(None);

/// Arm the [`AdbManager::pull`] result override for the next `pull()` call on
/// `serial`.
#[cfg(test)]
pub(crate) fn adb_pull_result_next(serial: &str, result: AdbResult) {
    *PULL_RESULT_OVERRIDE.lock() = Some((serial.to_string(), result));
}

/// Resolve the ADB server address.
///
/// Resolution order:
/// 1. Test override installed by `testutil::FakeAdb` (cfg test / `test-util`).
/// 2. `ANDROID_MCP_ADB_PORT` env var — lets users point at an adb server on a
///    non-standard port (equivalent to `adb -P <port>`).
/// 3. Default `127.0.0.1:5037` — except in test builds, where the default is
///    a dead port: a stray call that escaped `FakeAdb` isolation must fail
///    fast instead of reaching a real adb server on the developer's machine
///    (and hanging on real device I/O). Same convention as
///    `diagnostics::device_watcher_adb_addr`.
fn adb_server_addr() -> SocketAddrV4 {
    #[cfg(any(test, feature = "test-util"))]
    if let Some(addr) = crate::testutil::adb_addr_override() {
        return addr;
    }
    if let Ok(port) = std::env::var("ANDROID_MCP_ADB_PORT")
        && let Ok(port) = port.parse::<u16>()
        && port != 0
    {
        return SocketAddrV4::new(Ipv4Addr::LOCALHOST, port);
    }
    // `#[cfg]`-split blocks (not `cfg!`): the dead arm never compiles, so
    // instrumented builds can't leave an uncoverable `ADB_ADDR` line.
    #[cfg(any(test, feature = "test-util"))]
    {
        SocketAddrV4::new(Ipv4Addr::LOCALHOST, 1)
    }
    #[cfg(not(any(test, feature = "test-util")))]
    {
        ADB_ADDR
    }
}

/// Resolve the `adb` binary path.
///
/// GUI apps on macOS inherit a minimal launchd `PATH`
/// (`/usr/bin:/bin:/usr/sbin:/sbin`), so `adb` under
/// `~/Library/Android/sdk/platform-tools` is invisible to both `which`
/// and `Command::new("adb")` — the SDK fallback is what lets `adb
/// start-server` and direct `adb` invocations (`emu avd name`,
/// `emu kill`, …) work when the app is launched from Finder or Dock.
///
/// Order: `adb` on `PATH` first (respects an explicit user setup), then
/// `<sdk-root>/platform-tools/adb` for each SDK root candidate.
///
/// Returns `None` when no adb binary exists anywhere.
pub(crate) fn adb_binary_path() -> Option<std::path::PathBuf> {
    if let Ok(path) = which::which("adb") {
        return Some(path);
    }
    let sdk = crate::emulator::sdk_root()?;
    #[cfg(windows)]
    let exe = "adb.exe";
    #[cfg(not(windows))]
    let exe = "adb";
    let candidate = sdk.join("platform-tools").join(exe);
    candidate.is_file().then_some(candidate)
}

/// `adb_path` argument for [`ADBServer::new_from_path`].
///
/// `adb_client`'s `ADBServer::connect` starts `adb start-server` only when
/// connecting to a loopback server fails. Test builds point at a
/// guaranteed-missing binary so that fallback fails instantly and tests stay
/// fast and offline; production resolves the real binary — `adb` on `PATH`,
/// else the SDK `platform-tools` copy — so a stopped server can be started
/// automatically without leaking the launch failure into normal polls.
pub(crate) fn adb_server_adb_path() -> Option<String> {
    #[cfg(test)]
    let path = Some(
        std::env::temp_dir()
            .join("android-ui-mcp-no-such-adb-binary")
            .to_string_lossy()
            .into_owned(),
    );
    #[cfg(not(test))]
    let path = adb_binary_path().map(|p| p.to_string_lossy().into_owned());
    path
}

/// Error message for a failed `start_server` reachability probe. The spawn
/// error is only present when launching `adb start-server` itself failed —
/// the probe can also fail after a clean spawn (or when another manager's
/// server never came up), which falls back to the generic hint.
fn start_server_failure_message(start_error: Option<adb_client::RustADBError>) -> String {
    start_error.map_or_else(
        || "ADB server failed to start — check ANDROID_HOME and adb binary".to_string(),
        |error| format!("ADB server failed to start: {error}"),
    )
}

/// Last reported ADB-server reachability — the 10 s health poll calls
/// `get_adb_info` constantly, so the version is only logged on state
/// transitions instead of every tick.
enum AdbVersionLog {
    Unknown,
    Up(String),
    Down,
}

static ADB_VERSION_LOG: std::sync::LazyLock<Mutex<AdbVersionLog>> =
    std::sync::LazyLock::new(|| Mutex::new(AdbVersionLog::Unknown));

/// A device known to the ADB server.
#[derive(Clone, Debug)]
pub struct AdbDevice {
    /// Device serial reported by the ADB server.
    pub serial: String,
    /// Connection state ("device", "offline", "unauthorized", ...).
    pub state: String,
    /// Product name, when reported by the device.
    pub product: Option<String>,
    /// Model name, when reported by the device.
    pub model: Option<String>,
    /// Device codename, when reported by the device.
    pub device: Option<String>,
}

/// Standard result envelope returned by most ADB methods.
#[derive(Clone, Debug)]
pub struct AdbResult {
    /// Whether the operation succeeded.
    pub success: bool,
    /// Captured stdout on success.
    pub output: Option<String>,
    /// Error message on failure.
    pub error: Option<String>,
}

impl AdbResult {
    /// Construct a successful result with captured output.
    pub fn ok(output: impl Into<String>) -> Self {
        Self {
            success: true,
            output: Some(output.into()),
            error: None,
        }
    }

    /// Construct a failed result carrying an error message.
    pub fn err(msg: impl Into<String>) -> Self {
        Self {
            success: false,
            output: None,
            error: Some(msg.into()),
        }
    }
}

/// Take ownership of valid UTF-8 output without copying; only invalid
/// sequences pay for a lossy re-encode.
fn bytes_to_string(output: Vec<u8>) -> String {
    String::from_utf8(output).unwrap_or_else(|e| String::from_utf8_lossy(e.as_bytes()).into_owned())
}

/// Clip a value for `[NET]` wire-traffic logs — shell commands can run to
/// hundreds of chars (the scrcpy server spawn line is ~300). Char-boundary
/// safe.
fn net_brief(s: &str) -> String {
    match s.char_indices().nth(80) {
        Some((i, _)) => format!("{}…", &s[..i]),
        None => s.to_string(),
    }
}

/// Display form of an optional device serial for `[NET]` logs.
fn net_serial(serial: Option<&str>) -> &str {
    serial.unwrap_or("auto")
}

/// `Some` when `adb devices -l` actually reported the field — adb_client
/// fills absent values with the sentinel "Unk", so metadata-less devices
/// (offline, booting) must map to `None` for label fallback to kick in.
fn reported(s: String) -> Option<String> {
    if s.is_empty() || s == "Unk" {
        None
    } else {
        Some(s)
    }
}

/// ADB manager — connection to the local ADB server.
pub struct AdbManager {
    server: Mutex<ADBServer>,
}

impl std::fmt::Debug for AdbManager {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("AdbManager").finish_non_exhaustive()
    }
}

impl AdbManager {
    /// Connect to the local ADB server on 127.0.0.1:5037.
    ///
    /// # Errors
    ///
    /// Currently never fails � ADBServer construction is infallible; the
    /// `Result` is kept for API symmetry.
    pub fn new() -> Result<Self, String> {
        #[cfg(test)]
        {
            // Confine the guard to this block so it drops before the action
            // runs (significant_drop_tightening).
            let pending = {
                let mut hook = ADB_NEW_HOOK.lock();
                match *hook {
                    Some((0, action)) => {
                        *hook = None;
                        Some(action)
                    }
                    Some((skip, action)) => {
                        *hook = Some((skip - 1, action));
                        None
                    }
                    None => None,
                }
            };
            if let Some(action) = pending {
                match action {
                    NewHook::Fail => {
                        return Err("test-injected AdbManager::new failure".to_string());
                    }
                    NewHook::Panic => injected_new_panic(),
                }
            }
        }
        // `adb_client`'s `ADBServer::connect` runs `adb start-server` (a real
        // subprocess) when the loopback server is not already listening.
        // `adb_server_adb_path` keeps that fallback fast and offline in tests
        // while production resolves the real binary (PATH, then SDK
        // platform-tools).
        let server = ADBServer::new_from_path(adb_server_addr(), adb_server_adb_path());
        Ok(Self {
            server: Mutex::new(server),
        })
    }

    /// Detect whether the ADB server is running and return its version.
    /// Returns `(installed, version_string, path)` where `path` is always
    /// `None` (the pure-Rust `adb_client` crate talks to the ADB server
    /// over TCP; there is no external `adb` binary path).
    pub fn get_adb_info(&self) -> (bool, Option<String>, Option<String>) {
        let mut server = self.server.lock();
        match server.version() {
            Ok(v) => {
                let version = format!("{v}");
                let mut state = ADB_VERSION_LOG.lock();
                if !matches!(&*state, AdbVersionLog::Up(s) if *s == version) {
                    log::info!("[ADB] server version: {version}");
                    *state = AdbVersionLog::Up(version.clone());
                }
                drop(state);
                (true, Some(version), None)
            }
            Err(e) => {
                let mut state = ADB_VERSION_LOG.lock();
                if matches!(&*state, AdbVersionLog::Down) {
                    log::trace!("[ADB] get_adb_info: version() still failing: {e}");
                } else {
                    log::warn!("[ADB] get_adb_info: version() failed: {e}");
                    *state = AdbVersionLog::Down;
                }
                drop(state);
                (false, None, None)
            }
        }
    }

    /// List all connected devices with extended metadata.
    ///
    /// Implemented on the raw smart-socket protocol (`host:devices-l`)
    /// instead of `adb_client`'s `devices_long`, whose `DeviceLong` regex
    /// hard-fails the whole listing on transitional lines (a
    /// `(no serial number)` transport mid-handshake, or a
    /// `product:`/`model:` group missing `device:`) — that used to surface
    /// as `list_devices: Regex parsing error: missing field` and empty the
    /// session list. `parse_devices_long` skips only the offending
    /// lines.
    ///
    /// # Errors
    ///
    /// Returns `Err` if the ADB server device-list query fails.
    pub fn list_devices(&self) -> Result<Vec<AdbDevice>, String> {
        let start = Instant::now();
        let mut stream = wire_send("host:devices-l", Duration::from_secs(5))
            .map_err(|e| format!("list_devices: ADB server unreachable: {e}"))?;
        let reply = wire_read_frame(&mut stream, OkayBody::WithBody, Duration::from_secs(5))
            .map_err(|e| format!("list_devices: {e}"))?;
        if !reply.ok {
            return Err(format!(
                "list_devices: {}",
                bytes_to_string(reply.body).trim_end()
            ));
        }
        let devices = parse_devices_long(&bytes_to_string(reply.body));
        log::trace!(
            "[NET] adb devices-l → {} device(s) ({:?})",
            devices.len(),
            start.elapsed()
        );
        Ok(devices)
    }

    /// Create an ADBServerDevice for a specific serial (or autodetect if None).
    fn make_device(serial: Option<&str>) -> ADBServerDevice {
        serial.map_or_else(
            || ADBServerDevice::autodetect(Some(adb_server_addr())),
            |s| ADBServerDevice::new(s.to_string(), Some(adb_server_addr())),
        )
    }

    /// Execute a shell command on the specified device (or first available).
    ///
    /// # Panics
    ///
    /// In test builds only, panics when the `SHELL_PANIC_NEXT` test hook is
    /// armed — used to exercise panic propagation in callers.
    pub fn shell(&self, serial: Option<&str>, command: &str) -> AdbResult {
        #[cfg(test)]
        {
            assert!(
                !SHELL_PANIC_NEXT.swap(false, std::sync::atomic::Ordering::SeqCst),
                "test-injected AdbManager::shell panic"
            );
            let mut override_slot = SHELL_RESULT_OVERRIDE.lock();
            if let Some((skip, want, result)) = override_slot.take() {
                if want.as_str() == serial.unwrap_or_default() {
                    if skip == 0 {
                        return result;
                    }
                    *override_slot = Some((skip - 1, want, result));
                } else {
                    *override_slot = Some((skip, want, result));
                }
            }
        }
        let device = Self::make_device(serial);

        let mut output = Vec::new();
        let output_ref: &mut dyn std::io::Write = &mut output;
        let start = std::time::Instant::now();
        match device.shell_command(command, Some(output_ref), None) {
            Ok(_) => {
                log::trace!(
                    "[NET] adb shell {} {:?} → ok ({}B, {:?})",
                    net_serial(serial),
                    net_brief(command),
                    output.len(),
                    start.elapsed()
                );
                AdbResult::ok(bytes_to_string(output))
            }
            Err(e) => {
                log::trace!(
                    "[NET] adb shell {} {:?} → failed: {e} ({:?})",
                    net_serial(serial),
                    net_brief(command),
                    start.elapsed()
                );
                AdbResult::err(format!("shell: {e}"))
            }
        }
    }

    /// Execute a shell command and return its raw stdout bytes.
    ///
    /// Binary-safe on devices supporting the shell v2 protocol (no PTY, so
    /// no LF to CRLF translation); callers must validate the payload.
    ///
    /// # Errors
    ///
    /// Returns `Err` if the shell command fails on the device or the
    /// device is unreachable.
    pub fn shell_bytes(&self, serial: Option<&str>, command: &str) -> Result<Vec<u8>, String> {
        let device = Self::make_device(serial);
        let mut output = Vec::new();
        let output_ref: &mut dyn std::io::Write = &mut output;
        let start = std::time::Instant::now();
        match device.shell_command(command, Some(output_ref), None) {
            Ok(_) => {
                log::trace!(
                    "[NET] adb shell {} {:?} → ok ({}B, {:?})",
                    net_serial(serial),
                    net_brief(command),
                    output.len(),
                    start.elapsed()
                );
                Ok(output)
            }
            Err(e) => {
                log::trace!(
                    "[NET] adb shell {} {:?} → failed: {e} ({:?})",
                    net_serial(serial),
                    net_brief(command),
                    start.elapsed()
                );
                Err(format!("shell: {e}"))
            }
        }
    }

    /// Push a file to the device.
    pub fn push(&self, serial: Option<&str>, local_path: &str, remote_path: &str) -> AdbResult {
        let device = Self::make_device(serial);

        let mut file = match std::fs::File::open(local_path) {
            Ok(f) => f,
            Err(e) => return AdbResult::err(format!("Failed to open local file: {e}")),
        };

        let file_ref: &mut dyn std::io::Read = &mut file;
        let start = std::time::Instant::now();
        match device.push(file_ref, remote_path) {
            Ok(()) => {
                log::trace!(
                    "[NET] adb push {} {local_path} → {remote_path} ({:?})",
                    net_serial(serial),
                    start.elapsed()
                );
                AdbResult::ok(format!("Pushed {local_path} → {remote_path}"))
            }
            Err(e) => {
                log::trace!(
                    "[NET] adb push {} {local_path} → failed: {e} ({:?})",
                    net_serial(serial),
                    start.elapsed()
                );
                AdbResult::err(format!("push: {e}"))
            }
        }
    }

    /// Pull a file from the device.
    pub fn pull(&self, serial: Option<&str>, remote_path: &str, local_path: &str) -> AdbResult {
        #[cfg(test)]
        {
            let mut override_slot = PULL_RESULT_OVERRIDE.lock();
            if let Some((want, result)) = override_slot.take() {
                if want.as_str() == serial.unwrap_or_default() {
                    return result;
                }
                *override_slot = Some((want, result));
            }
        }
        let device = Self::make_device(serial);

        let mut file = match std::fs::File::create(local_path) {
            Ok(f) => f,
            Err(e) => return AdbResult::err(format!("Failed to create local file: {e}")),
        };

        let file_ref: &mut dyn std::io::Write = &mut file;
        let start = std::time::Instant::now();
        match device.pull(remote_path, file_ref) {
            Ok(()) => {
                log::trace!(
                    "[NET] adb pull {} {remote_path} → {local_path} ({:?})",
                    net_serial(serial),
                    start.elapsed()
                );
                AdbResult::ok(format!("Pulled {remote_path} → {local_path}"))
            }
            Err(e) => {
                log::trace!(
                    "[NET] adb pull {} {remote_path} → failed: {e} ({:?})",
                    net_serial(serial),
                    start.elapsed()
                );
                AdbResult::err(format!("pull: {e}"))
            }
        }
    }

    /// Grab the device framebuffer through the ADB server's `framebuffer:`
    /// service — one round-trip, no temp files on device or host. Fails on
    /// devices/builds whose framebuffer format `adb_client` can't decode
    /// (e.g. 16/24 bpp), so callers should keep a `screencap` fallback.
    ///
    /// # Errors
    ///
    /// Returns `Err` if the framebuffer service fails or the device
    /// framebuffer format cannot be decoded.
    pub fn framebuffer(&self, serial: Option<&str>) -> Result<image::RgbaImage, String> {
        let device = Self::make_device(serial);
        ADBDeviceExt::framebuffer_inner(&device).map_err(|e| format!("framebuffer: {e}"))
    }

    /// Install an APK on the device.
    pub fn install(&self, serial: Option<&str>, apk_path: &str) -> AdbResult {
        let device = Self::make_device(serial);

        match device.install(apk_path, None) {
            Ok(()) => AdbResult::ok(format!("Installed {apk_path}")),
            Err(e) => AdbResult::err(format!("install: {e}")),
        }
    }

    /// Uninstall an app from the device.
    pub fn uninstall(&self, serial: Option<&str>, package: &str) -> AdbResult {
        let device = Self::make_device(serial);

        match device.uninstall(package, None) {
            Ok(()) => AdbResult::ok(format!("Uninstalled {package}")),
            Err(e) => AdbResult::err(format!("uninstall: {e}")),
        }
    }

    /// Forward a local port to a device port.
    pub fn forward_port(&self, serial: Option<&str>, local: &str, remote: &str) -> AdbResult {
        let device = Self::make_device(serial);

        let start = std::time::Instant::now();
        match device.forward(remote.to_string(), local.to_string()) {
            Ok(forwarded_local) => {
                log::trace!(
                    "[NET] adb forward {} {forwarded_local} → {remote} ({:?})",
                    net_serial(serial),
                    start.elapsed()
                );
                AdbResult::ok(format!("Forwarded {forwarded_local} → {remote}"))
            }
            Err(e) => {
                log::trace!(
                    "[NET] adb forward {} {local} → {remote} failed: {e} ({:?})",
                    net_serial(serial),
                    start.elapsed()
                );
                AdbResult::err(format!("forward: {e}"))
            }
        }
    }

    /// Remove a previously applied forward rule by its local endpoint
    /// (`adb forward --remove <local>`).
    pub fn forward_remove(&self, serial: Option<&str>, local: &str) -> AdbResult {
        let device = Self::make_device(serial);

        let start = std::time::Instant::now();
        match device.forward_remove(local.to_string()) {
            Ok(()) => {
                log::trace!(
                    "[NET] adb forward --remove {} {local} ({:?})",
                    net_serial(serial),
                    start.elapsed()
                );
                AdbResult::ok(format!("Removed forward {local}"))
            }
            Err(e) => {
                log::trace!(
                    "[NET] adb forward --remove {} {local} failed: {e} ({:?})",
                    net_serial(serial),
                    start.elapsed()
                );
                AdbResult::err(format!("forward_remove: {e}"))
            }
        }
    }

    /// Reverse forward — device port to local port.
    pub fn reverse_port(&self, serial: Option<&str>, remote: &str, local: &str) -> AdbResult {
        let device = Self::make_device(serial);

        let start = std::time::Instant::now();
        match device.reverse(remote.to_string(), local.to_string()) {
            Ok(()) => {
                log::trace!(
                    "[NET] adb reverse {} {remote} → {local} ({:?})",
                    net_serial(serial),
                    start.elapsed()
                );
                AdbResult::ok(format!("Reverse {remote} → {local}"))
            }
            Err(e) => {
                log::trace!(
                    "[NET] adb reverse {} {remote} → {local} failed: {e} ({:?})",
                    net_serial(serial),
                    start.elapsed()
                );
                AdbResult::err(format!("reverse: {e}"))
            }
        }
    }

    /// Remove a previously applied reverse rule by its remote endpoint
    /// (`adb reverse --remove <remote>`).
    ///
    /// `reverse` is a HOST-side adb command (handled by the ADB server), so it
    /// must go through `adb_client`'s `reverse_remove`, not `shell()` —
    /// `shell()` would run `reverse` as a command *on the device*, where it
    /// does not exist.
    pub fn reverse_remove(&self, serial: Option<&str>, remote: &str) -> AdbResult {
        let device = Self::make_device(serial);

        let start = std::time::Instant::now();
        match device.reverse_remove(remote.to_string()) {
            Ok(()) => {
                log::trace!(
                    "[NET] adb reverse --remove {} {remote} ({:?})",
                    net_serial(serial),
                    start.elapsed()
                );
                AdbResult::ok(format!("Removed reverse {remote}"))
            }
            Err(e) => {
                log::trace!(
                    "[NET] adb reverse --remove {} {remote} failed: {e} ({:?})",
                    net_serial(serial),
                    start.elapsed()
                );
                AdbResult::err(format!("reverse_remove: {e}"))
            }
        }
    }

    /// Connect to a device over WiFi.
    pub fn remote_connect(&self, host: &str, port: u16) -> AdbResult {
        // Validate host — only allow IPv4 characters (digits, dots, dashes)
        if !host
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || c == '.' || c == '-')
        {
            return AdbResult::err(format!("Invalid host: {host}"));
        }
        // `adb connect` is a HOST command (sent to the ADB server, not a
        // device). Using shell() would run "connect" on a device which is
        // wrong. Use adb_client's ADBServer::connect_device API instead.
        let ip: std::net::Ipv4Addr = match host.parse() {
            Ok(ip) => ip,
            Err(_) => {
                return AdbResult::err(format!(
                    "Invalid IPv4 address: {host} (DNS hostnames and IPv6 are not supported by adb_client; use an IPv4 address)"
                ));
            }
        };
        let addr = std::net::SocketAddrV4::new(ip, port);
        let start = Instant::now();
        let mut server = self.server.lock();
        match server.connect_device(addr) {
            Ok(()) => {
                log::trace!("[NET] adb connect {host}:{port} ok ({:?})", start.elapsed());
                AdbResult::ok(format!("Connected to {host}:{port}"))
            }
            Err(e) => {
                log::trace!(
                    "[NET] adb connect {host}:{port} failed: {e} ({:?})",
                    start.elapsed()
                );
                AdbResult::err(format!("connect: {e}"))
            }
        }
    }

    /// Disconnect from a WiFi device.
    pub fn remote_disconnect(&self, host: &str, port: u16) -> AdbResult {
        // Validate host — only allow IPv4 characters (digits, dots, dashes)
        if !host
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || c == '.' || c == '-')
        {
            return AdbResult::err(format!("Invalid host: {host}"));
        }
        // `adb disconnect` is a HOST command (sent to the ADB server, not a
        // device). Use adb_client's ADBServer::disconnect_device API.
        let ip: std::net::Ipv4Addr = match host.parse() {
            Ok(ip) => ip,
            Err(_) => {
                return AdbResult::err(format!(
                    "Invalid IPv4 address: {host} (DNS hostnames and IPv6 are not supported by adb_client; use an IPv4 address)"
                ));
            }
        };
        let addr = std::net::SocketAddrV4::new(ip, port);
        let start = Instant::now();
        let mut server = self.server.lock();
        match server.disconnect_device(addr) {
            Ok(()) => {
                log::trace!(
                    "[NET] adb disconnect {host}:{port} ok ({:?})",
                    start.elapsed()
                );
                AdbResult::ok(format!("Disconnected from {host}:{port}"))
            }
            Err(e) => {
                log::trace!(
                    "[NET] adb disconnect {host}:{port} failed: {e} ({:?})",
                    start.elapsed()
                );
                AdbResult::err(format!("disconnect: {e}"))
            }
        }
    }

    /// Disconnect an ADB transport by serial (`host:disconnect:<serial>`).
    ///
    /// Unlike [`Self::remote_disconnect`] — which only addresses `ip:port`
    /// endpoints — this accepts any serial, including mDNS
    /// auto-connected transports (`adb-<id>._adb-tls-connect._tcp`).
    pub fn disconnect_serial(&self, serial: &str) -> AdbResult {
        if !is_valid_serial(serial) {
            return AdbResult::err(format!("Invalid serial: {serial:?}"));
        }
        let start = Instant::now();
        let command = format!("host:disconnect:{serial}");
        let result = wire_send(&command, Duration::from_secs(5)).and_then(|mut stream| {
            wire_read_frame(&mut stream, OkayBody::WithBody, Duration::from_secs(5))
        });
        match result {
            Ok(reply) if reply.ok => {
                log::info!("[ADB] disconnected {serial} ({:?})", start.elapsed());
                AdbResult::ok(format!("Disconnected {serial}"))
            }
            Ok(reply) => {
                let detail = bytes_to_string(reply.body);
                log::warn!("[ADB] disconnect {serial} failed: {}", detail.trim_end());
                AdbResult::err(format!("disconnect: {}", detail.trim_end()))
            }
            Err(e) => {
                log::warn!("[ADB] disconnect {serial} failed: {e}");
                AdbResult::err(format!("disconnect: {e}"))
            }
        }
    }

    /// Disconnect duplicate `_adb-tls-connect._tcp` transports for the
    /// same physical network host.
    ///
    /// Duplicates arise in two ways: an explicit `ip:port` connection next
    /// to adb's mDNS autoconnect, or several mDNS advertisements for one
    /// phone after wireless debugging changes port and Bonjour creates a
    /// conflict-renamed `" (2)"` instance. The cleanup planner keeps the
    /// deliberate explicit connection when present, otherwise the currently
    /// reachable mDNS endpoint. Closed stale advertisements are safe to drop
    /// permanently because adb cannot re-establish them; if no candidate is
    /// reachable the plan is conservative and keeps all transports.
    ///
    /// Returns the serials that were disconnected.
    pub(crate) fn disconnect_mdns_duplicates_with_services(
        &self,
        devices: &[AdbDevice],
        services: &[MdnsService],
    ) -> Vec<String> {
        let planned = plan_mdns_duplicate_disconnects(devices, services, tcp_endpoint_open);
        let mut dropped = Vec::new();
        for serial in planned {
            if self.disconnect_serial(&serial).success {
                log::info!("[ADB] dropped duplicate wireless transport {serial}");
                dropped.push(serial);
            }
        }
        dropped
    }

    /// Query adb's mDNS service listing and disconnect duplicate wireless
    /// transports for the same physical network host.
    ///
    /// Returns the serials that were disconnected.
    pub fn disconnect_mdns_duplicates(&self, devices: &[AdbDevice]) -> Vec<String> {
        let Ok(services) = self.mdns_services() else {
            return Vec::new();
        };
        self.disconnect_mdns_duplicates_with_services(devices, &services)
    }

    /// Pair with a wireless debugging endpoint.
    ///
    /// Implemented on the raw smart-socket protocol instead of
    /// `adb_client`'s `ADBServer::pair`, which mis-parses the real wire
    /// reply: `host:pair:` is the only host command whose result arrives in
    /// a *second* frame — the server sends `OKAY` for the request envelope,
    /// then the result once the TLS pairing handshake with the phone
    /// finishes. The result frame is asymmetric: **failure** is
    /// `FAIL` + `{len}{body}`, while **success** is a bare `{len}{body}`
    /// with no status word at all (verified against adb server 1.0.41:
    /// `OKAY0045Successfully paired to …` vs `OKAYFAIL0027Failed: …`).
    /// `adb_client` reads the result as an `OKAY`/`FAIL` status frame,
    /// which is why every pair attempt surfaced as
    /// `pair: invalid digit found in string` — or, after fixing the
    /// envelope read, `unexpected ADB status word "0045"` on success.
    pub fn pair(&self, host: &str, port: u16, code: &str) -> AdbResult {
        log::trace!(
            "[PAIR] pair request: host={host:?} port={port} code_len={}",
            code.len()
        );
        if !host
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || c == '.' || c == '-')
        {
            log::warn!("[PAIR] rejected host {host:?}: not an IP/host literal");
            return AdbResult::err(format!("Invalid host: {host}"));
        }
        let Ok(ip) = host.parse::<std::net::Ipv4Addr>() else {
            log::warn!("[PAIR] rejected host {host:?}: not a valid IPv4 address");
            return AdbResult::err(format!(
                "Invalid IPv4 address: {host} (DNS hostnames and IPv6 are not supported; use an IPv4 address)"
            ));
        };
        // `:` inside the code would corrupt the `host:pair:{code}:{addr}`
        // wire format; control/whitespace chars break adb's parser too.
        if code.is_empty() || !code.chars().all(|c| c.is_ascii_graphic() && c != ':') {
            log::warn!(
                "[PAIR] rejected pairing code: empty or contains ':' / non-printable characters"
            );
            return AdbResult::err(
                "Invalid pairing code (must be non-empty printable characters without ':')"
                    .to_string(),
            );
        }
        let start = Instant::now();
        let command = format!("host:pair:{code}:{ip}:{port}");
        let mut stream = match wire_send(&command, Duration::from_secs(5)) {
            Ok(s) => s,
            Err(e) => {
                log::warn!(
                    "[PAIR] could not reach ADB server at {}: {e}",
                    adb_server_addr()
                );
                return AdbResult::err(format!("pair: ADB server unreachable: {e}"));
            }
        };
        // Stage 1: request-envelope reply — bare `OKAY` (or `FAIL` + the
        // usual length-prefixed error). `adb_client` got this wrong by
        // unconditionally reading a body after the first status, turning
        // the stage-2 `OKAY`/`FAIL` word into a hex-length parse error.
        let first = match wire_read_frame(&mut stream, OkayBody::Bare, PAIR_STAGE_TIMEOUT) {
            Ok(r) => r,
            Err(e) => {
                log::warn!("[PAIR] stage-1 read failed ({:?}): {e}", start.elapsed());
                return AdbResult::err(format!("pair: {e}"));
            }
        };
        if !first.ok {
            let detail = bytes_to_string(first.body);
            log::warn!(
                "[PAIR] request rejected by ADB server: {}",
                detail.trim_end()
            );
            return AdbResult::err(format!("pair: {}", detail.trim_end()));
        }
        // Stage 2: the actual pairing result once the phone's TLS
        // handshake completes — asymmetric framing, see
        // [`wire_read_pair_result_frame`].
        let second = match wire_read_pair_result_frame(&mut stream, PAIR_STAGE_TIMEOUT) {
            Ok(r) => r,
            Err(e) => {
                log::warn!("[PAIR] stage-2 read failed ({:?}): {e}", start.elapsed());
                return AdbResult::err(format!("pair: {e}"));
            }
        };
        let message = bytes_to_string(second.body);
        if second.ok {
            log::info!(
                "[PAIR] paired with {host}:{port} — {} ({:?})",
                message.trim_end(),
                start.elapsed()
            );
            // Preserve the device guid (`[guid=adb-…]`) when the server
            // reports it — the guid is the connect instance name the
            // endpoint resolver ranks candidates by.
            let output = parse_pair_guid(&message).map_or_else(
                || format!("Paired with {host}:{port}"),
                |guid| format!("Paired with {host}:{port} [guid={guid}]"),
            );
            AdbResult::ok(output)
        } else {
            log::warn!(
                "[PAIR] pairing failed: {} ({:?})",
                message.trim_end(),
                start.elapsed()
            );
            AdbResult::err(format!("pair: {}", message.trim_end()))
        }
    }

    /// Query the ADB server's mDNS daemon version (`host:mdns:check`).
    ///
    /// Returns the daemon's version line (e.g. `mdns daemon version [adb
    /// discovery 0.0.0]`). Used by the QR pairing watcher to confirm the
    /// server-side mDNS backend is alive before scanning for the phone's
    /// `_adb-tls-pairing` advertisement.
    ///
    /// # Errors
    ///
    /// Returns `Err` when the ADB server is unreachable or replies `FAIL`.
    pub fn mdns_check(&self) -> Result<String, String> {
        let mut stream = wire_send("host:mdns:check", Duration::from_secs(5))
            .map_err(|e| format!("mdns check: ADB server unreachable: {e}"))?;
        let reply = wire_read_frame(&mut stream, OkayBody::WithBody, Duration::from_secs(5))
            .map_err(|e| format!("mdns check: {e}"))?;
        let body = bytes_to_string(reply.body);
        if reply.ok {
            log::debug!("[MDNS] daemon check: {}", body.trim_end());
            Ok(body)
        } else {
            Err(format!("mdns check: {}", body.trim_end()))
        }
    }

    /// List mDNS services discovered by the ADB server
    /// (`host:mdns:services`). The server's built-in mDNS daemon tracks
    /// both `_adb-tls-pairing._tcp` (wireless-debugging pairing, what the
    /// phone advertises after scanning our QR) and `_adb-tls-connect._tcp`
    /// (post-pair connect endpoints).
    ///
    /// Implemented on the raw wire because `adb_client`'s parser
    /// hard-fails the whole listing on any non-IPv4 or malformed line —
    /// here unparseable lines are logged and skipped instead.
    ///
    /// # Errors
    ///
    /// Returns `Err` when the ADB server is unreachable or replies `FAIL`.
    pub fn mdns_services(&self) -> Result<Vec<MdnsService>, String> {
        let mut stream = wire_send("host:mdns:services", Duration::from_secs(5))
            .map_err(|e| format!("mdns services: ADB server unreachable: {e}"))?;
        let reply = wire_read_frame(&mut stream, OkayBody::WithBody, Duration::from_secs(5))
            .map_err(|e| format!("mdns services: {e}"))?;
        if !reply.ok {
            return Err(format!(
                "mdns services: {}",
                bytes_to_string(reply.body).trim_end()
            ));
        }
        let body = bytes_to_string(reply.body);
        let services = parse_mdns_services(&body);
        log::trace!(
            "[MDNS] {} service(s) discovered: {}",
            services.len(),
            services
                .iter()
                .map(|s| format!("{} {} {}", s.name, s.reg_type, s.addr))
                .collect::<Vec<_>>()
                .join(" | ")
        );
        Ok(services)
    }

    /// Reconnect offline (TCP) devices.
    pub fn reconnect_offline(&self) -> AdbResult {
        let mut server = self.server.lock();
        match server.reconnect_offline() {
            Ok(()) => AdbResult::ok("Reconnected offline devices"),
            Err(e) => AdbResult::err(format!("reconnect: {e}")),
        }
    }

    /// Ask the local ADB server to quit.
    pub fn kill_server(&self) -> AdbResult {
        log::info!("[ADB] kill_server() called");
        let mut server = self.server.lock();
        match server.kill() {
            Ok(()) => {
                log::info!("[ADB] ADB server killed successfully");
                AdbResult::ok("ADB server killed")
            }
            Err(e) => {
                log::warn!("[ADB] kill_server failed: {e}");
                AdbResult::err(format!("kill: {e}"))
            }
        }
    }

    /// Start a local ADB server (launches the adb binary if an external one exists).
    /// After starting, verifies the server is reachable by querying its version.
    pub fn start_server(&self, adb_path: Option<&std::path::Path>) -> AdbResult {
        log::info!("[ADB] start_server(adb_path={adb_path:?})");
        let envs = std::collections::HashMap::<String, String>::new();
        // `adb_path: None` resolves like `AdbManager::new` — real binary in
        // production, guaranteed-missing one under `cfg(test)`.
        let path: Option<String> = adb_path
            .map(|p| p.to_string_lossy().into_owned())
            .or_else(adb_server_adb_path);
        let start_error = ADBServer::start(&envs, path.as_deref()).err();
        // Verify the server actually started. Even a failed `start-server`
        // spawn can be harmless when an existing server already answers the
        // version probe, so reachability remains the source of truth.
        if let (true, Some(version), _) = self.get_adb_info() {
            log::info!("[ADB] ADB server started successfully ({version})");
            AdbResult::ok(format!("ADB server started ({version})"))
        } else {
            log::warn!("[ADB] ADB server failed to start — check ANDROID_HOME and adb binary");
            AdbResult::err(start_server_failure_message(start_error))
        }
    }

    /// Whether `error` points at the local adb server / OS network stack
    /// rather than the remote endpoint — i.e. whether an adb-server
    /// restart is the plausible repair. Clean server `FAIL` replies like
    /// `cannot connect to device` or `incorrect pairing code` are *not*
    /// matched: the endpoint answered, so killing the server would fix
    /// nothing (and in tests would needlessly kill the FakeAdb).
    ///
    /// Endpoint-level OS errors (`no route to host`, `host is down`,
    /// `network is unreachable`) are deliberately absent: they mean the
    /// *phone* cannot be reached — restarting the local server only kills
    /// every healthy device connection while fixing nothing. The matched
    /// markers are all local: the server wire itself, client/key material
    /// creation failure, server-side resource exhaustion, or macOS
    /// attributing the server's LAN traffic to a stale responsible process.
    /// `Unable to start pairing client` is deliberately absent: in adb's
    /// implementation it is `PairingClient::start` failing to reach the
    /// phone endpoint (wrong/stale port, VPN, LAN isolation), not a server
    /// fault.
    pub fn error_indicates_server_fault(error: &str) -> bool {
        const MARKERS: &[&str] = &[
            "adb server unreachable",
            "operation not permitted",
            "too many open files",
            "protocol fault",
            "unable to create pairing client",
        ];
        let lower = error.to_lowercase();
        MARKERS.iter().any(|marker| lower.contains(marker))
    }

    /// Pair with one automatic endpoint-refresh retry.
    ///
    /// The phone mints a new pairing port every time its pairing dialog is
    /// reopened, while the wizard form holds the port that was advertised
    /// when the dialog first appeared — the textbook cause of "the code is
    /// right but pairing fails". When the first attempt fails in a way
    /// that a stale endpoint explains (`WrongPasswordOrDropped` —
    /// adb cannot tell a dropped handshake from a wrong code — or
    /// `EndpointUnreachable`), the adb server's own mDNS listing is
    /// re-scanned for the host's *current* `_adb-tls-pairing`
    /// advertisement and, if the port moved, the pair is retried once on
    /// the fresh endpoint before anything surfaces to the user. A
    /// genuinely wrong code still fails — but now with confidence, not
    /// with a stale-port false positive.
    ///
    /// `studio-*` advertisements are this app's own QR pairing services —
    /// their password is not the phone's 6-digit code, so they are never
    /// a valid manual-pair retry target.
    pub(crate) fn pair_with_endpoint_refresh(
        &self,
        host: &str,
        port: u16,
        code: &str,
    ) -> AdbResult {
        // Parse once up front — `pair` re-validates anyway, so an invalid
        // host still produces pair's own verbatim validation error.
        let Ok(ip) = host.parse::<Ipv4Addr>() else {
            return self.pair(host, port, code);
        };
        let first = self.pair(host, port, code);
        if first.success {
            return first;
        }
        let error = first.error.clone().unwrap_or_default();
        let retryable = matches!(
            classify_pair_failure(&error),
            PairFailure::WrongPasswordOrDropped | PairFailure::EndpointUnreachable
        );
        if !retryable {
            return first;
        }
        let fresh = self.mdns_services().ok().and_then(|services| {
            services
                .iter()
                .filter(|s| s.reg_type.contains("_adb-tls-pairing"))
                .filter(|s| !s.name.starts_with("studio-"))
                .find(|s| *s.addr.ip() == ip && s.addr.port() != port)
                .map(|s| s.addr.port())
        });
        let Some(fresh_port) = fresh else {
            return first;
        };
        log::info!(
            "[PAIR] {host}:{port} failed in a stale-endpoint way — the phone now advertises \
             pairing on :{fresh_port}; retrying once on the fresh endpoint"
        );
        self.pair(host, fresh_port, code)
    }

    /// Poll `host:devices` until `endpoint` (an `ip:port` serial) reports
    /// state `device`, or `timeout` elapses. `adb connect` succeeding at
    /// the wire level only means the server accepted the connect — the
    /// transport still has to negotiate and materialize. This is the
    /// end-to-end confirmation that the wizard connected to a live adbd
    /// and not to a stale advertisement's open socket.
    pub(crate) fn wait_endpoint_online(
        &self,
        endpoint: &str,
        timeout: Duration,
        poll: Duration,
    ) -> bool {
        let deadline = Instant::now() + timeout;
        loop {
            if let Ok(devices) = self.list_devices()
                && devices
                    .iter()
                    .any(|d| d.serial == endpoint && d.state == "device")
            {
                return true;
            }
            if Instant::now() >= deadline {
                return false;
            }
            std::thread::sleep(poll);
        }
    }

    /// Restart the local ADB server (kill + start). The server is a
    /// machine-wide singleton shared by every adb client, so it can wedge
    /// in ways the app cannot prevent — a stale responsible-process
    /// identity (macOS Local Network denies LAN traffic it attributes to
    /// whoever spawned it), a dead mDNS backend, or exhausted fds. A fresh
    /// server spawned from *this* process inherits the app's network
    /// context, which is what `host:pair`/`host:connect` need to work.
    pub(crate) fn restart_server(&self) -> AdbResult {
        log::info!("[ADB] restart_server() — killing wedged server and starting a new one");
        let kill = self.kill_server();
        if !kill.success {
            log::warn!(
                "[ADB] restart_server: kill failed: {}",
                kill.error.unwrap_or_default()
            );
        }
        self.start_server(None)
    }

    /// Get a global instance (lazy static).
    ///
    /// # Errors
    ///
    /// Currently never fails � mirrors `Self::new`; the `Result` is
    /// kept for API symmetry.
    pub fn global() -> Result<Self, String> {
        Self::new()
    }
}

/// How long to wait after restarting the ADB server before retrying the
/// failed operation — `ADBServer::start` returns once the daemon forks,
/// but its wire listener can lag a fraction of a second behind.
const ADB_SERVER_RESTART_SETTLE: Duration = Duration::from_millis(700);

/// Retry `op` once after restarting the ADB server when the first attempt
/// fails with an error that indicates the server/OS stack is broken
/// ([`AdbManager::error_indicates_server_fault`]). Endpoint `FAIL`s
/// (`cannot connect`, `incorrect pairing code`) and client-side validation
/// errors (`Invalid …`) are returned as-is: killing the machine-wide adb
/// server would destroy healthy device connections while repairing nothing.
pub(crate) fn adb_with_server_repair(
    manager: &AdbManager,
    op: impl Fn(&AdbManager) -> AdbResult,
) -> AdbResult {
    let first = op(manager);
    let retry_worthy = first
        .error
        .as_deref()
        .is_some_and(|e| !e.starts_with("Invalid ") && AdbManager::error_indicates_server_fault(e));
    if first.success || !retry_worthy {
        return first;
    }
    log::info!(
        "[ADB] {} — restarting ADB server and retrying",
        first.error.as_deref().unwrap_or("operation failed")
    );
    if !manager.restart_server().success {
        log::warn!("[ADB] server restart failed — reporting the original error");
        return first;
    }
    std::thread::sleep(ADB_SERVER_RESTART_SETTLE);
    op(manager)
}

/// Read timeout for each `host:track-devices` frame. The stream is idle
/// between device changes (often for minutes), so the timeout only exists
/// to surface a silently dead connection — timeouts are retried, not
/// treated as stream failures.
const TRACK_DEVICES_FRAME_TIMEOUT: Duration = Duration::from_secs(60);

/// Stream `host:track-devices` notifications from the ADB server at `addr`.
///
/// Implemented on the raw wire because `adb_client`'s `track_devices`
/// parses each line with the same fragile regex as `devices_long` — one
/// transitional line (`(no serial number)\tconnecting`) used to kill the
/// whole watcher. Here the frame body is delivered raw; callers only need
/// "the device list changed".
///
/// `on_frame` is invoked once per update frame with the raw body
/// (`serial<TAB>state` lines). Blocks until the stream fails — the
/// watcher treats any `Err` as "reconnect".
///
/// # Errors
///
/// Returns `Err` when the server is unreachable, rejects the request, or
/// the stream ends/fails.
pub(crate) fn track_devices(
    addr: SocketAddrV4,
    on_frame: impl Fn(&[u8]) + Send,
) -> Result<(), String> {
    let mut stream = wire_send_to(addr, "host:track-devices", Duration::from_secs(5))
        .map_err(|e| format!("track-devices: ADB server unreachable: {e}"))?;
    // The request envelope is acknowledged with a bare `OKAY`; the device
    // list then streams as `{4 hex len}{body}` frames.
    let reply = wire_read_frame(&mut stream, OkayBody::Bare, Duration::from_secs(5))
        .map_err(|e| format!("track-devices: {e}"))?;
    if !reply.ok {
        return Err(format!(
            "track-devices: {}",
            bytes_to_string(reply.body).trim_end()
        ));
    }
    loop {
        match wire_read_data_frame(&mut stream, TRACK_DEVICES_FRAME_TIMEOUT) {
            Ok(body) => {
                if !body.is_empty() {
                    on_frame(&body);
                }
            }
            Err(e)
                if e.kind() == std::io::ErrorKind::WouldBlock
                    || e.kind() == std::io::ErrorKind::TimedOut => {}
            Err(e) => return Err(format!("track-devices: {e}")),
        }
    }
}

/// Validate that a string is a safe Android package name or similar identifier.
///
/// Only allows alphanumeric + dot + underscore to prevent command injection
/// when the value is interpolated into an `adb shell` command.
///
/// # Errors
///
/// Returns `Err` if the name is empty or contains characters other
/// than alphanumerics, dots, and underscores.
pub fn validate_package_name(name: &str) -> Result<(), String> {
    if name.is_empty() {
        return Err("Package name is empty".to_string());
    }
    if !name
        .chars()
        .all(|c| c.is_ascii_alphanumeric() || c == '.' || c == '_')
    {
        return Err(format!(
            "Invalid package name: {name} (only alphanumeric, dot, and underscore allowed)"
        ));
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    #![allow(
        clippy::significant_drop_tightening,
        reason = "FakeAdb/EnvGuard/fake_adb_lock are RAII guards that must stay alive for the whole test"
    )]
    use super::*;
    use crate::testutil::{EnvGuard, FakeAdb, FakeDevice, ShellReply};
    use std::collections::HashMap;
    use std::net::{Ipv4Addr, SocketAddrV4};

    /// Points `adb_server_addr()` at a port nothing listens on, for tests
    /// that need every ADB operation to fail at connect time. Holds the
    /// process-wide fake-ADB lock so no `FakeAdb` can be alive concurrently
    /// (which would win the address-override precedence).
    struct DeadAdb {
        _lock: std::sync::MutexGuard<'static, ()>,
    }

    impl DeadAdb {
        fn new() -> Self {
            let lock = crate::testutil::fake_adb_lock();
            crate::testutil::set_adb_addr_override(Some(SocketAddrV4::new(Ipv4Addr::LOCALHOST, 1)));
            Self { _lock: lock }
        }
    }

    impl Drop for DeadAdb {
        fn drop(&mut self) {
            crate::testutil::set_adb_addr_override(None);
        }
    }

    fn temp_path(name: &str) -> std::path::PathBuf {
        // Keep `name` (and any extension it carries) at the END of the file
        // name — `install` rejects APKs whose path does not end in `.apk`.
        std::env::temp_dir().join(format!("adb_mgr_test_{}_{}", uuid::Uuid::new_v4(), name))
    }

    #[test]
    fn addr_override_wins() {
        let fake = FakeAdb::start_with(vec![FakeDevice::ready("emu")]);
        assert_eq!(adb_server_addr(), fake.addr());
    }

    #[test]
    fn addr_env_port_and_default() {
        // EnvGuard before fake_adb_lock — canonical test-lock order is
        // ENV -> FAKE (see testutil); the reverse order can deadlock
        // against emulator tests that hold ENV while waiting on FAKE.
        let mut env = EnvGuard::new();
        // Holding the fake-ADB lock guarantees no FakeAdb override is active.
        let _lock = crate::testutil::fake_adb_lock();
        env.set("ANDROID_MCP_ADB_PORT", "59999");
        assert_eq!(
            adb_server_addr(),
            SocketAddrV4::new(Ipv4Addr::LOCALHOST, 59999)
        );
        // Test builds fall back to a dead port instead of the real default
        // so nothing can reach a live adb server on this machine.
        let test_default = SocketAddrV4::new(Ipv4Addr::LOCALHOST, 1);
        env.set("ANDROID_MCP_ADB_PORT", "not-a-port");
        assert_eq!(adb_server_addr(), test_default);
        env.set("ANDROID_MCP_ADB_PORT", "0");
        assert_eq!(adb_server_addr(), test_default);
        env.remove("ANDROID_MCP_ADB_PORT");
        assert_eq!(adb_server_addr(), test_default);
    }

    #[test]
    fn result_helpers_and_string_utils() {
        let ok = AdbResult::ok("out");
        assert!(ok.success);
        assert_eq!(ok.output.as_deref(), Some("out"));
        assert!(ok.error.is_none());
        let err = AdbResult::err("bad");
        assert!(!err.success);
        assert!(err.output.is_none());
        assert_eq!(err.error.as_deref(), Some("bad"));

        assert_eq!(bytes_to_string(b"hello".to_vec()), "hello");
        assert!(bytes_to_string(vec![0x66, 0x80, 0x6f]).contains('\u{FFFD}'));

        assert_eq!(net_brief("short"), "short");
        let long = "x".repeat(120);
        let brief = net_brief(&long);
        assert!(brief.ends_with('…'));
        assert!(brief.chars().count() < long.chars().count());

        assert_eq!(net_serial(Some("emu")), "emu");
        assert_eq!(net_serial(None), "auto");

        assert!(reported("Unk".to_string()).is_none());
        assert!(reported(String::new()).is_none());
        assert_eq!(reported("pixel".to_string()), Some("pixel".to_string()));
    }

    #[test]
    fn manager_new_debug_global_and_fail_hook() {
        let _fake = FakeAdb::start_with(vec![FakeDevice::ready("emu")]);
        let mgr = AdbManager::new().unwrap();
        assert!(format!("{mgr:?}").contains("AdbManager"));
        let global = AdbManager::global().unwrap();
        assert!(format!("{global:?}").contains("AdbManager"));

        adb_new_fail_next();
        let err = AdbManager::new().unwrap_err();
        assert!(err.contains("test-injected"));
        adb_new_hook_clear();
        // Hook disarmed — construction succeeds again.
        assert!(AdbManager::new().is_ok());

        // fail_after: `skip` constructions succeed, then the next fails.
        adb_new_fail_after(1);
        assert!(AdbManager::new().is_ok());
        let err = AdbManager::new().unwrap_err();
        assert!(err.contains("test-injected"));
        adb_new_hook_clear();
        assert!(AdbManager::new().is_ok());
    }

    #[test]
    fn get_adb_info_up_then_version_failures() {
        let fake = FakeAdb::start_with(vec![FakeDevice::ready("emu")]);
        let mgr = AdbManager::new().unwrap();
        let (up, ver, path) = mgr.get_adb_info();
        assert!(up);
        assert!(ver.is_some());
        assert!(path.is_none());

        fake.fail_version();
        // First failure transitions the log state to Down …
        let (up, ver, _) = mgr.get_adb_info();
        assert!(!up);
        assert!(ver.is_none());
        // … second failure takes the already-Down branch.
        let (up, _, _) = mgr.get_adb_info();
        assert!(!up);
    }

    #[test]
    fn list_devices_mixed_states() {
        let _fake = FakeAdb::start_with(vec![
            FakeDevice::ready("emu-1"),
            FakeDevice {
                serial: "meta-less".to_string(),
                state: "device".to_string(),
                product: None,
                model: None,
                device_codename: None,
                transport_id: 0,
            },
            FakeDevice {
                serial: "off-1".to_string(),
                state: "offline".to_string(),
                product: None,
                model: None,
                device_codename: None,
                transport_id: 0,
            },
        ]);
        let mgr = AdbManager::new().unwrap();
        let devices = mgr.list_devices().unwrap();
        assert_eq!(devices.len(), 3);
        assert_eq!(devices[0].serial, "emu-1");
        assert_eq!(devices[0].state, "device");
        assert_eq!(devices[0].product.as_deref(), Some("sdk_gphone64_arm64"));
        assert_eq!(devices[0].model.as_deref(), Some("sdk_gphone64_arm64"));
        assert_eq!(devices[0].device.as_deref(), Some("emu64a"));
        // Metadata reported as "Unk" by adb maps to None.
        assert!(devices[1].product.is_none());
        assert!(devices[1].model.is_none());
        assert!(devices[1].device.is_none());
        assert_eq!(devices[2].state, "offline");
        assert!(devices[2].product.is_none());
    }

    #[test]
    fn list_devices_error_when_unreachable() {
        let dead = DeadAdb::new();
        let mgr = AdbManager::new().unwrap();
        let err = mgr.list_devices().unwrap_err();
        assert!(err.starts_with("list_devices:"), "{err}");
        drop(dead);
    }

    #[test]
    fn parse_devices_long_handles_real_and_transitional_lines() {
        // Shapes observed from a real `adb devices -l` (space-padded
        // serials, optional `usb:` devpath) plus the transitional lines
        // that used to sink `adb_client`'s `DeviceLong` regex.
        let body = "\
emulator-5554          device product:sdk_gphone64_arm64 model:sdk_gphone64_arm64 device:emu64a transport_id:1
192.168.5.117:5555     device usb:1-5 product:OnePlus6T model:ONEPLUS_A6013 device:OnePlus6T transport_id:40
adb-bf0cc339-36xZEv._adb-tls-connect._tcp device product:OnePlus6T model:ONEPLUS_A6013 device:OnePlus6T transport_id:41
xyz                   connecting product:OnePlus6T model:ONEPLUS_A6013 transport_id:9
partial               device product:OnlyProduct model:OnlyModel device:OnlyDevice transport_id:7
off-1                 offline transport_id:2
(no serial number)    device transport_id:4
*garbage from scrcpy
\temu\tdevice\tproduct:P\tmodel:M\tdevice:D\ttransport_id:3
";
        let devices = parse_devices_long(body);
        // `(no serial number)` and the `*`-prefixed garbage line are skipped.
        assert_eq!(devices.len(), 7, "{devices:?}");

        let emu = &devices[0];
        assert_eq!(emu.serial, "emulator-5554");
        assert_eq!(emu.state, "device");
        assert_eq!(emu.product.as_deref(), Some("sdk_gphone64_arm64"));
        assert_eq!(emu.model.as_deref(), Some("sdk_gphone64_arm64"));
        assert_eq!(emu.device.as_deref(), Some("emu64a"));

        let wifi = &devices[1];
        assert_eq!(wifi.serial, "192.168.5.117:5555");
        assert_eq!(wifi.device.as_deref(), Some("OnePlus6T"));

        // The mDNS auto-connect serial parses like any other device.
        assert_eq!(
            devices[2].serial,
            "adb-bf0cc339-36xZEv._adb-tls-connect._tcp"
        );
        assert_eq!(devices[2].state, "device");

        // Transitional `connecting` line with product/model but no
        // `device:` — the exact shape that broke adb_client's regex.
        let conn = &devices[3];
        assert_eq!(conn.serial, "xyz");
        assert_eq!(conn.state, "connecting");
        assert_eq!(conn.product.as_deref(), Some("OnePlus6T"));
        assert_eq!(conn.model.as_deref(), Some("ONEPLUS_A6013"));
        assert!(conn.device.is_none());

        let partial = &devices[4];
        assert_eq!(partial.serial, "partial");
        assert_eq!(partial.product.as_deref(), Some("OnlyProduct"));
        assert_eq!(partial.model.as_deref(), Some("OnlyModel"));
        assert_eq!(partial.device.as_deref(), Some("OnlyDevice"));

        // Non-`device` states carry no metadata fields.
        let off = &devices[5];
        assert_eq!(off.serial, "off-1");
        assert_eq!(off.state, "offline");
        assert!(off.product.is_none() && off.model.is_none() && off.device.is_none());

        // Tab-separated fake-server line parses identically.
        let tab = &devices[6];
        assert_eq!(tab.serial, "emu");
        assert_eq!(tab.state, "device");
        assert_eq!(tab.product.as_deref(), Some("P"));
        assert_eq!(tab.model.as_deref(), Some("M"));
        assert_eq!(tab.device.as_deref(), Some("D"));
    }

    #[test]
    fn device_state_and_tokenizer_edge_cases() {
        for state in [
            "device",
            "unauthorized",
            "offline",
            "bootloader",
            "host",
            "recovery",
            "rescue",
            "sideload",
            "authorizing",
            "connecting",
            "detached",
            "any",
        ] {
            assert_eq!(standard_device_state(state), Some(state));
        }
        assert_eq!(standard_device_state("not-a-state"), None);

        assert_eq!(whitespace_tokens(""), Vec::new());
        assert_eq!(whitespace_tokens(" \t"), Vec::new());
        assert!(parse_devices_long("serial without-a-state\n").is_empty());
        assert!(parse_devices_long("   device\n").is_empty());
    }

    #[test]
    fn parse_devices_long_preserves_mdns_serial_containing_spaces() {
        // Real adb 1.0.41 wire line after an mDNS name-conflict rename. The
        // serial itself contains `" (2)"`; splitting at the first space used
        // to truncate it and misread the conflict suffix as the state.
        let devices = parse_devices_long(
            "adb-bf0cc339-36xZEv (2)._adb-tls-connect._tcp device product:OnePlus6T model:ONEPLUS_A6013 device:OnePlus6T transport_id:36\n",
        );
        assert_eq!(devices.len(), 1, "{devices:?}");
        assert_eq!(
            devices[0].serial,
            "adb-bf0cc339-36xZEv (2)._adb-tls-connect._tcp"
        );
        assert_eq!(devices[0].state, "device");
        assert_eq!(devices[0].model.as_deref(), Some("ONEPLUS_A6013"));
        assert_eq!(devices[0].device.as_deref(), Some("OnePlus6T"));
    }

    #[test]
    fn serial_validation_accepts_opaque_adb_serials() {
        for valid in [
            "emulator-5554",
            "192.168.1.5:5555",
            "adb-bf0cc339-36xZEv (2)._adb-tls-connect._tcp",
            "semi;colon",
            "slash/x",
            "pipe|x",
            "unié",
            "adb-📱 (2)._adb-tls-connect._tcp",
        ] {
            assert!(is_valid_serial(valid), "{valid:?} should be valid");
        }
        for invalid in ["", "line\nbreak", "tab\tserial", "nul\0serial"] {
            assert!(!is_valid_serial(invalid), "{invalid:?} should be invalid");
        }
    }

    #[test]
    fn parse_devices_long_recognizes_no_permissions_state() {
        // `no permissions` is the only multi-word adb state and carries
        // free-form udev guidance before the devpath/transport fields.
        let devices = parse_devices_long(
            "0123456789abcdef       no permissions (missing udev rules? user is in the plugdev group); see [http://developer.android.com/tools/device.html] usb:1-4 transport_id:3\n",
        );
        assert_eq!(devices.len(), 1, "{devices:?}");
        assert_eq!(devices[0].serial, "0123456789abcdef");
        assert_eq!(devices[0].state, "no permissions");
    }

    #[test]
    fn parse_devices_long_field_value_boundaries() {
        // Values may contain spaces; each runs to the next known marker.
        let devices = parse_devices_long(
            "s1 device product:my product name model:m1 device:d1 transport_id:9\n",
        );
        assert_eq!(devices.len(), 1);
        assert_eq!(devices[0].product.as_deref(), Some("my product name"));
        assert_eq!(devices[0].model.as_deref(), Some("m1"));
        assert_eq!(devices[0].device.as_deref(), Some("d1"));

        // `Unk` sentinels and empty values map to None.
        let devices =
            parse_devices_long("s2 device product:Unk model:Unk device:Unk transport_id:1\n");
        assert!(devices[0].product.is_none());
        assert!(devices[0].model.is_none());
        assert!(devices[0].device.is_none());

        // A bare serial+state line (no metadata at all) still parses.
        let devices = parse_devices_long("lonely device\n");
        assert_eq!(devices.len(), 1);
        assert_eq!(devices[0].serial, "lonely");
        assert_eq!(devices[0].state, "device");
        assert!(devices[0].product.is_none());

        // Garbage-only bodies yield an empty list, not an error.
        assert!(parse_devices_long("").is_empty());
        assert!(parse_devices_long("\n\n  \n").is_empty());
        assert!(parse_devices_long("*noise\n").is_empty());
    }

    #[test]
    fn mdns_conflict_suffix_shape() {
        assert!(!has_mdns_conflict_suffix("adb-x"));
        assert!(!has_mdns_conflict_suffix("adb-x)"));
        assert!(!has_mdns_conflict_suffix("adb-x (abc)"));
        assert!(!has_mdns_conflict_suffix("adb-x ()"));
        assert!(has_mdns_conflict_suffix("adb-x (2)"));
        assert!(has_mdns_conflict_suffix("adb-x (42)"));
    }

    #[test]
    fn explicit_endpoint_ip_and_mdns_name_matching() {
        assert_eq!(
            explicit_endpoint_ip("192.168.5.117:5555"),
            Some(Ipv4Addr::new(192, 168, 5, 117))
        );
        assert_eq!(
            explicit_endpoint_ip("10.0.0.1:0"),
            Some(Ipv4Addr::new(10, 0, 0, 1))
        );
        // Non-endpoint serials.
        assert_eq!(explicit_endpoint_ip("emulator-5554"), None);
        assert_eq!(explicit_endpoint_ip("adb-x._adb-tls-connect._tcp"), None);
        assert_eq!(explicit_endpoint_ip("[::1]:5555"), None);
        assert_eq!(explicit_endpoint_ip("host:notaport"), None);
        assert_eq!(explicit_endpoint_ip(""), None);

        assert!(mdns_name_matches("adb-x", "adb-x"));
        assert!(mdns_name_matches("adb-x.local", "adb-x"));
        assert!(mdns_name_matches("adb-x.local.", "adb-x"));
        assert!(!mdns_name_matches("adb-y", "adb-x"));
        assert!(!mdns_name_matches("adb-x2", "adb-x"));
    }

    #[test]
    fn disconnect_mdns_duplicates_drops_alias_for_same_ip() {
        let fake = FakeAdb::start_with(vec![
            FakeDevice::ready("192.168.5.117:5555"),
            FakeDevice {
                serial: "adb-bf0cc339-36xZEv._adb-tls-connect._tcp".to_string(),
                state: "device".to_string(),
                product: Some("OnePlus6T".to_string()),
                model: Some("ONEPLUS_A6013".to_string()),
                device_codename: Some("OnePlus6T".to_string()),
                transport_id: 0,
            },
        ]);
        fake.set_mdns_services(Some(
            "adb-bf0cc339-36xZEv\t_adb-tls-connect._tcp\t192.168.5.117:40337\n".to_string(),
        ));
        let mgr = AdbManager::new().unwrap();

        let devices = mgr.list_devices().unwrap();
        assert_eq!(devices.len(), 2);

        let dropped = mgr.disconnect_mdns_duplicates(&devices);
        assert_eq!(
            dropped,
            vec!["adb-bf0cc339-36xZEv._adb-tls-connect._tcp".to_string()]
        );

        // The transport is really gone from the (fake) adb server.
        let remaining = mgr.list_devices().unwrap();
        assert_eq!(remaining.len(), 1);
        assert_eq!(remaining[0].serial, "192.168.5.117:5555");
    }

    #[test]
    fn disconnect_mdns_duplicates_keeps_reachable_mdns_alias() {
        // Live OnePlus regression: Bonjour had both the stale original
        // instance and the conflict-renamed `" (2)"` instance for one phone.
        // The stale advertisement's port was closed; the conflict-renamed
        // service was the endpoint wireless debugging actually listened on.
        let listener = std::net::TcpListener::bind((Ipv4Addr::LOCALHOST, 0)).unwrap();
        let open_port = listener.local_addr().unwrap().port();
        let closed_port = {
            let temporary = std::net::TcpListener::bind((Ipv4Addr::LOCALHOST, 0)).unwrap();
            let port = temporary.local_addr().unwrap().port();
            drop(temporary);
            port
        };
        let unnumbered = "adb-bf0cc339-36xZEv._adb-tls-connect._tcp";
        let conflicted = "adb-bf0cc339-36xZEv (2)._adb-tls-connect._tcp";
        let fake = FakeAdb::start_with(vec![
            FakeDevice::ready(unnumbered),
            FakeDevice::ready(conflicted),
        ]);
        fake.set_mdns_services(Some(format!(
            "adb-bf0cc339-36xZEv\t_adb-tls-connect._tcp\t127.0.0.1:{closed_port}\n\
             adb-bf0cc339-36xZEv (2)\t_adb-tls-connect._tcp\t127.0.0.1:{open_port}\n"
        )));
        let mgr = AdbManager::new().unwrap();
        let devices = mgr.list_devices().unwrap();
        assert_eq!(devices.len(), 2, "{devices:?}");

        let dropped = mgr.disconnect_mdns_duplicates(&devices);
        assert_eq!(dropped, vec![unnumbered.to_string()]);
        drop(listener);

        let remaining = mgr.list_devices().unwrap();
        assert_eq!(remaining.len(), 1);
        assert_eq!(remaining[0].serial, conflicted);
    }

    #[test]
    fn disconnect_mdns_duplicates_keeps_mdns_aliases_when_no_endpoint_is_reachable() {
        // Reachability is the only evidence which of two online mDNS
        // transports adb can re-establish. When neither advertisement
        // accepts TCP, disconnecting one would be guesswork — keep both.
        let closed_a = {
            let temporary = std::net::TcpListener::bind((Ipv4Addr::LOCALHOST, 0)).unwrap();
            let port = temporary.local_addr().unwrap().port();
            drop(temporary);
            port
        };
        let closed_b = {
            let temporary = std::net::TcpListener::bind((Ipv4Addr::LOCALHOST, 0)).unwrap();
            let port = temporary.local_addr().unwrap().port();
            drop(temporary);
            port
        };
        let first = "adb-phone-one._adb-tls-connect._tcp";
        let second = "adb-phone-one (2)._adb-tls-connect._tcp";
        let fake = FakeAdb::start_with(vec![FakeDevice::ready(first), FakeDevice::ready(second)]);
        fake.set_mdns_services(Some(format!(
            "adb-phone-one\t_adb-tls-connect._tcp\t127.0.0.1:{closed_a}\n\
             adb-phone-one (2)\t_adb-tls-connect._tcp\t127.0.0.1:{closed_b}\n"
        )));
        let mgr = AdbManager::new().unwrap();
        let devices = mgr.list_devices().unwrap();
        assert_eq!(
            mgr.disconnect_mdns_duplicates(&devices),
            Vec::<String>::new()
        );
        assert_eq!(mgr.list_devices().unwrap().len(), 2);
    }

    #[test]
    fn disconnect_mdns_duplicates_keeps_mismatched_ip() {
        let fake = FakeAdb::start_with(vec![
            FakeDevice::ready("192.168.5.117:5555"),
            FakeDevice {
                serial: "adb-bf0cc339-36xZEv._adb-tls-connect._tcp".to_string(),
                state: "device".to_string(),
                product: None,
                model: None,
                device_codename: None,
                transport_id: 0,
            },
        ]);
        // mDNS service resolves to a DIFFERENT phone's IP.
        fake.set_mdns_services(Some(
            "adb-bf0cc339-36xZEv\t_adb-tls-connect._tcp\t10.9.9.9:40337\n".to_string(),
        ));
        let mgr = AdbManager::new().unwrap();
        let devices = mgr.list_devices().unwrap();
        assert_eq!(
            mgr.disconnect_mdns_duplicates(&devices),
            Vec::<String>::new()
        );
        assert_eq!(mgr.list_devices().unwrap().len(), 2);
    }

    #[test]
    fn disconnect_mdns_duplicates_keeps_when_explicit_offline() {
        let fake = FakeAdb::start_with(vec![
            // Explicit endpoint exists but is offline — the mDNS link is
            // the only working path and must be kept.
            FakeDevice {
                serial: "192.168.5.117:5555".to_string(),
                state: "offline".to_string(),
                product: None,
                model: None,
                device_codename: None,
                transport_id: 0,
            },
            FakeDevice {
                serial: "adb-bf0cc339-36xZEv._adb-tls-connect._tcp".to_string(),
                state: "device".to_string(),
                product: None,
                model: None,
                device_codename: None,
                transport_id: 0,
            },
        ]);
        fake.set_mdns_services(Some(
            "adb-bf0cc339-36xZEv\t_adb-tls-connect._tcp\t192.168.5.117:40337\n".to_string(),
        ));
        let mgr = AdbManager::new().unwrap();
        let devices = mgr.list_devices().unwrap();
        assert_eq!(
            mgr.disconnect_mdns_duplicates(&devices),
            Vec::<String>::new()
        );
        assert_eq!(mgr.list_devices().unwrap().len(), 2);
    }

    #[test]
    fn mdns_duplicate_planner_edge_cases() {
        fn device(serial: &str) -> AdbDevice {
            AdbDevice {
                serial: serial.to_string(),
                state: "device".to_string(),
                product: None,
                model: None,
                device: None,
            }
        }
        fn service(name: &str, port: u16) -> MdnsService {
            MdnsService {
                name: name.to_string(),
                reg_type: "_adb-tls-connect._tcp".to_string(),
                addr: SocketAddrV4::new(Ipv4Addr::LOCALHOST, port),
            }
        }

        let missing_service = device("adb-missing._adb-tls-connect._tcp");
        assert_eq!(
            plan_mdns_duplicate_disconnects(&[missing_service], &[], |_| true),
            Vec::<String>::new()
        );

        let canonical_serial = "adb-plan._adb-tls-connect._tcp";
        let conflicted_serial = "adb-plan (2)._adb-tls-connect._tcp";
        let devices = vec![device(canonical_serial), device(conflicted_serial)];
        let services = vec![service("adb-plan", 41001), service("adb-plan (2)", 41002)];
        let dropped = plan_mdns_duplicate_disconnects(&devices, &services, |_| true);
        assert_eq!(dropped, vec![conflicted_serial.to_string()]);

        let tie_devices = vec![
            device("adb-plan (3)._adb-tls-connect._tcp"),
            device("adb-plan (2)._adb-tls-connect._tcp"),
        ];
        let tie_services = vec![
            service("adb-plan (3)", 42013),
            service("adb-plan (2)", 42012),
        ];
        assert_eq!(
            plan_mdns_duplicate_disconnects(&tie_devices, &tie_services, |_| true),
            vec!["adb-plan (3)._adb-tls-connect._tcp".to_string()],
            "equal conflict-suffix ranks must fall back to deterministic serial ordering"
        );
    }

    #[test]
    fn track_devices_streams_frames_then_errors_on_close() {
        let fake = FakeAdb::start_with(vec![FakeDevice::ready("emu-track")]);
        let addr = fake.addr();
        let (tx, rx) = std::sync::mpsc::channel();
        let handle = std::thread::spawn(move || {
            track_devices(addr, move |body| {
                let _ = tx.send(body.to_vec());
            })
        });

        // The fake pushes its device list immediately on subscribe.
        let body = rx
            .recv_timeout(Duration::from_secs(10))
            .expect("first track-devices frame");
        let text = String::from_utf8_lossy(&body);
        assert!(text.contains("emu-track\tdevice"), "{text}");

        // Dropping the fake closes the socket → the stream errors → the
        // watcher loop treats it as "reconnect".
        drop(fake);
        let result = handle.join().expect("track_devices thread");
        assert!(result.is_err(), "closed stream must surface an error");
    }

    #[test]
    fn list_devices_reports_wire_read_failure() {
        let _lock = crate::testutil::fake_adb_lock();
        let mgr = AdbManager::new().unwrap();
        let server = scripted_adb_server(b"");
        let err = mgr.list_devices().expect_err("a closed wire must fail");
        assert!(err.contains("list_devices:"), "{err}");
        server.join().unwrap();

        let server = scripted_adb_server(b"");
        let err = mgr.mdns_services().expect_err("a closed wire must fail");
        assert!(err.contains("mdns services:"), "{err}");
        server.join().unwrap();
        crate::testutil::set_adb_addr_override(None);
    }

    #[test]
    fn disconnect_mdns_duplicates_survives_disconnect_and_listing_failures() {
        fn device(serial: &str) -> AdbDevice {
            AdbDevice {
                serial: serial.to_string(),
                state: "device".to_string(),
                product: None,
                model: None,
                device: None,
            }
        }
        fn service(name: &str, port: u16) -> MdnsService {
            MdnsService {
                name: name.to_string(),
                reg_type: "_adb-tls-connect._tcp".to_string(),
                addr: SocketAddrV4::new(Ipv4Addr::LOCALHOST, port),
            }
        }

        let canonical_listener = std::net::TcpListener::bind((Ipv4Addr::LOCALHOST, 0)).unwrap();
        let conflicted_listener = std::net::TcpListener::bind((Ipv4Addr::LOCALHOST, 0)).unwrap();
        let canonical_port = canonical_listener.local_addr().unwrap().port();
        let conflicted_port = conflicted_listener.local_addr().unwrap().port();
        let dead = DeadAdb::new();
        let mgr = AdbManager::new().unwrap();
        let devices = vec![
            device("adb-drop._adb-tls-connect._tcp"),
            device("adb-drop (2)._adb-tls-connect._tcp"),
        ];
        let services = vec![
            service("adb-drop", canonical_port),
            service("adb-drop (2)", conflicted_port),
        ];
        assert_eq!(
            mgr.disconnect_mdns_duplicates_with_services(&devices, &services),
            Vec::<String>::new()
        );
        assert_eq!(
            mgr.disconnect_mdns_duplicates(&devices),
            Vec::<String>::new()
        );
        drop(dead);
        drop(conflicted_listener);
        drop(canonical_listener);
    }

    #[test]
    fn track_devices_rejects_bad_envelopes_and_skips_empty_frames() {
        fn scripted_server(script: &'static [u8]) -> (SocketAddrV4, std::thread::JoinHandle<()>) {
            let listener = std::net::TcpListener::bind((Ipv4Addr::LOCALHOST, 0)).unwrap();
            let addr =
                SocketAddrV4::new(Ipv4Addr::LOCALHOST, listener.local_addr().unwrap().port());
            let server = std::thread::spawn(move || {
                let (mut stream, _) = listener.accept().unwrap();
                let mut buf = [0u8; 64];
                let _ = stream.read(&mut buf);
                let _ = stream.write_all(script);
            });
            (addr, server)
        }

        let (addr, server) = scripted_server(b"");
        let err = track_devices(addr, |_| {}).unwrap_err();
        assert!(err.contains("track-devices:"), "{err}");
        server.join().unwrap();

        let (addr, server) = scripted_server(b"FAIL0003bad");
        let err = track_devices(addr, |_| {}).unwrap_err();
        assert_eq!(err, "track-devices: bad");
        server.join().unwrap();

        let (addr, server) = scripted_server(b"OKAY0000");
        let err =
            track_devices(addr, |_| panic!("empty frames must not be forwarded")).unwrap_err();
        assert!(err.contains("track-devices:"), "{err}");
        server.join().unwrap();
    }

    #[test]
    fn shell_ok_err_and_serial_variants() {
        let fake = FakeAdb::start_with(vec![FakeDevice::ready("emu")]);
        fake.shell_text("echo hi", "hello\n");
        fake.on_shell(Some("emu"), "badcmd", ShellReply::fail("device offline"));
        fake.on_shell(
            Some("emu"),
            "bin",
            ShellReply::bytes(vec![0x66, 0x80, 0x6f]),
        );
        let mgr = AdbManager::new().unwrap();

        // Explicit serial, success.
        let r = mgr.shell(Some("emu"), "echo hi");
        assert!(r.success, "{:?}", r.error);
        assert_eq!(r.output.as_deref(), Some("hello\n"));

        // Autodetect serial (None) still works.
        let r = mgr.shell(None, "echo hi");
        assert!(r.success, "{:?}", r.error);

        // Request-level FAIL from the device.
        let r = mgr.shell(Some("emu"), "badcmd");
        assert!(!r.success);
        assert!(r.error.unwrap().contains("shell:"));

        // Unknown serial → transport selection fails.
        let r = mgr.shell(Some("nope"), "echo hi");
        assert!(!r.success);

        // >80-char command exercises the net_brief truncation arm.
        let long_cmd = format!("echo {}", "y".repeat(100));
        let r = mgr.shell(Some("emu"), &long_cmd);
        assert!(r.success, "{:?}", r.error);

        // Invalid UTF-8 stdout goes through the lossy conversion.
        let r = mgr.shell(Some("emu"), "bin");
        assert!(r.success, "{:?}", r.error);
        assert!(r.output.unwrap().contains('\u{FFFD}'));
    }

    #[test]
    fn shell_bytes_ok_and_err() {
        let fake = FakeAdb::start_with(vec![FakeDevice::ready("emu")]);
        fake.shell_text("cat /x", "raw-bytes");
        fake.on_shell(Some("emu"), "badbytes", ShellReply::fail("nope"));
        let mgr = AdbManager::new().unwrap();

        let out = mgr.shell_bytes(Some("emu"), "cat /x").unwrap();
        assert_eq!(out, b"raw-bytes");

        let err = mgr.shell_bytes(Some("emu"), "badbytes").unwrap_err();
        assert!(err.contains("shell:"), "{err}");
    }

    #[test]
    fn push_pull_install_uninstall() {
        let fake = FakeAdb::start_with(vec![FakeDevice::ready("emu")]);
        let mgr = AdbManager::new().unwrap();

        // push — success
        let local = temp_path("push.bin");
        std::fs::write(&local, b"push-data").unwrap();
        let r = mgr.push(
            Some("emu"),
            local.to_str().unwrap(),
            "/data/local/tmp/x.bin",
        );
        assert!(r.success, "{:?}", r.error);
        assert_eq!(
            fake.pushed_file("/data/local/tmp/x.bin").as_deref(),
            Some(&b"push-data"[..])
        );

        // push — local file cannot be opened
        let r = mgr.push(Some("emu"), "/definitely/missing/file.bin", "/data/x");
        assert!(!r.success);
        assert!(r.error.unwrap().contains("Failed to open local file"));

        // push — device-side failure (unknown serial → transport error)
        let r = mgr.push(Some("nope"), local.to_str().unwrap(), "/data/x");
        assert!(!r.success);

        // pull — success
        fake.seed_file("/sdcard/in.txt", b"pull-data");
        let out = temp_path("pull.bin");
        let r = mgr.pull(Some("emu"), "/sdcard/in.txt", out.to_str().unwrap());
        assert!(r.success, "{:?}", r.error);
        assert_eq!(std::fs::read(&out).unwrap(), b"pull-data");

        // pull — local file cannot be created (missing parent dir)
        let bad_local = std::env::temp_dir()
            .join("adb_mgr_no_such_dir_xyz")
            .join("out.bin");
        let r = mgr.pull(Some("emu"), "/sdcard/in.txt", bad_local.to_str().unwrap());
        assert!(!r.success);
        assert!(r.error.unwrap().contains("Failed to create local file"));

        // pull — remote file missing on device
        let out2 = temp_path("pull2.bin");
        let r = mgr.pull(Some("emu"), "/sdcard/missing.bin", out2.to_str().unwrap());
        assert!(!r.success);

        // install — success (needs a real .apk file on disk)
        let apk = temp_path("app.apk");
        std::fs::write(&apk, b"fake-apk-bytes").unwrap();
        let r = mgr.install(Some("emu"), apk.to_str().unwrap());
        assert!(r.success, "{:?}", r.error);

        // install — local APK missing
        let r = mgr.install(Some("emu"), "/definitely/missing/app.apk");
        assert!(!r.success);

        // uninstall — success and failure
        let r = mgr.uninstall(Some("emu"), "com.example.app");
        assert!(r.success, "{:?}", r.error);
        let r = mgr.uninstall(Some("nope"), "com.example.app");
        assert!(!r.success);

        let _ = std::fs::remove_file(&local);
        let _ = std::fs::remove_file(&out);
        let _ = std::fs::remove_file(&out2);
        let _ = std::fs::remove_file(&apk);
    }

    #[test]
    fn framebuffer_err_then_ok() {
        let fake = FakeAdb::start_with(vec![FakeDevice::ready("emu")]);
        let mgr = AdbManager::new().unwrap();
        // Nothing programmed → the fake answers a bogus framebuffer version.
        let err = mgr.framebuffer(Some("emu")).unwrap_err();
        assert!(err.starts_with("framebuffer:"), "{err}");

        fake.set_framebuffer(2, 2, vec![255u8; 2 * 2 * 4]);
        let img = mgr.framebuffer(Some("emu")).unwrap();
        assert_eq!(img.width(), 2);
        assert_eq!(img.height(), 2);
    }

    #[test]
    fn forward_and_reverse_ports() {
        let fake = FakeAdb::start_with(vec![FakeDevice::ready("emu")]);
        let mgr = AdbManager::new().unwrap();

        let r = mgr.forward_port(Some("emu"), "localabstract:test", "tcp:1234");
        assert!(r.success, "{:?}", r.error);
        assert!(fake.saw_request("host:forward:localabstract:test;tcp:1234"));

        let r = mgr.forward_port(Some("nope"), "localabstract:x", "tcp:1");
        assert!(!r.success);

        let r = mgr.forward_remove(Some("emu"), "localabstract:test");
        assert!(r.success, "{:?}", r.error);

        let r = mgr.forward_remove(Some("nope"), "localabstract:x");
        assert!(!r.success);

        let r = mgr.reverse_port(Some("emu"), "tcp:8080", "tcp:9090");
        assert!(r.success, "{:?}", r.error);
        assert!(fake.saw_request("reverse:forward:tcp:8080;tcp:9090"));

        let r = mgr.reverse_port(Some("nope"), "tcp:1", "tcp:2");
        assert!(!r.success);

        let r = mgr.reverse_remove(Some("emu"), "tcp:8080");
        assert!(r.success, "{:?}", r.error);

        let r = mgr.reverse_remove(Some("nope"), "tcp:1");
        assert!(!r.success);
    }

    #[test]
    fn remote_connect_disconnect_and_pair() {
        let fake = FakeAdb::start_with(vec![FakeDevice::ready("emu")]);
        let mgr = AdbManager::new().unwrap();

        // Host validation failures (no ADB traffic needed).
        let r = mgr.remote_connect("bad host!", 5555);
        assert!(!r.success);
        assert!(r.error.unwrap().contains("Invalid host"));
        let r = mgr.remote_connect("999.1.1.1", 5555);
        assert!(!r.success);
        assert!(r.error.unwrap().contains("Invalid IPv4"));
        let r = mgr.remote_disconnect("example.com", 5555);
        assert!(!r.success);
        assert!(r.error.unwrap().contains("Invalid IPv4"));
        let r = mgr.pair("bad_host", 5555, "1234");
        assert!(!r.success);
        assert!(r.error.unwrap().contains("Invalid host"));
        // Passes the host-charset check but is not a valid IPv4 address.
        let r = mgr.pair("999.1.1.1", 5555, "1234");
        assert!(!r.success);
        assert!(r.error.unwrap().contains("Invalid IPv4"));

        // Happy paths — the fake registers devices like real `adb connect`.
        let r = mgr.remote_connect("10.0.0.9", 5555);
        assert!(r.success, "{:?}", r.error);
        assert!(fake.saw_request("host:connect:10.0.0.9:5555"));
        assert_eq!(fake.device_count(), 2);

        let r = mgr.remote_disconnect("10.0.0.9", 5555);
        assert!(r.success, "{:?}", r.error);
        assert!(fake.saw_request("host:disconnect:10.0.0.9:5555"));

        let r = mgr.pair("10.0.0.10", 5556, "123456");
        assert!(r.success, "{:?}", r.error);
        assert!(fake.saw_request("host:pair:123456:10.0.0.10:5556"));
    }

    #[test]
    fn remote_connect_error_reply() {
        let fake = FakeAdb::start_with(vec![FakeDevice::ready("emu")]);
        fake.set_connect_reply(Some("cannot connect to 10.0.0.1:1".to_string()));
        let mgr = AdbManager::new().unwrap();
        let r = mgr.remote_connect("10.0.0.1", 1);
        assert!(!r.success);
        assert!(r.error.unwrap().contains("connect"));
    }

    #[test]
    fn host_commands_ok_then_kill() {
        let fake = FakeAdb::start_with(vec![FakeDevice::ready("emu")]);
        let mgr = AdbManager::new().unwrap();

        let r = mgr.reconnect_offline();
        assert!(r.success, "{:?}", r.error);
        assert!(fake.saw_request("host:reconnect-offline"));

        // host:kill shuts the whole fake server down — keep it last.
        let r = mgr.kill_server();
        assert!(r.success, "{:?}", r.error);
    }

    #[test]
    fn host_commands_dead_server_errors() {
        let dead = DeadAdb::new();
        let mgr = AdbManager::new().unwrap();
        assert!(!mgr.remote_disconnect("10.0.0.1", 1).success);
        assert!(!mgr.pair("10.0.0.1", 1, "1234").success);
        assert!(!mgr.reconnect_offline().success);
        assert!(!mgr.kill_server().success);
        drop(dead);
    }

    #[test]
    fn start_server_ok_paths() {
        let _fake = FakeAdb::start_with(vec![FakeDevice::ready("emu")]);
        let mgr = AdbManager::new().unwrap();

        // `adb_path: None` looks up `adb` on PATH (may be absent — the fake
        // still answers the version probe either way).
        let r = mgr.start_server(None);
        assert!(r.success, "{:?}", r.error);

        // Explicit (bogus) path — spawn fails, version probe still succeeds.
        let r = mgr.start_server(Some(std::path::Path::new("definitely-not-adb")));
        assert!(r.success, "{:?}", r.error);
    }

    #[test]
    fn start_server_err_when_version_fails() {
        let fake = FakeAdb::start_with(vec![FakeDevice::ready("emu")]);
        fake.fail_version();
        let mgr = AdbManager::new().unwrap();
        let r = mgr.start_server(None);
        assert!(!r.success);
        assert!(r.error.unwrap().contains("failed to start"));
    }

    #[test]
    fn start_server_failure_message_covers_both_arms() {
        // No spawn error — the probe failed although (or after) the launch
        // itself succeeded: the operator gets the generic repair hint.
        assert_eq!(
            start_server_failure_message(None),
            "ADB server failed to start — check ANDROID_HOME and adb binary"
        );
        // A spawn error is forwarded verbatim — it names the actual cause
        // (missing binary, permission failure) instead of the generic hint.
        let spawn_error = adb_client::RustADBError::ADBRequestFailed("spawn exploded".to_string());
        assert_eq!(
            start_server_failure_message(Some(spawn_error)),
            "ADB server failed to start: ADB request failed - spawn exploded"
        );
    }

    #[test]
    fn shell_result_override_hook() {
        let _fake = FakeAdb::start_with(vec![FakeDevice::ready("emu")]);
        let mgr = AdbManager::new().unwrap();
        // A success result that also carries an error — unreachable through
        // the real protocol; tools surface `error` as a `warning`.
        adb_shell_result_next(
            "emu",
            AdbResult {
                success: true,
                output: Some("warn-out".to_string()),
                error: Some("warn-err".to_string()),
            },
        );
        let r = mgr.shell(Some("emu"), "anything");
        assert!(r.success);
        assert_eq!(r.output.as_deref(), Some("warn-out"));
        assert_eq!(r.error.as_deref(), Some("warn-err"));
    }

    #[test]
    fn validate_package_name_cases() {
        assert!(validate_package_name("").is_err());
        assert!(validate_package_name("com.example_app").is_ok());
        assert!(validate_package_name("bad-name").is_err());
        assert!(validate_package_name("bad name").is_err());
        assert!(validate_package_name("bad;name").is_err());
    }

    /// Drop a fake `adb` binary into `dir` (executable on unix so `which`
    /// accepts it on the PATH branch).
    fn write_fake_adb(dir: &std::path::Path) -> std::path::PathBuf {
        #[cfg(windows)]
        let name = "adb.exe";
        #[cfg(not(windows))]
        let name = "adb";
        let path = dir.join(name);
        std::fs::write(&path, b"#!/bin/sh\nexit 0\n").unwrap();
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            std::fs::set_permissions(&path, std::fs::Permissions::from_mode(0o755)).unwrap();
        }
        path
    }

    #[test]
    #[cfg_attr(miri, ignore = "which::which uses libc::access, unsupported by Miri")]
    fn adb_binary_path_prefers_path_then_none() {
        let mut env = EnvGuard::new();
        let dir = tempfile::tempdir().unwrap();
        // Empty PATH + SDK env pointing at the same empty dir → no adb
        // anywhere (covers the `is_file` miss and the no-SDK arms).
        env.set("PATH", dir.path().to_str().unwrap());
        env.set("ANDROID_HOME", dir.path().to_str().unwrap());
        env.set("ANDROID_SDK_ROOT", dir.path().to_str().unwrap());
        assert_eq!(adb_binary_path(), None);

        // adb on PATH wins over everything else.
        let adb = write_fake_adb(dir.path());
        assert_eq!(adb_binary_path().as_deref(), Some(adb.as_path()));
    }

    #[test]
    #[cfg_attr(miri, ignore = "which::which uses libc::access, unsupported by Miri")]
    fn adb_binary_path_falls_back_to_sdk_platform_tools() {
        let mut env = EnvGuard::new();
        let dir = tempfile::tempdir().unwrap();
        // PATH holds only the (adb-less) tempdir → `which` misses.
        env.set("PATH", dir.path().to_str().unwrap());
        let sdk = dir.path().join("sdk");
        let platform_tools = sdk.join("platform-tools");
        std::fs::create_dir_all(&platform_tools).unwrap();
        env.set("ANDROID_HOME", sdk.to_str().unwrap());
        env.set("ANDROID_SDK_ROOT", sdk.to_str().unwrap());
        // platform-tools exists but has no adb yet → still None.
        assert_eq!(adb_binary_path(), None);

        let adb = write_fake_adb(&platform_tools);
        assert_eq!(adb_binary_path().as_deref(), Some(adb.as_path()));
    }

    // ---------- raw-wire host commands (pair / mdns) ----------

    #[test]
    fn parse_mdns_services_parses_skips_and_compares() {
        let body = "adb-pixel\t_adb-tls-connect._tcp\t10.0.0.5:5555\n\
                    bad-line\n\
                    \n\
                    studio-abc\t_adb-tls-pairing._tcp\t[fe80::1]:37000\n\
                    padded\t_adb-tls-connect._tcp\t 10.0.0.6:37001 \n";
        let services = parse_mdns_services(body);
        assert_eq!(services.len(), 2);
        assert_eq!(
            services[0],
            MdnsService {
                name: "adb-pixel".to_string(),
                reg_type: "_adb-tls-connect._tcp".to_string(),
                addr: SocketAddrV4::new(Ipv4Addr::new(10, 0, 0, 5), 5555),
            }
        );
        // Whitespace around the endpoint is tolerated.
        assert_eq!(services[1].addr.ip(), &Ipv4Addr::new(10, 0, 0, 6));
        assert!(format!("{:?}", services[0]).contains("adb-pixel"));

        assert_eq!(parse_mdns_services(""), Vec::new());
    }

    /// Run [`wire_read_frame`] against a one-shot listener that writes
    /// `script` and closes. Returns the parse result.
    /// `rustfmt::skip`: the `accept` Err arm can't be triggered
    /// deterministically (the caller always connects successfully) —
    /// one line lets the covered arm's region cover it.
    #[rustfmt::skip]
    fn frame_case(script: &[u8], okay_body: OkayBody) -> std::io::Result<WireReply> {
        let listener = std::net::TcpListener::bind((Ipv4Addr::LOCALHOST, 0)).unwrap();
        let addr = listener.local_addr().unwrap();
        let script = script.to_vec();
        std::thread::spawn(move || {
            if let Ok((mut s, _)) = listener.accept() { let _ = s.write_all(&script); }
        });
        let mut stream = TcpStream::connect(addr).unwrap();
        wire_read_frame(&mut stream, okay_body, Duration::from_secs(5))
    }

    #[test]
    fn wire_read_frame_status_and_body_variants() {
        // Bare OKAY when the contract says no body follows.
        let reply = frame_case(b"OKAY", OkayBody::Bare).unwrap();
        assert!(reply.ok);
        assert_eq!(reply.body, b"");

        // FAIL always carries a length-prefixed body — even under `Bare`.
        let reply = frame_case(b"FAIL0003bad", OkayBody::Bare).unwrap();
        assert!(!reply.ok);
        assert_eq!(reply.body, b"bad");

        // OKAY + length-prefixed body.
        let reply = frame_case(b"OKAY0004data", OkayBody::WithBody).unwrap();
        assert!(reply.ok);
        assert_eq!(reply.body, b"data");

        // Zero-length body parses to an empty Vec.
        let reply = frame_case(b"OKAY0000", OkayBody::WithBody).unwrap();
        assert!(reply.ok);
        assert_eq!(reply.body, b"");
    }

    #[test]
    fn wire_read_frame_malformed_replies() {
        // Unknown status word.
        let err = frame_case(b"XXXX0000", OkayBody::WithBody).unwrap_err();
        assert!(
            err.to_string().contains("unexpected ADB status word"),
            "{err}"
        );

        // Non-UTF8 length bytes.
        let err = frame_case(b"OKAY\xff\xff\xff\xff", OkayBody::WithBody).unwrap_err();
        assert!(err.to_string().contains("non-UTF8 length prefix"), "{err}");

        // Non-hex length bytes.
        let err = frame_case(b"OKAYzzzz", OkayBody::WithBody).unwrap_err();
        assert!(err.to_string().contains("non-hex length prefix"), "{err}");

        // Declared length is always 4 hex chars (≤65535) — but a body
        // shorter than declared still hits EOF mid-read.
        assert!(frame_case(b"OKAY0004ab", OkayBody::WithBody).is_err());
        // Immediate EOF before the status word.
        assert!(frame_case(b"", OkayBody::WithBody).is_err());
    }

    #[rustfmt::skip]
    fn pair_frame_case(script: &[u8]) -> std::io::Result<WireReply> {
        let listener = std::net::TcpListener::bind((Ipv4Addr::LOCALHOST, 0)).unwrap();
        let addr = listener.local_addr().unwrap();
        let script = script.to_vec();
        std::thread::spawn(move || {
            if let Ok((mut s, _)) = listener.accept() { let _ = s.write_all(&script); }
        });
        let mut stream = TcpStream::connect(addr).unwrap();
        wire_read_pair_result_frame(&mut stream, Duration::from_secs(5))
    }

    #[rustfmt::skip]
    fn data_frame_case(script: &[u8]) -> std::io::Result<Vec<u8>> {
        let listener = std::net::TcpListener::bind((Ipv4Addr::LOCALHOST, 0)).unwrap();
        let addr = listener.local_addr().unwrap();
        let script = script.to_vec();
        std::thread::spawn(move || {
            if let Ok((mut s, _)) = listener.accept() { let _ = s.write_all(&script); }
        });
        let mut stream = TcpStream::connect(addr).unwrap();
        wire_read_data_frame(&mut stream, Duration::from_secs(5))
    }

    #[test]
    fn wire_pair_result_frame_variants() {
        let reply = pair_frame_case(b"OKAY0004data").unwrap();
        assert!(reply.ok);
        assert_eq!(reply.body, b"data");

        let err = pair_frame_case(b"\xff\xff\xff\xff").unwrap_err();
        assert!(
            err.to_string().contains("non-UTF8 pair result prefix"),
            "{err}"
        );
    }

    #[test]
    fn wire_data_frame_rejects_malformed_lengths() {
        let err = data_frame_case(b"\xff\xff\xff\xff").unwrap_err();
        assert!(err.to_string().contains("non-UTF8 length prefix"), "{err}");

        let err = data_frame_case(b"zzzz").unwrap_err();
        assert!(err.to_string().contains("non-hex length prefix"), "{err}");
    }

    #[test]
    fn wire_send_dead_addr_and_roundtrip() {
        let _lock = crate::testutil::fake_adb_lock();
        crate::testutil::set_adb_addr_override(Some(SocketAddrV4::new(Ipv4Addr::LOCALHOST, 1)));
        assert!(wire_send("host:version", Duration::from_millis(500)).is_err());

        let listener = std::net::TcpListener::bind((Ipv4Addr::LOCALHOST, 0)).unwrap();
        let addr = SocketAddrV4::new(Ipv4Addr::LOCALHOST, listener.local_addr().unwrap().port());
        crate::testutil::set_adb_addr_override(Some(addr));
        let server = std::thread::spawn(move || {
            let (mut s, _) = listener.accept().unwrap();
            let mut buf = [0u8; 64];
            let n = s.read(&mut buf).unwrap();
            // `{4 ASCII hex}{command}` framing on the wire.
            assert_eq!(&buf[..n], b"000Chost:version");
            s.write_all(b"OKAY0003abc").unwrap();
        });
        let mut stream = wire_send("host:version", Duration::from_secs(5)).unwrap();
        let reply =
            wire_read_frame(&mut stream, OkayBody::WithBody, Duration::from_secs(5)).unwrap();
        assert!(reply.ok);
        assert_eq!(reply.body, b"abc");
        server.join().unwrap();
        crate::testutil::set_adb_addr_override(None);
    }

    #[test]
    fn pair_rejects_bad_codes() {
        let _dead = DeadAdb::new();
        let mgr = AdbManager::new().unwrap();
        for code in ["", "ab:cd", "a b", "new\nline"] {
            let r = mgr.pair("10.0.0.1", 37000, code);
            assert!(!r.success, "code {code:?} should be rejected");
            assert!(
                r.error.unwrap().contains("Invalid pairing code"),
                "code {code:?}"
            );
        }
    }

    #[test]
    fn pair_two_stage_failures() {
        let fake = FakeAdb::start();
        let mgr = AdbManager::new().unwrap();

        // Stage-2 FAIL — the request was accepted but pairing failed (the
        // response shape adb_client 3.2.3 mis-parsed as a hex length).
        fake.set_pair_reply(Some(Err(
            "Failed: Unable to start pairing client.".to_string()
        )));
        let r = mgr.pair("10.0.0.5", 37000, "999888");
        assert!(!r.success);
        assert_eq!(
            r.error.as_deref(),
            Some("pair: Failed: Unable to start pairing client.")
        );

        // Stage-1 FAIL — the server rejected the request envelope outright.
        fake.set_pair_request_fail(Some("pair service unavailable".to_string()));
        let r = mgr.pair("10.0.0.5", 37000, "999888");
        assert!(!r.success);
        assert_eq!(r.error.as_deref(), Some("pair: pair service unavailable"));
    }

    /// Accept one connection, consume its request, write `script` and close.
    /// Serves pair-stage replies FakeAdb (always protocol-well-formed) cannot
    /// produce — e.g. a truncated or non-ADB frame mid-exchange.
    fn scripted_adb_server(script: &'static [u8]) -> std::thread::JoinHandle<()> {
        let listener = std::net::TcpListener::bind((Ipv4Addr::LOCALHOST, 0)).unwrap();
        let addr = SocketAddrV4::new(Ipv4Addr::LOCALHOST, listener.local_addr().unwrap().port());
        crate::testutil::set_adb_addr_override(Some(addr));
        std::thread::spawn(move || {
            let (mut s, _) = listener.accept().unwrap();
            let mut buf = [0u8; 64];
            let _ = s.read(&mut buf);
            let _ = s.write_all(script);
        })
    }

    #[test]
    fn pair_stage_read_errors() {
        let _lock = crate::testutil::fake_adb_lock();
        let mgr = AdbManager::new().unwrap();

        // Stage-1 read failure — the envelope reply isn't a status word.
        let server = scripted_adb_server(b"JUNK");
        let r = mgr.pair("10.0.0.5", 37000, "999888");
        assert!(!r.success);
        assert!(
            r.error.unwrap().contains("unexpected ADB status word"),
            "stage-1"
        );
        server.join().unwrap();

        // Stage-2 read failure — envelope OKAY, result frame malformed.
        let server = scripted_adb_server(b"OKAYJUNK");
        let r = mgr.pair("10.0.0.5", 37000, "999888");
        assert!(!r.success);
        assert!(
            r.error.unwrap().contains("unexpected pair result word"),
            "stage-2"
        );
        server.join().unwrap();

        crate::testutil::set_adb_addr_override(None);
    }

    #[test]
    fn disconnect_serial_validation_and_wire_failures() {
        let _lock = crate::testutil::fake_adb_lock();
        let mgr = AdbManager::new().unwrap();

        for serial in ["", "bad\nserial"] {
            let result = mgr.disconnect_serial(serial);
            assert!(!result.success);
            assert!(
                result
                    .error
                    .as_deref()
                    .is_some_and(|e| e.contains("Invalid serial")),
                "{serial:?}: {:?}",
                result.error
            );
        }

        let server = scripted_adb_server(b"FAIL0003bad");
        let result = mgr.disconnect_serial("adb-x._adb-tls-connect._tcp");
        assert!(!result.success);
        assert_eq!(result.error.as_deref(), Some("disconnect: bad"));
        server.join().unwrap();

        let server = scripted_adb_server(b"");
        let result = mgr.disconnect_serial("adb-x._adb-tls-connect._tcp");
        assert!(!result.success);
        assert!(
            result
                .error
                .as_deref()
                .is_some_and(|e| e.starts_with("disconnect: ")),
            "{:?}",
            result.error
        );
        server.join().unwrap();

        crate::testutil::set_adb_addr_override(None);
    }

    #[test]
    fn result_overrides_restore_slot_on_serial_mismatch() {
        let fake = FakeAdb::start_with(vec![FakeDevice::ready("emu")]);
        let mgr = AdbManager::new().unwrap();

        // An override armed for another serial is put back (not consumed)
        // and the real call goes through; a call on the matching serial
        // consumes it afterwards.
        adb_shell_result_next("wanted", AdbResult::ok("armed".to_string()));
        let _ = mgr.shell(Some("emu"), "echo hi");
        let r = mgr.shell(Some("wanted"), "echo hi");
        assert_eq!(r.output.as_deref(), Some("armed"));

        adb_pull_result_next("wanted", AdbResult::ok("pulled".to_string()));
        let dir = tempfile::tempdir().unwrap();
        let _ = mgr.pull(
            Some("emu"),
            "/remote/x",
            dir.path().join("a").to_str().unwrap(),
        );
        let r = mgr.pull(
            Some("wanted"),
            "/remote/x",
            dir.path().join("b").to_str().unwrap(),
        );
        assert_eq!(r.output.as_deref(), Some("pulled"));
        drop(fake);
    }

    #[test]
    fn mdns_check_and_services() {
        let fake = FakeAdb::start();
        let mgr = AdbManager::new().unwrap();

        let version = mgr.mdns_check().unwrap();
        assert!(version.contains("mdns daemon version"), "{version}");
        assert!(fake.saw_request("host:mdns:check"));

        fake.set_mdns_services(Some(
            "adb-p\t_adb-tls-connect._tcp\t10.0.0.5:5555\nmalformed-line\n".to_string(),
        ));
        let services = mgr.mdns_services().unwrap();
        assert_eq!(services.len(), 1);
        assert_eq!(services[0].name, "adb-p");
        assert_eq!(services[0].addr.port(), 5555);
        assert!(fake.saw_request("host:mdns:services"));

        // Request-level failure reaches both callers.
        fake.set_mdns_fail(Some("mdns unsupported".to_string()));
        let err = mgr.mdns_check().unwrap_err();
        assert!(err.contains("mdns unsupported"), "{err}");
        let err = mgr.mdns_services().unwrap_err();
        assert!(err.contains("mdns unsupported"), "{err}");
        fake.set_mdns_fail(None);
        fake.set_mdns_services(None);

        // Default body is an empty listing.
        assert_eq!(mgr.mdns_services().unwrap(), Vec::new());
    }

    #[test]
    fn mdns_dead_server_errors() {
        let _dead = DeadAdb::new();
        let mgr = AdbManager::new().unwrap();
        assert!(mgr.mdns_check().is_err());
        assert!(mgr.mdns_services().is_err());
    }

    #[test]
    fn mdns_check_wire_read_failure_and_restart_kill_failure() {
        let _lock = crate::testutil::fake_adb_lock();
        let mgr = AdbManager::new().unwrap();

        let server = scripted_adb_server(b"");
        let err = mgr.mdns_check().unwrap_err();
        assert!(err.starts_with("mdns check:"), "{err}");
        server.join().unwrap();
        crate::testutil::set_adb_addr_override(None);

        crate::testutil::set_adb_addr_override(Some(SocketAddrV4::new(Ipv4Addr::LOCALHOST, 1)));
        let result = mgr.restart_server();
        assert!(!result.success);
        crate::testutil::set_adb_addr_override(None);
    }

    #[test]
    fn parse_pair_guid_extracts_bracketed_guid() {
        assert_eq!(
            parse_pair_guid("Successfully paired to 10.0.0.5:37000 [guid=adb-abc123-xY]\n"),
            Some("adb-abc123-xY")
        );
        assert_eq!(
            parse_pair_guid("Successfully paired to 10.0.0.5:37000"),
            None
        );
        assert_eq!(parse_pair_guid("no brackets at all"), None);
        assert_eq!(parse_pair_guid("[guid=]"), None);
        // Unterminated bracket — no closing `]` means no guid.
        assert_eq!(parse_pair_guid("[guid=abc"), None);
    }

    #[test]
    fn classify_pair_failure_variants() {
        use PairFailure as PF;
        assert_eq!(
            classify_pair_failure("pair: Failed: Wrong password or connection was dropped."),
            PF::WrongPasswordOrDropped
        );
        assert_eq!(
            classify_pair_failure("incorrect pairing code"),
            PF::WrongPasswordOrDropped
        );
        assert_eq!(
            classify_pair_failure("pair: Failed: unable to create pairing client."),
            PF::ServerFault
        );
        assert_eq!(
            classify_pair_failure("pair: ADB server unreachable: connection refused"),
            PF::ServerFault
        );
        assert_eq!(
            classify_pair_failure("pair: Failed: Unable to start pairing client."),
            PF::EndpointUnreachable
        );
        assert_eq!(
            classify_pair_failure("unable to connect to 10.0.0.5:37000"),
            PF::EndpointUnreachable
        );
        assert_eq!(
            classify_pair_failure("cannot connect: no route to host"),
            PF::EndpointUnreachable
        );
        assert_eq!(
            classify_pair_failure("connection refused"),
            PF::EndpointUnreachable
        );
        assert_eq!(classify_pair_failure("timed out"), PF::EndpointUnreachable);
        assert_eq!(
            classify_pair_failure("host is down"),
            PF::EndpointUnreachable
        );
        assert_eq!(
            classify_pair_failure("network is unreachable"),
            PF::EndpointUnreachable
        );
        assert_eq!(
            classify_pair_failure("cannot connect to device"),
            PF::EndpointUnreachable
        );
        assert_eq!(
            classify_pair_failure("something completely new"),
            PF::Unknown
        );
    }

    #[test]
    fn server_repair_returns_original_error_when_restart_cannot_verify() {
        let fake = FakeAdb::start();
        // No `survive_kill`: the restart's kill makes the fake unreachable,
        // so `start_server` cannot verify a live server and the repair
        // wrapper must preserve the original server-fault error.
        fake.set_connect_reply(Some(
            "ADB server unreachable: EOF mid-handshake".to_string(),
        ));
        let mgr = AdbManager::new().unwrap();

        let result = adb_with_server_repair(&mgr, |m| m.remote_connect("127.0.0.1", 5555));
        assert!(!result.success);
        let error = result.error.unwrap_or_default();
        assert!(error.contains("ADB server unreachable"), "{error}");
        assert!(fake.saw_request("host:kill"), "repair must attempt restart");
        assert_eq!(
            fake.requests()
                .iter()
                .filter(|r| r.starts_with("host:connect:"))
                .count(),
            1,
            "a failed restart must not produce a second connect attempt"
        );
        drop(fake);
    }

    #[test]
    fn server_fault_classification_narrowed_to_local_causes() {
        // Local server/OS-stack faults — restart is the plausible repair.
        for error in [
            "pair: ADB server unreachable: eof",
            "unable to create pairing client",
            "too many open files",
            "protocol fault (no status)",
            "Operation not permitted",
        ] {
            assert!(
                AdbManager::error_indicates_server_fault(error),
                "{error} should indicate a server fault"
            );
        }
        // Endpoint-level failures — restarting the server would only kill
        // healthy device connections while fixing nothing.
        for error in [
            "unable to connect to 192.168.1.2:37000: No route to host",
            "host is down",
            "network is unreachable",
            "cannot connect to device",
            "incorrect pairing code",
            "Failed: Wrong password or connection was dropped.",
            "Failed: Unable to start pairing client.",
        ] {
            assert!(
                !AdbManager::error_indicates_server_fault(error),
                "{error} must not trigger a destructive server restart"
            );
        }
    }

    /// Build a connect-type mDNS service at `ip:port` named `name`.
    fn connect_svc(name: &str, ip: Ipv4Addr, port: u16) -> MdnsService {
        MdnsService {
            name: name.to_string(),
            reg_type: "_adb-tls-connect._tcp".to_string(),
            addr: SocketAddrV4::new(ip, port),
        }
    }

    /// Probe double for an endpoint that never accepts TCP. Kept as a named
    /// function so tests that must not probe at all do not contain a dead
    /// closure body; the inconclusive-probe test exercises it for real.
    fn closed_probe(_: SocketAddrV4) -> bool {
        false
    }

    #[test]
    fn choose_connect_endpoint_hard_filters_to_paired_ip() {
        let phone = Ipv4Addr::new(192, 168, 5, 117);
        let stranger = Ipv4Addr::new(192, 168, 5, 99);
        let now = Instant::now();
        // A probe that reports every endpoint closed doubles as an oracle:
        // if a single eligible candidate is probed unnecessarily, the
        // candidate disappears and the final assertion below fails.
        let probes = closed_probe;

        // Only a foreign device advertises — no suggestion, ever. This is
        // the defect the old `reduce` had: it fell back to the *first*
        // connect service on the LAN.
        let services = vec![connect_svc("adb-stranger", stranger, 5555)];
        assert_eq!(
            choose_connect_endpoint(&services, &HashMap::default(), phone, None, now, probes),
            None
        );
        assert_eq!(
            choose_connect_endpoint(&[], &HashMap::default(), phone, None, now, probes),
            None
        );

        // Pairing-type records are not connect candidates.
        let pairing = vec![MdnsService {
            name: "adb-mine".to_string(),
            reg_type: "_adb-tls-pairing._tcp".to_string(),
            addr: SocketAddrV4::new(phone, 37000),
        }];
        assert_eq!(
            choose_connect_endpoint(&pairing, &HashMap::default(), phone, None, now, probes),
            None
        );

        // A single eligible candidate wins unprobed — nothing to
        // disambiguate, and probing would only add failure modes.
        let services = vec![
            connect_svc("adb-stranger", stranger, 5555),
            connect_svc("adb-mine", phone, 38873),
        ];
        assert_eq!(
            choose_connect_endpoint(&services, &HashMap::default(), phone, None, now, probes),
            Some(SocketAddrV4::new(phone, 38873))
        );
    }

    #[test]
    fn choose_connect_endpoint_probe_eliminates_stale_duplicates() {
        // The exact failure from production logs: the phone advertised
        // `adb-x` on a dead port and `adb-x (2)` on the live one — the old
        // code picked by list order and could hit the stale port.
        let phone = Ipv4Addr::new(192, 168, 5, 117);
        let now = Instant::now();
        let services = vec![
            connect_svc("adb-x", phone, 39611),
            connect_svc("adb-x (2)", phone, 38873),
        ];
        let live = SocketAddrV4::new(phone, 38873);
        let probe = move |addr: SocketAddrV4| addr == live;
        assert_eq!(
            choose_connect_endpoint(&services, &HashMap::default(), phone, None, now, probe),
            Some(live)
        );

        // Reversed list order — the outcome must not depend on ordering.
        let services = vec![
            connect_svc("adb-x (2)", phone, 38873),
            connect_svc("adb-x", phone, 39611),
        ];
        assert_eq!(
            choose_connect_endpoint(&services, &HashMap::default(), phone, None, now, probe),
            Some(live)
        );
    }

    #[test]
    fn choose_connect_endpoint_inconclusive_probe_keeps_all_candidates() {
        // Every probe failing means the measurement itself is suspect
        // (congested LAN) — ranking still picks a candidate rather than
        // giving up on auto-connect.
        let phone = Ipv4Addr::new(192, 168, 5, 117);
        let now = Instant::now();
        let services = vec![
            connect_svc("adb-x", phone, 39611),
            connect_svc("adb-x (2)", phone, 38873),
        ];
        let chosen = choose_connect_endpoint(
            &services,
            &HashMap::default(),
            phone,
            Some("adb-x"),
            now,
            closed_probe,
        );
        // guid identity decides: the canonical instance, not the conflict
        // suffix.
        assert_eq!(chosen, Some(SocketAddrV4::new(phone, 39611)));
    }

    #[test]
    fn choose_connect_endpoint_ranking_signals() {
        let phone = Ipv4Addr::new(192, 168, 5, 117);
        let pair_time = Instant::now();
        let all_open = |_| true;

        // Freshness: an advertisement first seen *after* the pair beats an
        // older one even when the older one is canonical.
        let services = vec![
            connect_svc("adb-x", phone, 39611),
            connect_svc("adb-x (2)", phone, 38873),
        ];
        let mut first_seen = std::collections::HashMap::new();
        first_seen.insert(
            SocketAddrV4::new(phone, 39611),
            pair_time.checked_sub(Duration::from_secs(60)).unwrap(),
        );
        first_seen.insert(
            SocketAddrV4::new(phone, 38873),
            pair_time + Duration::from_secs(1),
        );
        assert_eq!(
            choose_connect_endpoint(&services, &first_seen, phone, None, pair_time, all_open),
            Some(SocketAddrV4::new(phone, 38873)),
            "the post-pair re-registration is the live one"
        );

        // Both instances of the pair above carry the guid identity
        // (`adb-x` exactly, `adb-x (2)` as the same device's conflict
        // rename), so identity ties there and freshness decides. Identity
        // only discriminates against *non*-guid instances: a stale exact
        // guid instance beats a fresh unrelated one.
        let mixed = vec![
            connect_svc("adb-x", phone, 39611),
            connect_svc("adb-y", phone, 38873),
        ];
        assert_eq!(
            choose_connect_endpoint(
                &mixed,
                &first_seen,
                phone,
                Some("adb-x"),
                pair_time,
                all_open
            ),
            Some(SocketAddrV4::new(phone, 39611)),
            "the guid-identical instance is the device we actually paired"
        );

        // And with the guid present, freshness still breaks the tie
        // between the device's own canonical and conflict-renamed records.
        assert_eq!(
            choose_connect_endpoint(
                &services,
                &first_seen,
                phone,
                Some("adb-x"),
                pair_time,
                all_open
            ),
            Some(SocketAddrV4::new(phone, 38873)),
            "the fresh re-registration of the same device wins"
        );

        // Without identity/freshness signals the canonical (unsuffixed)
        // instance wins; ports break remaining ties deterministically.
        let no_seen = std::collections::HashMap::new();
        assert_eq!(
            choose_connect_endpoint(&services, &no_seen, phone, None, pair_time, all_open),
            Some(SocketAddrV4::new(phone, 39611))
        );
        let both_canonical = vec![
            connect_svc("adb-a", phone, 40002),
            connect_svc("adb-b", phone, 40001),
        ];
        assert_eq!(
            choose_connect_endpoint(&both_canonical, &no_seen, phone, None, pair_time, all_open),
            Some(SocketAddrV4::new(phone, 40001)),
            "lowest port is the deterministic tie-break"
        );
    }

    #[test]
    fn choose_connect_endpoint_guid_prefix_is_not_identity() {
        // `adb-abc` must not identity-match `adb-abcxyz` — guid prefixes
        // collide across devices.
        let phone = Ipv4Addr::new(192, 168, 5, 117);
        let now = Instant::now();
        let services = vec![
            connect_svc("adb-abcxyz", phone, 40001),
            connect_svc("adb-other", phone, 40002),
        ];
        let chosen = choose_connect_endpoint(
            &services,
            &HashMap::default(),
            phone,
            Some("adb-abc"),
            now,
            |_| true,
        );
        // No identity match anywhere — canonical ranking decides, and both
        // are canonical, so the lowest port wins.
        assert_eq!(chosen, Some(SocketAddrV4::new(phone, 40001)));
    }

    #[test]
    fn pair_embeds_guid_in_output() {
        let fake = FakeAdb::start();
        let mgr = AdbManager::new().unwrap();
        fake.set_pair_reply(Some(Ok(
            "Successfully paired to 10.0.0.5:37000 [guid=adb-deadbeef-zz]\n".to_string(),
        )));
        let r = mgr.pair("10.0.0.5", 37000, "999888");
        assert!(r.success, "{:?}", r.error);
        assert_eq!(
            r.output.as_deref(),
            Some("Paired with 10.0.0.5:37000 [guid=adb-deadbeef-zz]")
        );
        // The default fake reply carries no guid — the output stays bare.
        fake.set_pair_reply(None);
        let r = mgr.pair("10.0.0.5", 37000, "999888");
        assert!(r.success);
        assert_eq!(r.output.as_deref(), Some("Paired with 10.0.0.5:37000"));
        drop(fake);
    }

    #[test]
    fn pair_with_refresh_retries_on_fresh_endpoint() {
        let fake = FakeAdb::start();
        let mgr = AdbManager::new().unwrap();
        fake.set_pair_reply(Some(Err(
            "Failed: Wrong password or connection was dropped.".to_string(),
        )));
        // The phone re-opened its pairing dialog: the port moved 37000 →
        // 37001. The retry must target the fresh port.
        fake.set_mdns_services(Some(
            "adb-x\t_adb-tls-pairing._tcp\t10.0.0.5:37001\n".to_string(),
        ));
        let r = mgr.pair_with_endpoint_refresh("10.0.0.5", 37000, "123456");
        assert!(!r.success);
        let pair_requests: Vec<_> = fake
            .requests()
            .into_iter()
            .filter(|req| req.starts_with("host:pair:"))
            .collect();
        assert_eq!(pair_requests.len(), 2, "{pair_requests:?}");
        assert!(
            pair_requests[0].ends_with(":10.0.0.5:37000"),
            "{pair_requests:?}"
        );
        assert!(
            pair_requests[1].ends_with(":10.0.0.5:37001"),
            "{pair_requests:?}"
        );
        drop(fake);
    }

    #[test]
    fn pair_with_refresh_no_retry_cases() {
        let fake = FakeAdb::start();
        let mgr = AdbManager::new().unwrap();

        // Success on the first attempt — no retry, no rescan.
        let r = mgr.pair_with_endpoint_refresh("10.0.0.5", 37000, "123456");
        assert!(r.success, "{:?}", r.error);
        assert_eq!(
            fake.requests()
                .iter()
                .filter(|req| req.starts_with("host:pair:"))
                .count(),
            1
        );

        // Retryable failure but no fresh advertisement (the listing still
        // shows the *same* port — nothing to substitute; the `studio-*` QR
        // service is not a valid target either).
        fake.set_pair_reply(Some(Err(
            "Failed: Wrong password or connection was dropped.".to_string(),
        )));
        fake.set_mdns_services(Some(
            "adb-x\t_adb-tls-pairing._tcp\t10.0.0.5:37000\n\
             studio-abcd\t_adb-tls-pairing._tcp\t10.0.0.5:37009\n"
                .to_string(),
        ));
        let before = fake.requests().len();
        let r = mgr.pair_with_endpoint_refresh("10.0.0.5", 37000, "123456");
        assert!(!r.success);
        let requests = fake.requests();
        let pair_requests: Vec<_> = requests[before..]
            .iter()
            .filter(|req| req.starts_with("host:pair:"))
            .collect();
        assert_eq!(pair_requests.len(), 1, "{pair_requests:?}");

        // Non-retryable failure — no rescan at all.
        fake.set_pair_reply(Some(Err("Failed: bizarre novel error".to_string())));
        let before = fake.requests().len();
        let r = mgr.pair_with_endpoint_refresh("10.0.0.5", 37000, "123456");
        assert!(!r.success);
        let requests = fake.requests();
        let new_requests = &requests[before..];
        assert_eq!(
            new_requests
                .iter()
                .filter(|req| req.starts_with("host:pair:"))
                .count(),
            1
        );
        assert!(
            !new_requests.iter().any(|req| req.starts_with("host:mdns")),
            "an unclassifiable failure must not even trigger the rescan"
        );

        // Invalid host — pair's own validation error, no refresh logic.
        let r = mgr.pair_with_endpoint_refresh("999.1.1.1", 37000, "123456");
        assert!(!r.success);
        assert!(r.error.unwrap().contains("Invalid IPv4"));
        drop(fake);
    }

    #[test]
    fn pair_with_refresh_survives_mdns_listing_failure() {
        let fake = FakeAdb::start();
        let mgr = AdbManager::new().unwrap();
        fake.set_pair_reply(Some(Err(
            "Failed: Wrong password or connection was dropped.".to_string(),
        )));
        // The rescan itself fails — the original error must be reported,
        // not a panic and not a fabricated retry.
        fake.set_mdns_fail(Some("mdns broken".to_string()));
        let r = mgr.pair_with_endpoint_refresh("10.0.0.5", 37000, "123456");
        assert!(!r.success);
        assert!(
            r.error.unwrap().contains("Wrong password"),
            "the original pair error must survive a failed rescan"
        );
        assert_eq!(
            fake.requests()
                .iter()
                .filter(|req| req.starts_with("host:pair:"))
                .count(),
            1
        );
        drop(fake);
    }

    #[test]
    fn wait_endpoint_online_states() {
        let fake = FakeAdb::start_with(vec![FakeDevice::ready("10.0.0.9:5555")]);
        let mgr = AdbManager::new().unwrap();

        // Already online — returns on the first poll.
        assert!(mgr.wait_endpoint_online(
            "10.0.0.9:5555",
            Duration::from_millis(500),
            Duration::from_millis(5)
        ));
        // Unknown endpoint — polls until the timeout, then gives up.
        assert!(!mgr.wait_endpoint_online(
            "10.0.0.10:5555",
            Duration::from_millis(60),
            Duration::from_millis(5)
        ));
        // A device in a transitional state does not count as online.
        assert!(fake.set_device_state("10.0.0.9:5555", "offline"));
        assert!(!mgr.wait_endpoint_online(
            "10.0.0.9:5555",
            Duration::from_millis(40),
            Duration::from_millis(5)
        ));
        drop(fake);

        // A dead server makes every listing fail — still a clean false.
        let _dead = DeadAdb::new();
        let mgr = AdbManager::new().unwrap();
        assert!(!mgr.wait_endpoint_online(
            "10.0.0.9:5555",
            Duration::from_millis(40),
            Duration::from_millis(5)
        ));
    }
}
