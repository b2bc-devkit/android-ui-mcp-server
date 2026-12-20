//! Fake ADB server for tests — implements the subset of the `adb_client`
//! smart-socket protocol that [`crate::adb::AdbManager`] uses, entirely
//! in-process (no real `adb` binary, no devices).
//!
//! Wire protocol (per TCP connection, one or more requests):
//! - Request:  `{4 ASCII hex chars = payload len}{payload}` where payload is
//!   the service string (e.g. `host:devices`, `host:transport:emu`,
//!   `shell:getprop ro.build.version.release`, `sync:`, `framebuffer:`).
//! - Response: `OKAY` or `FAIL` + `{4 hex}{body}` for request/response
//!   services; after `OKAY` some services stream raw protocol data
//!   (`shell:` v1/v2 packets, `sync:` SEND/RECV/DATA/DONE, `framebuffer:`,
//!   `host:track-devices`).
//!
//! Only one [`FakeAdb`] may be alive at a time (the server address override
//! is process-global) — [`FakeAdb::start`] blocks until the previous fake
//! is dropped.

use std::collections::{HashMap, VecDeque};
use std::io::{Read, Write};
use std::net::{Ipv4Addr, SocketAddr, SocketAddrV4, TcpListener, TcpStream};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::thread::JoinHandle;
use std::time::Duration;

use super::{fake_adb_lock, set_adb_addr_override};

/// How often blocked socket reads poll the shutdown flag.
const CONN_POLL: Duration = Duration::from_millis(100);

/// A device known to the fake ADB server.
#[derive(Clone, Debug)]
pub struct FakeDevice {
    /// Serial reported by `host:devices(-l)` (e.g. `emulator-5554`).
    pub serial: String,
    /// Connection state (`device`, `offline`, `unauthorized`, ...).
    pub state: String,
    /// `product:` field for `host:devices-l` (`None` → `Unk`).
    pub product: Option<String>,
    /// `model:` field for `host:devices-l` (`None` → `Unk`).
    pub model: Option<String>,
    /// `device:` codename for `host:devices-l` (`None` → `Unk`).
    pub device_codename: Option<String>,
    /// `transport_id:` for `host:devices-l`.
    pub transport_id: u32,
}

impl FakeDevice {
    /// A ready (`device` state) emulator-style device.
    pub fn ready(serial: impl Into<String>) -> Self {
        Self {
            serial: serial.into(),
            state: "device".to_string(),
            product: Some("sdk_gphone64_arm64".to_string()),
            model: Some("sdk_gphone64_arm64".to_string()),
            device_codename: Some("emu64a".to_string()),
            transport_id: 1,
        }
    }
}

/// Reply to a `shell:`/`exec:` request.
#[derive(Clone, Debug)]
pub struct ShellReply {
    /// Bytes written to the client's stdout stream.
    pub stdout: Vec<u8>,
    /// Bytes written to the client's stderr stream (shell v2 only).
    pub stderr: Vec<u8>,
    /// Process exit code reported in the shell-v2 exit-status packet.
    pub exit_code: u8,
    /// When set, the server answers the *request* with `FAIL <msg>` instead
    /// of `OKAY` — exercises `AdbResult::err` paths.
    pub adb_fail: Option<String>,
    /// Artificial delay before the reply is written.
    pub delay: Duration,
}

impl ShellReply {
    /// Empty successful reply.
    pub fn ok() -> Self {
        Self::default()
    }

    /// Successful reply with the given stdout text.
    pub fn text(stdout: impl Into<String>) -> Self {
        Self {
            stdout: stdout.into().into_bytes(),
            ..Self::default()
        }
    }

    /// Successful reply with raw stdout bytes.
    pub fn bytes(stdout: impl Into<Vec<u8>>) -> Self {
        Self {
            stdout: stdout.into(),
            ..Self::default()
        }
    }

    /// Reply with stdout + exit code (shell v2 reports it; v1 ignores it).
    pub fn exit(code: u8) -> Self {
        Self {
            exit_code: code,
            ..Self::default()
        }
    }

    /// Request-level failure (`FAIL` response instead of `OKAY`).
    pub fn fail(msg: impl Into<String>) -> Self {
        Self {
            adb_fail: Some(msg.into()),
            ..Self::default()
        }
    }

    /// Add an artificial delay (timeout-path tests).
    #[must_use]
    pub const fn delayed(mut self, delay: Duration) -> Self {
        self.delay = delay;
        self
    }
}

impl Default for ShellReply {
    fn default() -> Self {
        Self {
            stdout: Vec::new(),
            stderr: Vec::new(),
            exit_code: 0,
            adb_fail: None,
            delay: Duration::ZERO,
        }
    }
}

/// One programmable shell rule. The first rule (in registration order) whose
/// `serial` matches (or is `None`) and whose `needle` is contained in the
/// command wins. `needle` may be empty to match everything.
#[derive(Clone)]
struct ShellRule {
    serial: Option<String>,
    needle: String,
    reply: ShellReply,
}

/// A recorded `host:forward` / `reverse:forward` rule.
#[derive(Clone, Debug)]
pub struct ForwardRecord {
    /// Device serial the rule was created for (`None` for autodetect).
    pub serial: Option<String>,
    /// Local endpoint spec, e.g. `tcp:5038`.
    pub local: String,
    /// Remote endpoint spec, e.g. `tcp:6790` or `localabstract:scrcpy_1`.
    pub remote: String,
    /// `true` for `reverse:forward` (device → host), `false` for `forward`.
    pub reverse: bool,
}

struct FakeState {
    devices: Vec<FakeDevice>,
    next_transport_id: u32,
    shell_rules: Vec<ShellRule>,
    /// Features reported by `host:features` — `shell_v2` toggles the
    /// shell-v2 packet protocol in `adb_client`.
    shell_v2: bool,
    /// Files visible to `sync:` RECV/STAT/LIST and written by SEND.
    device_files: HashMap<String, Vec<u8>>,
    /// `host:forward` local port → remote spec resolution overrides.
    /// Key is the remote spec (`tcp:6790`, `localabstract:name`).
    device_endpoints: HashMap<String, SocketAddr>,
    /// Recorded forward/reverse rules (for assertions).
    forwards: Vec<ForwardRecord>,
    /// Recorded raw service strings, in arrival order (for assertions).
    requests: Vec<String>,
    /// `(needle, serial)` pairs: when a recorded request contains `needle`,
    /// `serial` is removed from `devices` synchronously — before dispatch —
    /// so the client's next request already sees the device gone.
    request_hooks: Vec<(String, String)>,
    /// Request needles that flip `devices_fail` synchronously when observed.
    request_fail_devices_hooks: Vec<String>,
    /// Request-level failure for `host:disconnect:*` (`FAIL`+msg).
    disconnect_fail: Option<String>,
    /// Body returned for `host:connect:*` (default: success + adds device).
    connect_reply: Option<String>,
    /// Artificial delay before the `host:connect:*` body is written.
    connect_delay: Duration,
    /// Stage-2 reply for `host:pair:*` — `Ok` → `OKAY`+body, `Err` →
    /// `FAIL`+body (default: `Successfully paired to <addr>`).
    pair_reply: Option<Result<String, String>>,
    /// Per-request stage-2 pair replies consumed in arrival order. A script
    /// is needed when one scenario intentionally answers the first pair
    /// differently from the automatic retry in the same blocking call.
    pair_reply_queue: VecDeque<Result<String, String>>,
    /// When set, `host:pair:*` fails at the request-envelope stage
    /// (`FAIL`+msg instead of the bare `OKAY` that precedes stage 2).
    pair_request_fail: Option<String>,
    /// Artificial delay before the stage-2 `host:pair:*` result frame.
    pair_delay: Duration,
    /// Body served by `host:mdns:services` (default: empty listing).
    mdns_services_body: Option<String>,
    /// When set, `host:mdns:check`/`host:mdns:services` fail at request
    /// level (`FAIL`+msg).
    mdns_fail: Option<String>,
    /// When set, `host:version` fails at request level.
    version_fail: bool,
    /// When set, `host:devices`/`host:devices-l` fail at request level.
    devices_fail: bool,
    /// When set, `host:kill` replies OKAY but the fake keeps listening —
    /// simulates the server coming back (e.g. for `adb start-server`
    /// flows that probe `host:version` right after a kill).
    survive_kill: bool,
    /// Framebuffer served by `framebuffer:` (width, height, rgba pixels).
    framebuffer: Option<(u32, u32, Vec<u8>)>,
    /// Per-connection shutdown flags for forward proxy threads.
    proxy_shutdowns: Vec<Arc<AtomicBool>>,
    /// Listen sockets of active forward proxies (for wake-on-drop).
    proxy_listeners: Vec<SocketAddr>,
    /// Join handles of forward proxy threads.
    proxy_threads: Vec<JoinHandle<()>>,
}

/// In-process fake ADB server. See module docs for the wire protocol.
pub struct FakeAdb {
    state: Arc<Mutex<FakeState>>,
    addr: SocketAddrV4,
    shutdown: Arc<AtomicBool>,
    accept_thread: Option<JoinHandle<()>>,
    _lock: std::sync::MutexGuard<'static, ()>,
}

impl std::fmt::Debug for FakeAdb {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("FakeAdb")
            .field("addr", &self.addr)
            .finish_non_exhaustive()
    }
}

impl FakeAdb {
    /// Start a fake ADB server on an ephemeral localhost port and install it
    /// as the global ADB address override. Blocks until any previous
    /// [`FakeAdb`] is dropped.
    ///
    /// # Panics
    ///
    /// Panics if the listen socket cannot be bound (practically never on
    /// `127.0.0.1:0`).
    pub fn start() -> Self {
        Self::start_with(Vec::new())
    }

    /// Like [`Self::start`] but pre-registers devices.
    pub fn start_with(devices: Vec<FakeDevice>) -> Self {
        let lock = fake_adb_lock();
        let listener = TcpListener::bind((Ipv4Addr::LOCALHOST, 0))
            .unwrap_or_else(|e| panic!("fake adb: bind 127.0.0.1:0 failed: {e}"));
        let addr = match listener.local_addr() {
            Ok(SocketAddr::V4(a)) => a,
            _ => unreachable!("bound IPv4 listener must have IPv4 addr"),
        };
        listener
            .set_nonblocking(true)
            .unwrap_or_else(|e| panic!("fake adb: set_nonblocking failed: {e}"));

        let state = Arc::new(Mutex::new(FakeState {
            devices,
            next_transport_id: 1,
            shell_rules: Vec::new(),
            shell_v2: true,
            device_files: HashMap::new(),
            device_endpoints: HashMap::new(),
            forwards: Vec::new(),
            requests: Vec::new(),
            request_hooks: Vec::new(),
            request_fail_devices_hooks: Vec::new(),
            disconnect_fail: None,
            connect_reply: None,
            connect_delay: Duration::ZERO,
            pair_reply: None,
            pair_reply_queue: VecDeque::new(),
            pair_request_fail: None,
            pair_delay: Duration::ZERO,
            mdns_services_body: None,
            mdns_fail: None,
            version_fail: false,
            devices_fail: false,
            survive_kill: false,
            framebuffer: None,
            proxy_shutdowns: Vec::new(),
            proxy_listeners: Vec::new(),
            proxy_threads: Vec::new(),
        }));
        // Assign transport ids deterministically.
        {
            let mut st = lock_state(&state);
            let mut next = st.next_transport_id;
            for d in &mut st.devices {
                d.transport_id = next;
                next += 1;
            }
            st.next_transport_id = next;
        }

        let shutdown = Arc::new(AtomicBool::new(false));
        let accept_thread = {
            let state = Arc::clone(&state);
            let shutdown = Arc::clone(&shutdown);
            std::thread::Builder::new()
                .name("fake-adb-accept".into())
                .spawn(move || accept_loop(listener, state, shutdown))
                .unwrap_or_else(|e| panic!("fake adb: spawn accept thread failed: {e}"))
        };

        set_adb_addr_override(Some(addr));

        Self {
            state,
            addr,
            shutdown,
            accept_thread: Some(accept_thread),
            _lock: lock,
        }
    }

    /// Address the fake server listens on (also the ADB server address used
    /// by `AdbManager`).
    pub const fn addr(&self) -> SocketAddrV4 {
        self.addr
    }

    /// Register an additional device (or replace one with the same serial).
    pub fn add_device(&self, device: FakeDevice) {
        let mut st = lock_state(&self.state);
        if let Some(existing) = st.devices.iter_mut().find(|d| d.serial == device.serial) {
            *existing = device;
        } else {
            let mut device = device;
            device.transport_id = st.next_transport_id;
            st.next_transport_id += 1;
            st.devices.push(device);
        }
    }

    /// Remove a device by serial.
    pub fn remove_device(&self, serial: &str) {
        lock_state(&self.state)
            .devices
            .retain(|d| d.serial != serial);
    }

    /// Remove `serial` from the device list as soon as a recorded request
    /// contains `needle`. The hook runs synchronously inside the request
    /// handler (before dispatch), so the removal is already visible when the
    /// client issues its next request — unlike polling [`Self::saw_request`],
    /// which races the following request.
    pub fn remove_device_on_request(&self, needle: &str, serial: &str) {
        lock_state(&self.state)
            .request_hooks
            .push((needle.to_string(), serial.to_string()));
    }

    /// Make the first recorded request containing `needle` flip device-list
    /// failures synchronously, so the *next* request observes them.
    pub fn fail_devices_on_request(&self, needle: &str) {
        lock_state(&self.state)
            .request_fail_devices_hooks
            .push(needle.to_string());
    }

    /// Change a device's connection state (`device`, `offline`, ...).
    /// Returns `false` when the serial is unknown.
    pub fn set_device_state(&self, serial: &str, state: &str) -> bool {
        let mut st = lock_state(&self.state);
        match st.devices.iter_mut().find(|d| d.serial == serial) {
            Some(d) => {
                d.state = state.to_string();
                true
            }
            None => false,
        }
    }

    /// Snapshot of currently registered devices.
    pub fn devices(&self) -> Vec<FakeDevice> {
        lock_state(&self.state).devices.clone()
    }

    /// Register a shell reply rule. Rules are evaluated in registration
    /// order; the first match wins. `serial: None` matches any device.
    pub fn on_shell(&self, serial: Option<&str>, needle: &str, reply: ShellReply) {
        lock_state(&self.state).shell_rules.push(ShellRule {
            serial: serial.map(str::to_string),
            needle: needle.to_string(),
            reply,
        });
    }

    /// Convenience: register a text reply for a command substring on any
    /// device.
    pub fn shell_text(&self, needle: &str, stdout: impl Into<String>) {
        self.on_shell(None, needle, ShellReply::text(stdout));
    }

    /// Remove all shell rules.
    pub fn clear_shell_rules(&self) {
        lock_state(&self.state).shell_rules.clear();
    }

    /// Toggle shell-v2 protocol reporting (`host:features`). Default on.
    pub fn set_shell_v2(&self, enabled: bool) {
        lock_state(&self.state).shell_v2 = enabled;
    }

    /// Make `host:version` fail at request level.
    pub fn fail_version(&self) {
        lock_state(&self.state).version_fail = true;
    }

    /// Make `host:devices`/`host:devices-l` fail at request level — simulates
    /// an adb server that accepts connections but cannot enumerate devices.
    pub fn fail_devices(&self) {
        lock_state(&self.state).devices_fail = true;
    }

    /// Make `host:kill` reply OKAY without shutting the fake down — the
    /// server "restarts" in place. Default (false) matches real adb: the
    /// fake exits after the OKAY.
    pub fn set_survive_kill(&self, enabled: bool) {
        lock_state(&self.state).survive_kill = enabled;
    }

    /// Make `host:connect:*` return `reply` verbatim (e.g. an error string
    /// the client rejects). `None` restores the default success behaviour.
    pub fn set_connect_reply(&self, reply: Option<String>) {
        lock_state(&self.state).connect_reply = reply;
    }

    /// Make `host:disconnect:*` fail at request level (`FAIL`+msg). `None`
    /// restores the default success behavior.
    pub fn set_disconnect_fail(&self, msg: Option<String>) {
        lock_state(&self.state).disconnect_fail = msg;
    }

    /// Delay the `host:connect:*` body — lets cancellation tests observe the
    /// request and supersede the wizard while the blocking adb exchange is
    /// still deterministically in flight.
    pub fn set_connect_delay(&self, delay: Duration) {
        lock_state(&self.state).connect_delay = delay;
    }

    /// Override the stage-2 `host:pair:*` reply: `Ok(body)` → bare
    /// `{len}{body}` (the real success frame), `Err(msg)` → `FAIL`+body.
    /// `None` restores the default `Successfully paired to <addr>` success.
    pub fn set_pair_reply(&self, reply: Option<Result<String, String>>) {
        lock_state(&self.state).pair_reply = reply;
    }

    /// Queue per-request stage-2 pair replies consumed in arrival order.
    /// Once the queue is empty, the static [`Self::set_pair_reply`] override
    /// (or the default success) applies again.
    pub fn queue_pair_replies(&self, replies: Vec<Result<String, String>>) {
        lock_state(&self.state).pair_reply_queue = replies.into();
    }

    /// Make `host:pair:*` fail at the request-envelope stage — `FAIL`+msg
    /// instead of the bare `OKAY` preceding the stage-2 result frame.
    /// `None` restores normal two-stage behavior.
    pub fn set_pair_request_fail(&self, msg: Option<String>) {
        lock_state(&self.state).pair_request_fail = msg;
    }

    /// Delay the stage-2 `host:pair:*` result frame — same deterministic
    /// in-flight window as [`Self::set_connect_delay`].
    pub fn set_pair_delay(&self, delay: Duration) {
        lock_state(&self.state).pair_delay = delay;
    }

    /// Body served by `host:mdns:services` — one `name\treg-type\tip:port`
    /// line per discovered service. `None` restores the empty listing.
    pub fn set_mdns_services(&self, body: Option<String>) {
        lock_state(&self.state).mdns_services_body = body;
    }

    /// Make `host:mdns:check` and `host:mdns:services` fail at request
    /// level (`FAIL`+msg). `None` restores normal replies.
    pub fn set_mdns_fail(&self, msg: Option<String>) {
        lock_state(&self.state).mdns_fail = msg;
    }

    /// Seed a file visible to `sync:` RECV/STAT/LIST (pull source).
    pub fn seed_file(&self, remote_path: &str, bytes: impl Into<Vec<u8>>) {
        lock_state(&self.state)
            .device_files
            .insert(remote_path.to_string(), bytes.into());
    }

    /// Bytes most recently written by `sync:` SEND (push sink), if any.
    pub fn pushed_file(&self, remote_path: &str) -> Option<Vec<u8>> {
        lock_state(&self.state)
            .device_files
            .get(remote_path)
            .cloned()
    }

    /// Map a device-side endpoint spec to a host address for `forward`
    /// proxies — e.g. `map_device_endpoint("tcp:6790", uia2_addr)` or
    /// `map_device_endpoint("localabstract:scrcpy_1", addr)`.
    /// Unmapped `tcp:R` endpoints default to `127.0.0.1:R`.
    pub fn map_device_endpoint(&self, remote_spec: &str, addr: SocketAddr) {
        lock_state(&self.state)
            .device_endpoints
            .insert(remote_spec.to_string(), addr);
    }

    /// Serve a framebuffer for `framebuffer:` requests: `width`×`height`
    /// RGBA pixels (must be `width*height*4` bytes).
    pub fn set_framebuffer(&self, width: u32, height: u32, rgba: Vec<u8>) {
        lock_state(&self.state).framebuffer = Some((width, height, rgba));
    }

    /// Recorded forward/reverse rules.
    pub fn forwards(&self) -> Vec<ForwardRecord> {
        lock_state(&self.state).forwards.clone()
    }

    /// All service strings received, in order.
    pub fn requests(&self) -> Vec<String> {
        lock_state(&self.state).requests.clone()
    }

    /// Whether any recorded request contains `needle`.
    pub fn saw_request(&self, needle: &str) -> bool {
        lock_state(&self.state)
            .requests
            .iter()
            .any(|r| r.contains(needle))
    }

    /// Number of registered devices.
    pub fn device_count(&self) -> usize {
        lock_state(&self.state).devices.len()
    }
}

impl Drop for FakeAdb {
    fn drop(&mut self) {
        set_adb_addr_override(None);
        self.shutdown.store(true, Ordering::SeqCst);
        // Wake the accept loop and every forward proxy.
        let _ = TcpStream::connect(self.addr);
        if let Ok(st) = self.state.lock() {
            for addr in &st.proxy_listeners {
                let _ = TcpStream::connect(*addr);
            }
        }
        if let Some(t) = self.accept_thread.take() {
            let _ = t.join();
        }
        if let Ok(mut st) = self.state.lock() {
            for t in st.proxy_threads.drain(..) {
                let _ = t.join();
            }
        }
    }
}

fn lock_state(state: &Arc<Mutex<FakeState>>) -> std::sync::MutexGuard<'_, FakeState> {
    state
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner)
}

fn accept_loop(listener: TcpListener, state: Arc<Mutex<FakeState>>, shutdown: Arc<AtomicBool>) {
    while !shutdown.load(Ordering::SeqCst) {
        match listener.accept() {
            Ok((stream, _peer)) => {
                let state = Arc::clone(&state);
                let shutdown = Arc::clone(&shutdown);
                let _ = std::thread::Builder::new()
                    .name("fake-adb-conn".into())
                    .spawn(move || handle_conn(stream, state, shutdown));
            }
            Err(e) if e.kind() == std::io::ErrorKind::WouldBlock => {
                std::thread::sleep(Duration::from_millis(10));
            }
            // Transient accept failures (EMFILE/ENOBUFS/ECONNABORTED under
            // parallel-test load) must not kill the listener — a dead accept
            // loop closes the socket and every later `list_devices` gets
            // connection-refused, which the diagnostics stale-serial reaper
            // turns into mass scrcpy-session teardown. Keep polling; the
            // shutdown flag still bounds the loop.
            Err(_) => {
                std::thread::sleep(Duration::from_millis(10));
            }
        }
    }
}

// ---------- wire helpers ----------

/// `Ok(None)` = EOF (peer closed). `Err(TimedOut/WouldBlock)` = poll timeout
/// — the caller should keep waiting. Other errors are fatal.
fn read_request(stream: &mut TcpStream) -> std::io::Result<Option<String>> {
    let mut len_buf = [0u8; 4];
    match stream.read_exact(&mut len_buf) {
        Ok(()) => {}
        Err(e) if e.kind() == std::io::ErrorKind::UnexpectedEof => return Ok(None),
        Err(e) => return Err(e),
    }
    let len = u32::from_str_radix(std::str::from_utf8(&len_buf).unwrap_or("0"), 16)
        .map_err(|e| std::io::Error::new(std::io::ErrorKind::InvalidData, e))?;
    let len = usize::try_from(len).unwrap_or(usize::MAX);
    if len > 16 * 1024 * 1024 {
        return Err(std::io::Error::new(
            std::io::ErrorKind::InvalidData,
            "request too large",
        ));
    }
    let mut payload = vec![0u8; len];
    stream.read_exact(&mut payload)?;
    Ok(Some(String::from_utf8_lossy(&payload).into_owned()))
}

fn write_okay(stream: &mut TcpStream) -> std::io::Result<()> {
    stream.write_all(b"OKAY")
}

fn write_fail(stream: &mut TcpStream, msg: &str) -> std::io::Result<()> {
    stream.write_all(b"FAIL")?;
    write_body(stream, msg.as_bytes())
}

fn write_body(stream: &mut TcpStream, body: &[u8]) -> std::io::Result<()> {
    stream.write_all(format!("{:04x}", body.len()).as_bytes())?;
    stream.write_all(body)
}

fn write_okay_body(stream: &mut TcpStream, body: &[u8]) -> std::io::Result<()> {
    write_okay(stream)?;
    write_body(stream, body)
}

fn devices_short_body(state: &FakeState) -> Vec<u8> {
    let mut out = Vec::new();
    for d in &state.devices {
        out.extend_from_slice(format!("{}\t{}\n", d.serial, d.state).as_bytes());
    }
    out
}

fn devices_long_body(state: &FakeState) -> Vec<u8> {
    let mut out = Vec::new();
    for d in &state.devices {
        if d.state == "device" {
            out.extend_from_slice(
                format!(
                    "{:<22} device product:{} model:{} device:{} transport_id:{}\n",
                    d.serial,
                    d.product.as_deref().unwrap_or("Unk"),
                    d.model.as_deref().unwrap_or("Unk"),
                    d.device_codename.as_deref().unwrap_or("Unk"),
                    d.transport_id
                )
                .as_bytes(),
            );
        } else {
            out.extend_from_slice(
                format!(
                    "{:<22} {} transport_id:{}\n",
                    d.serial, d.state, d.transport_id
                )
                .as_bytes(),
            );
        }
    }
    out
}

// ---------- connection handler ----------

fn handle_conn(mut stream: TcpStream, state: Arc<Mutex<FakeState>>, shutdown: Arc<AtomicBool>) {
    let _ = stream.set_read_timeout(Some(CONN_POLL));
    let _ = stream.set_write_timeout(Some(CONN_POLL));
    let mut selected: Option<String> = None;

    loop {
        if shutdown.load(Ordering::SeqCst) {
            return;
        }
        let request = match read_request(&mut stream) {
            Ok(Some(r)) => r,
            Ok(None) => return,
            Err(e)
                if e.kind() == std::io::ErrorKind::TimedOut
                    || e.kind() == std::io::ErrorKind::WouldBlock =>
            {
                continue;
            }
            Err(_) => return,
        };

        {
            let mut st = lock_state(&state);
            st.requests.push(request.clone());
            let removals: Vec<String> = st
                .request_hooks
                .iter()
                .filter(|(needle, _)| request.contains(needle.as_str()))
                .map(|(_, serial)| serial.clone())
                .collect();
            for serial in removals {
                st.devices.retain(|d| d.serial != serial);
            }
            if st
                .request_fail_devices_hooks
                .iter()
                .any(|needle| request.contains(needle))
            {
                st.devices_fail = true;
            }
        }

        if !dispatch(&mut stream, &state, &shutdown, &mut selected, &request) {
            return;
        }
    }
}

/// Returns `false` when the connection should be closed.
fn dispatch(
    stream: &mut TcpStream,
    state: &Arc<Mutex<FakeState>>,
    shutdown: &Arc<AtomicBool>,
    selected: &mut Option<String>,
    request: &str,
) -> bool {
    // --- host services ---
    if request == "host:version" {
        let st = lock_state(state);
        if st.version_fail {
            return write_fail(stream, "version unavailable").is_ok();
        }
        // adb_client parses the body as 4 hex chars (minor.rev).
        return write_okay_body(stream, b"0035").is_ok();
    }
    if request == "host:devices" {
        let st = lock_state(state);
        if st.devices_fail {
            return write_fail(stream, "device list unavailable").is_ok();
        }
        return write_okay_body(stream, &devices_short_body(&st)).is_ok();
    }
    if request == "host:devices-l" {
        let st = lock_state(state);
        if st.devices_fail {
            return write_fail(stream, "device list unavailable").is_ok();
        }
        return write_okay_body(stream, &devices_long_body(&st)).is_ok();
    }
    if request == "host:features" {
        let st = lock_state(state);
        let body = if st.shell_v2 { "shell_v2,cmd" } else { "" };
        return write_okay_body(stream, body.as_bytes()).is_ok();
    }
    if let Some(addr) = request.strip_prefix("host:connect:") {
        let (reply_override, delay) = {
            let st = lock_state(state);
            (st.connect_reply.clone(), st.connect_delay)
        };
        if !delay.is_zero() {
            std::thread::sleep(delay);
        }
        if let Some(reply) = &reply_override {
            return write_okay_body(stream, reply.as_bytes()).is_ok();
        }
        // Default: succeed and register the device, like real `adb connect`.
        if let Ok(sock) = addr.parse::<SocketAddrV4>() {
            let serial = sock.to_string();
            let mut st = lock_state(state);
            if !st.devices.iter().any(|d| d.serial == serial) {
                let mut d = FakeDevice::ready(serial.clone());
                d.transport_id = st.next_transport_id;
                st.next_transport_id += 1;
                st.devices.push(d);
            }
            let body = format!("connected to {serial}\n");
            return write_okay_body(stream, body.as_bytes()).is_ok();
        }
        return write_okay_body(stream, b"cannot connect\n").is_ok();
    }
    if let Some(addr) = request.strip_prefix("host:disconnect:") {
        let disconnect_fail = lock_state(state).disconnect_fail.clone();
        if let Some(msg) = disconnect_fail {
            return write_fail(stream, &msg).is_ok();
        }
        let serial = addr.to_string();
        {
            let mut st = lock_state(state);
            st.devices.retain(|d| d.serial != serial);
        }
        let body = format!("disconnected {serial}\n");
        return write_okay_body(stream, body.as_bytes()).is_ok();
    }
    if let Some(rest) = request.strip_prefix("host:pair:") {
        // host:pair:{code}:{addr}
        let (request_fail, reply, delay) = {
            let mut st = lock_state(state);
            let addr = rest.rsplit(':').next().unwrap_or(rest);
            let reply = st
                .pair_reply_queue
                .pop_front()
                .or_else(|| st.pair_reply.clone())
                .unwrap_or_else(|| Ok(format!("Successfully paired to {addr}\n")));
            (st.pair_request_fail.clone(), reply, st.pair_delay)
        };
        // Real adb answers pair in two stages: `OKAY` for the request
        // envelope, then an asymmetric result — `FAIL`+len+body on
        // failure but a bare `{len}{body}` (no status word) on success
        // (verified on adb server 1.0.41).
        if let Some(msg) = request_fail {
            return write_fail(stream, &msg).is_ok();
        }
        if write_okay(stream).is_err() {
            return false;
        }
        if !delay.is_zero() {
            std::thread::sleep(delay);
        }
        return match reply {
            Ok(body) => write_body(stream, body.as_bytes()).is_ok(),
            Err(msg) => write_fail(stream, &msg).is_ok(),
        };
    }
    if request == "host:kill" {
        // Real adb replies OKAY then quits the server; the fake shuts down
        // entirely. The OKAY must precede the shutdown or clients see EOF
        // instead of a successful kill. `survive_kill` keeps the listener
        // alive for kill→start (restart) flows under test.
        let _ = write_okay(stream);
        let _ = stream.flush();
        if lock_state(state).survive_kill {
            return true;
        }
        shutdown.store(true, Ordering::SeqCst);
        let _ = stream.shutdown(std::net::Shutdown::Both);
        return false;
    }
    if request == "host:mdns:check" {
        let mdns_fail = lock_state(state).mdns_fail.clone();
        if let Some(msg) = mdns_fail {
            return write_fail(stream, &msg).is_ok();
        }
        return write_okay_body(stream, b"mdns daemon version [adb discovery 0.0.0]\n").is_ok();
    }
    if request == "host:mdns:services" {
        let (fail, body) = {
            let st = lock_state(state);
            (st.mdns_fail.clone(), st.mdns_services_body.clone())
        };
        if let Some(msg) = fail {
            return write_fail(stream, &msg).is_ok();
        }
        return match body {
            Some(body) => write_okay_body(stream, body.as_bytes()).is_ok(),
            None => write_okay_body(stream, b"").is_ok(),
        };
    }
    if request == "host:server-status" {
        return write_okay_body(stream, b"OKAY\n").is_ok();
    }
    if request == "host:reconnect-offline" {
        return write_okay_body(stream, b"").is_ok();
    }
    if request.starts_with("host:wait-for-") {
        return write_okay_body(stream, b"").is_ok();
    }
    if request == "host:track-devices" {
        if write_okay(stream).is_err() {
            return false;
        }
        return track_devices(stream, state, shutdown);
    }

    // --- transport selection ---
    if request == "host:transport-any" {
        let st = lock_state(state);
        match st.devices.iter().find(|d| d.state == "device") {
            Some(d) => {
                *selected = Some(d.serial.clone());
                write_okay(stream).is_ok()
            }
            None => write_fail(stream, "no devices/emulators found").is_ok(),
        }
    } else if let Some(serial) = request.strip_prefix("host:transport:") {
        let st = lock_state(state);
        if st.devices.iter().any(|d| d.serial == serial) {
            *selected = Some(serial.to_string());
            write_okay(stream).is_ok()
        } else {
            write_fail(stream, &format!("device '{serial}' not found")).is_ok()
        }
    } else if let Some(id_str) = request.strip_prefix("host:transport-id:") {
        let st = lock_state(state);
        match id_str.parse::<u32>().ok().and_then(|id| {
            st.devices
                .iter()
                .find(|d| d.transport_id == id)
                .map(|d| d.serial.clone())
        }) {
            Some(serial) => {
                *selected = Some(serial);
                write_okay(stream).is_ok()
            }
            None => write_fail(stream, "device not found").is_ok(),
        }
    } else {
        // --- device services ---
        dispatch_device(stream, state, shutdown, selected, request)
    }
}

/// Returns `false` when the connection should close after this request.
fn dispatch_device(
    stream: &mut TcpStream,
    state: &Arc<Mutex<FakeState>>,
    shutdown: &Arc<AtomicBool>,
    selected: &mut Option<String>,
    request: &str,
) -> bool {
    // Lazily bind `selected` to the only device for convenience when the
    // client skipped transport selection (adb_client always selects first,
    // but be lenient).
    let effective_serial = selected.clone().or_else(|| {
        lock_state(state)
            .devices
            .iter()
            .find(|d| d.state == "device")
            .map(|d| d.serial.clone())
    });

    // `exec:cmd package 'install'/'uninstall'` are exec-prefixed but use the
    // send-then-read-response flow, NOT bidirectional_session — check them
    // before the generic `exec:` handler.
    if request.starts_with("exec:cmd package 'install'") {
        return handle_install(stream, state, shutdown, request);
    }
    if request.starts_with("exec:cmd package 'uninstall'") {
        let _ = write_okay(stream);
        let _ = stream.write_all(b"Success\n");
        let _ = stream.flush();
        return true;
    }

    // shell / exec
    if let Some(rest) = request.strip_prefix("shell:") {
        return handle_shell(
            stream,
            state,
            effective_serial.as_deref(),
            rest,
            ShellProto::V1,
        );
    }
    if let Some(rest) = request.strip_prefix("shell,") {
        // shell,{args_csv},raw:{command} — detect v2 from args.
        if let Some((args, cmd)) = rest.split_once(",raw:") {
            let v2 = args.split(',').any(|a| a.trim() == "v2");
            let proto = if v2 { ShellProto::V2 } else { ShellProto::Raw };
            return handle_shell(stream, state, effective_serial.as_deref(), cmd, proto);
        }
        // Malformed shell request — treat as raw empty command.
        return handle_shell(
            stream,
            state,
            effective_serial.as_deref(),
            "",
            ShellProto::Raw,
        );
    }
    if let Some(cmd) = request.strip_prefix("exec:") {
        return handle_exec(stream, state, effective_serial.as_deref(), cmd);
    }
    if request == "sync:" {
        if write_okay(stream).is_err() {
            return false;
        }
        return handle_sync(stream, state, shutdown);
    }
    if request == "framebuffer:" {
        if write_okay(stream).is_err() {
            return false;
        }
        return handle_framebuffer(stream, state);
    }

    // Simple OKAY device services.
    let simple_ok = [
        "reconnect",
        "root:",
        "usb:",
        "disable-verity:",
        "enable-verity:",
    ]
    .iter()
    .any(|p| request.starts_with(p) || request == *p);
    if simple_ok || request.starts_with("reboot:") || request.starts_with("tcpip:") {
        return write_okay(stream).is_ok();
    }
    if request == "remount:" {
        // Client does a single read() for up to 1024 bytes.
        let _ = write_okay(stream);
        let _ = stream.write_all(b"remount succeeded\n");
        return stream.flush().is_ok();
    }
    // forwards / reverses
    if let Some(spec) = request.strip_prefix("host:forward:") {
        return handle_forward(stream, state, shutdown, selected, spec, false);
    }
    if let Some(local) = request.strip_prefix("host:killforward:") {
        remove_proxy(state, local);
        return write_okay(stream).is_ok();
    }
    if request == "host:killforward-all" {
        remove_all_proxies(state);
        return write_okay(stream).is_ok();
    }
    if let Some(spec) = request.strip_prefix("reverse:forward:") {
        return handle_forward(stream, state, shutdown, selected, spec, true);
    }
    if let Some(remote) = request.strip_prefix("reverse:killforward:") {
        lock_state(state)
            .forwards
            .retain(|f| !(f.reverse && f.remote == remote));
        return write_okay(stream).is_ok();
    }
    if request == "reverse:killforward-all" {
        lock_state(state).forwards.retain(|f| !f.reverse);
        return write_okay(stream).is_ok();
    }

    // Unknown service.
    write_fail(stream, &format!("unknown service: {request}")).is_ok()
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum ShellProto {
    /// `shell:<cmd>` — raw stdout until EOF.
    V1,
    /// `shell,v2,...,raw:<cmd>` — channel-framed packets.
    V2,
    /// `shell,...,raw:` interactive or `exec:`-style raw stream.
    Raw,
}

fn shell_reply_for(
    state: &Arc<Mutex<FakeState>>,
    serial: Option<&str>,
    command: &str,
) -> ShellReply {
    let st = lock_state(state);
    for rule in &st.shell_rules {
        if let Some(s) = &rule.serial
            && serial != Some(s.as_str())
        {
            continue;
        }
        if rule.needle.is_empty() || command.contains(&rule.needle) {
            return rule.reply.clone();
        }
    }
    ShellReply::default()
}

fn handle_shell(
    stream: &mut TcpStream,
    state: &Arc<Mutex<FakeState>>,
    serial: Option<&str>,
    command: &str,
    proto: ShellProto,
) -> bool {
    let reply = shell_reply_for(state, serial, command);
    if !reply.delay.is_zero() {
        std::thread::sleep(reply.delay);
    }
    if let Some(fail) = &reply.adb_fail {
        return write_fail(stream, fail).is_ok();
    }
    if write_okay(stream).is_err() {
        return false;
    }
    let ok = match proto {
        ShellProto::V1 | ShellProto::Raw => {
            if !reply.stdout.is_empty() {
                let _ = stream.write_all(&reply.stdout);
            }
            // stderr is merged into stdout for v1 clients that asked for it.
            let _ = stream.write_all(&reply.stderr);
            true
        }
        ShellProto::V2 => {
            // channel 1 = stdout, 2 = stderr, 3 = exit status (1 byte).
            for (channel, payload) in [(1u8, &reply.stdout), (2u8, &reply.stderr)] {
                if payload.is_empty() {
                    continue;
                }
                let mut pkt = Vec::with_capacity(5 + payload.len());
                pkt.push(channel);
                pkt.extend_from_slice(
                    &(u32::try_from(payload.len()).unwrap_or(u32::MAX)).to_le_bytes(),
                );
                pkt.extend_from_slice(payload);
                if stream.write_all(&pkt).is_err() {
                    return false;
                }
            }
            let pkt = [3u8, 1, 0, 0, 0, reply.exit_code];
            stream.write_all(&pkt).is_ok()
        }
    };
    // Both arms end by half-closing and draining client input.
    if ok {
        let _ = stream.shutdown(std::net::Shutdown::Write);
        drain_until_eof(stream);
    }
    ok
}

/// Read and discard until the peer closes or a shutdown is observed.
/// Read timeouts (poll interval) are ignored.
fn drain_until_eof(stream: &mut TcpStream) {
    let mut sink = [0u8; 4096];
    loop {
        match stream.read(&mut sink) {
            Ok(0) => return,
            Ok(_) => {}
            Err(e)
                if e.kind() == std::io::ErrorKind::TimedOut
                    || e.kind() == std::io::ErrorKind::WouldBlock => {}
            Err(_) => return,
        }
    }
}

fn handle_exec(
    stream: &mut TcpStream,
    state: &Arc<Mutex<FakeState>>,
    serial: Option<&str>,
    command: &str,
) -> bool {
    // `exec:` goes through bidirectional_session — raw stream both ways.
    // Reuse the shell rule engine; reply bytes are raw stdout.
    let reply = shell_reply_for(state, serial, command);
    if !reply.delay.is_zero() {
        std::thread::sleep(reply.delay);
    }
    if let Some(fail) = &reply.adb_fail {
        return write_fail(stream, fail).is_ok();
    }
    if write_okay(stream).is_err() {
        return false;
    }
    if !reply.stdout.is_empty() {
        let _ = stream.write_all(&reply.stdout);
    }
    let _ = stream.write_all(&reply.stderr);
    let _ = stream.shutdown(std::net::Shutdown::Write);
    drain_until_eof(stream);
    true
}

fn handle_install(
    stream: &mut TcpStream,
    state: &Arc<Mutex<FakeState>>,
    shutdown: &Arc<AtomicBool>,
    request: &str,
) -> bool {
    // `exec:cmd package 'install' -S <size>` → OKAY, client streams the APK,
    // then reads a text response. Parse the declared size and consume it.
    let size = request
        .rsplit("-S ")
        .next()
        .and_then(|s| s.split_whitespace().next())
        .and_then(|s| s.parse::<usize>().ok())
        .unwrap_or(0);
    if write_okay(stream).is_err() {
        return false;
    }
    // Consume the APK payload so the client's write doesn't block. Poll
    // timeouts are NOT eof — keep waiting (like `read_full`) or a slow
    // writer makes us answer early; the leftover payload would then be
    // parsed as the next framed request and the socket closed with unread
    // data, resetting the client's connection (os error 10054).
    let mut remaining = size;
    let mut buf = [0u8; 65536];
    while remaining > 0 {
        if shutdown.load(Ordering::SeqCst) {
            return false;
        }
        let want = remaining.min(buf.len());
        match stream.read(&mut buf[..want]) {
            Ok(0) => break,
            Ok(n) => remaining -= n,
            Err(e)
                if e.kind() == std::io::ErrorKind::TimedOut
                    || e.kind() == std::io::ErrorKind::WouldBlock => {}
            Err(_) => break,
        }
    }
    let package = extract_install_package(request);
    if !package.is_empty() {
        lock_state(state)
            .device_files
            .insert(format!("apk:{package}"), Vec::new());
    }
    let _ = stream.write_all(b"Success\n");
    let _ = stream.flush();
    true
}

fn extract_install_package(request: &str) -> String {
    // exec:cmd package 'install' -S 123 /data/app/x.apk
    request
        .rsplit('/')
        .next()
        .and_then(|s| s.strip_suffix(".apk"))
        .unwrap_or("")
        .to_string()
}

// ---------- sync: protocol ----------

/// `read_exact` that treats poll-interval `TimedOut`/`WouldBlock` errors as
/// "no data yet" and keeps waiting until `shutdown` is set. Accepted
/// sockets carry a short read timeout so the accept loop can notice fake
/// shutdown; streaming protocols must not mistake it for EOF.
fn read_full(
    stream: &mut TcpStream,
    buf: &mut [u8],
    shutdown: &Arc<AtomicBool>,
) -> std::io::Result<()> {
    let mut filled = 0;
    while filled < buf.len() {
        if shutdown.load(Ordering::SeqCst) {
            return Err(std::io::Error::new(
                std::io::ErrorKind::Interrupted,
                "fake adb shutdown",
            ));
        }
        match stream.read(&mut buf[filled..]) {
            Ok(0) => {
                return Err(std::io::Error::new(
                    std::io::ErrorKind::UnexpectedEof,
                    "eof",
                ));
            }
            Ok(n) => filled += n,
            Err(e)
                if e.kind() == std::io::ErrorKind::TimedOut
                    || e.kind() == std::io::ErrorKind::WouldBlock => {}
            Err(e) => return Err(e),
        }
    }
    Ok(())
}

fn handle_sync(
    stream: &mut TcpStream,
    state: &Arc<Mutex<FakeState>>,
    shutdown: &Arc<AtomicBool>,
) -> bool {
    loop {
        if shutdown.load(Ordering::SeqCst) {
            return false;
        }
        let mut cmd = [0u8; 4];
        if read_full(stream, &mut cmd, shutdown).is_err() {
            return false;
        }
        match &cmd {
            b"SEND" => {
                if !sync_send(stream, state, shutdown) {
                    return false;
                }
            }
            b"RECV" => {
                if !sync_recv(stream, state, shutdown) {
                    return false;
                }
            }
            b"STAT" => {
                if !sync_stat(stream, state, shutdown) {
                    return false;
                }
            }
            b"LIST" => {
                if !sync_list(stream, state, shutdown) {
                    return false;
                }
            }
            _ => return false,
        }
    }
}

/// Upper bound for sync-protocol payloads (paths and DATA chunks).
const MAX_SYNC_PAYLOAD: usize = 256 * 1024 * 1024;

fn sync_len(len_buf: [u8; 4]) -> std::io::Result<usize> {
    let len = usize::try_from(u32::from_le_bytes(len_buf)).unwrap_or(usize::MAX);
    if len > MAX_SYNC_PAYLOAD {
        return Err(std::io::Error::new(
            std::io::ErrorKind::InvalidData,
            "sync payload too large",
        ));
    }
    Ok(len)
}

fn read_sync_path(stream: &mut TcpStream, shutdown: &Arc<AtomicBool>) -> std::io::Result<String> {
    let mut len_buf = [0u8; 4];
    read_full(stream, &mut len_buf, shutdown)?;
    let len = sync_len(len_buf)?;
    let mut path = vec![0u8; len];
    read_full(stream, &mut path, shutdown)?;
    Ok(String::from_utf8_lossy(&path).into_owned())
}

fn sync_send(
    stream: &mut TcpStream,
    state: &Arc<Mutex<FakeState>>,
    shutdown: &Arc<AtomicBool>,
) -> bool {
    // path comes as "<remote>,0777"
    let raw_path = match read_sync_path(stream, shutdown) {
        Ok(p) => p,
        Err(_) => return false,
    };
    let remote_path = raw_path.split(',').next().unwrap_or(&raw_path).to_string();
    let mut data = Vec::new();
    loop {
        let mut header = [0u8; 4];
        if read_full(stream, &mut header, shutdown).is_err() {
            return false;
        }
        match &header {
            b"DATA" => {
                let mut len_buf = [0u8; 4];
                if read_full(stream, &mut len_buf, shutdown).is_err() {
                    return false;
                }
                let len = match sync_len(len_buf) {
                    Ok(l) => l,
                    Err(_) => return false,
                };
                let mut chunk = vec![0u8; len];
                if read_full(stream, &mut chunk, shutdown).is_err() {
                    return false;
                }
                data.extend_from_slice(&chunk);
            }
            b"DONE" => {
                let mut mtime = [0u8; 4];
                let _ = read_full(stream, &mut mtime, shutdown);
                lock_state(state).device_files.insert(remote_path, data);
                return stream.write_all(b"OKAY\0\0\0\0").is_ok();
            }
            b"FAIL" => return false,
            _ => return false,
        }
    }
}

fn sync_recv(
    stream: &mut TcpStream,
    state: &Arc<Mutex<FakeState>>,
    shutdown: &Arc<AtomicBool>,
) -> bool {
    let path = match read_sync_path(stream, shutdown) {
        Ok(p) => p,
        Err(_) => return false,
    };
    let st = lock_state(state);
    if let Some(bytes) = st.device_files.get(&path) {
        let bytes = bytes.clone();
        drop(st);
        // Send DATA chunks then DONE.
        let mut offset = 0usize;
        while offset < bytes.len() {
            let chunk = &bytes[offset..(offset + 65536).min(bytes.len())];
            if stream.write_all(b"DATA").is_err()
                || stream
                    .write_all(&(u32::try_from(chunk.len()).unwrap_or(u32::MAX)).to_le_bytes())
                    .is_err()
                || stream.write_all(chunk).is_err()
            {
                return false;
            }
            offset += chunk.len();
        }
        stream.write_all(b"DONE\0\0\0\0").is_ok()
    } else {
        // FAIL + u32 len + msg
        let msg = format!("no such file: {path}");
        stream.write_all(b"FAIL").is_ok()
            && stream
                .write_all(&(u32::try_from(msg.len()).unwrap_or(u32::MAX)).to_le_bytes())
                .is_ok()
            && stream.write_all(msg.as_bytes()).is_ok()
    }
}

fn sync_stat(
    stream: &mut TcpStream,
    state: &Arc<Mutex<FakeState>>,
    shutdown: &Arc<AtomicBool>,
) -> bool {
    let path = match read_sync_path(stream, shutdown) {
        Ok(p) => p,
        Err(_) => return false,
    };
    let st = lock_state(state);
    if let Some(bytes) = st.device_files.get(&path) {
        let size = u32::try_from(bytes.len()).unwrap_or(u32::MAX);
        drop(st);
        // STAT + u32 perm + u32 size + u32 mtime
        let mut resp = Vec::with_capacity(16);
        resp.extend_from_slice(b"STAT");
        resp.extend_from_slice(&0o100_644u32.to_le_bytes());
        resp.extend_from_slice(&size.to_le_bytes());
        resp.extend_from_slice(&0u32.to_le_bytes());
        stream.write_all(&resp).is_ok()
    } else {
        let msg = format!("no such file: {path}");
        stream.write_all(b"FAIL").is_ok()
            && stream
                .write_all(&(u32::try_from(msg.len()).unwrap_or(u32::MAX)).to_le_bytes())
                .is_ok()
            && stream.write_all(msg.as_bytes()).is_ok()
    }
}

fn sync_list(
    stream: &mut TcpStream,
    state: &Arc<Mutex<FakeState>>,
    shutdown: &Arc<AtomicBool>,
) -> bool {
    let dir = match read_sync_path(stream, shutdown) {
        Ok(p) => p,
        Err(_) => return false,
    };
    let st = lock_state(state);
    let prefix = if dir.ends_with('/') {
        dir
    } else {
        format!("{dir}/")
    };
    let mut entries: Vec<(String, u32)> = st
        .device_files
        .keys()
        .filter_map(|p| {
            p.strip_prefix(&prefix).and_then(|rest| {
                if rest.is_empty() || rest.contains('/') {
                    None
                } else {
                    Some((
                        rest.to_string(),
                        u32::try_from(st.device_files[p].len()).unwrap_or(u32::MAX),
                    ))
                }
            })
        })
        .collect();
    entries.sort();
    drop(st);
    for (name, size) in entries {
        let mut dent = Vec::with_capacity(20 + name.len());
        dent.extend_from_slice(b"DENT");
        dent.extend_from_slice(&0o100_644u32.to_le_bytes()); // mode
        dent.extend_from_slice(&size.to_le_bytes());
        dent.extend_from_slice(&0u32.to_le_bytes()); // mtime
        dent.extend_from_slice(&(u32::try_from(name.len()).unwrap_or(u32::MAX)).to_le_bytes());
        dent.extend_from_slice(name.as_bytes());
        if stream.write_all(&dent).is_err() {
            return false;
        }
    }
    stream
        .write_all(b"DONE\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0")
        .is_ok()
}

// ---------- framebuffer ----------

fn handle_framebuffer(stream: &mut TcpStream, state: &Arc<Mutex<FakeState>>) -> bool {
    let st = lock_state(state);
    let Some((width, height, rgba)) = st.framebuffer.clone() else {
        return write_fail_after_okay(stream);
    };
    drop(st);
    // Version 1 = RGBA_8888. Info struct: 12 u32 LE fields.
    let size = u32::try_from(rgba.len()).unwrap_or(u32::MAX);
    let mut payload = Vec::with_capacity(4 + 48 + rgba.len());
    payload.extend_from_slice(&1u32.to_le_bytes()); // version
    for v in [
        32u32, // bpp
        size, width, height, 0,  // red offset
        8,  // red length
        16, // blue offset
        8,  // blue length
        8,  // green offset
        8,  // green length
        24, // alpha offset
        8,  // alpha length
    ] {
        payload.extend_from_slice(&v.to_le_bytes());
    }
    payload.extend_from_slice(&rgba);
    stream.write_all(&payload).is_ok()
}

fn write_fail_after_okay(stream: &mut TcpStream) -> bool {
    // framebuffer_inner reads raw bytes after OKAY — there is no FAIL
    // framing at this stage; send a bogus version to force an error.
    stream.write_all(&9u32.to_le_bytes()).is_ok()
}

// ---------- forwards / reverses ----------

fn handle_forward(
    stream: &mut TcpStream,
    state: &Arc<Mutex<FakeState>>,
    shutdown: &Arc<AtomicBool>,
    selected: &mut Option<String>,
    spec: &str,
    reverse: bool,
) -> bool {
    // spec = "{local};{remote}" e.g. "tcp:5038;tcp:6790"
    let (local, remote) = match spec.split_once(';') {
        Some((l, r)) => (l.to_string(), r.to_string()),
        None => return write_fail(stream, "bad forward spec").is_ok(),
    };
    {
        let mut st = lock_state(state);
        st.forwards.push(ForwardRecord {
            serial: selected.clone(),
            local: local.clone(),
            remote: remote.clone(),
            reverse,
        });
    }
    if reverse {
        // reverse:forward — device dials the host; nothing to proxy here.
        // The test connects to the manager's listener directly.
        return write_okay(stream).is_ok();
    }
    if let Some(port) = local.strip_prefix("tcp:")
        && let Ok(port) = port.parse::<u16>()
    {
        if spawn_forward_proxy(state, shutdown, port, &remote) {
            return write_okay(stream).is_ok();
        }
        return write_fail(stream, "forward bind failed").is_ok();
    }
    // Unsupported local spec — accept silently.
    write_okay(stream).is_ok()
}

fn spawn_forward_proxy(
    state: &Arc<Mutex<FakeState>>,
    shutdown: &Arc<AtomicBool>,
    local_port: u16,
    remote_spec: &str,
) -> bool {
    let bind: SocketAddr = match format!("127.0.0.1:{local_port}").parse() {
        Ok(a) => a,
        Err(_) => return false,
    };
    let listener = match TcpListener::bind(bind) {
        Ok(l) => l,
        Err(_) => return false,
    };
    let listener_addr = match listener.local_addr() {
        Ok(a) => a,
        Err(_) => return false,
    };
    listener.set_nonblocking(true).ok();

    let proxy_shutdown = Arc::new(AtomicBool::new(false));
    let thread_shutdown = Arc::clone(shutdown);
    let thread_proxy_shutdown = Arc::clone(&proxy_shutdown);
    let thread_state = Arc::clone(state);
    let remote_spec = remote_spec.to_string();
    let handle = std::thread::Builder::new()
        .name("fake-adb-forward".into())
        .spawn(move || {
            while !thread_shutdown.load(Ordering::SeqCst)
                && !thread_proxy_shutdown.load(Ordering::SeqCst)
            {
                match listener.accept() {
                    Ok((client, _)) => {
                        let target = resolve_remote(&thread_state, &remote_spec);
                        let _ = std::thread::Builder::new()
                            .name("fake-adb-forward-conn".into())
                            .spawn(move || proxy_conn(client, target));
                    }
                    Err(e) if e.kind() == std::io::ErrorKind::WouldBlock => {
                        std::thread::sleep(Duration::from_millis(20));
                    }
                    // Same transient-error tolerance as `accept_loop` — a
                    // single failed `accept` must not close the forward
                    // listener for the rest of the test.
                    Err(_) => {
                        std::thread::sleep(Duration::from_millis(20));
                    }
                }
            }
        })
        .ok();

    let mut st = lock_state(state);
    st.proxy_shutdowns.push(proxy_shutdown);
    st.proxy_listeners.push(listener_addr);
    if let Some(h) = handle {
        st.proxy_threads.push(h);
    }
    true
}

fn resolve_remote(state: &Arc<Mutex<FakeState>>, remote_spec: &str) -> Option<SocketAddr> {
    let st = lock_state(state);
    if let Some(addr) = st.device_endpoints.get(remote_spec) {
        return Some(*addr);
    }
    if let Some(port_str) = remote_spec.strip_prefix("tcp:")
        && let Ok(port) = port_str.parse::<u16>()
    {
        return Some(SocketAddr::new(Ipv4Addr::LOCALHOST.into(), port));
    }
    None
}

fn proxy_conn(client: TcpStream, target: Option<SocketAddr>) {
    let Some(target) = target else {
        return; // unmapped localabstract etc. — drop
    };
    let Ok(server) = TcpStream::connect(target) else {
        return;
    };
    let _ = client.set_read_timeout(Some(Duration::from_secs(30)));
    let _ = server.set_read_timeout(Some(Duration::from_secs(30)));
    // client → server
    let mut cr = match client.try_clone() {
        Ok(s) => s,
        Err(_) => return,
    };
    let mut sw = match server.try_clone() {
        Ok(s) => s,
        Err(_) => return,
    };
    let t1 = std::thread::spawn(move || {
        let mut buf = [0u8; 65536];
        loop {
            match cr.read(&mut buf) {
                Ok(0) | Err(_) => break,
                Ok(n) => {
                    if sw.write_all(&buf[..n]).is_err() {
                        break;
                    }
                }
            }
        }
        let _ = sw.shutdown(std::net::Shutdown::Write);
    });
    // server → client
    let mut sr = match server.try_clone() {
        Ok(s) => s,
        Err(_) => return,
    };
    let mut cw = match client.try_clone() {
        Ok(s) => s,
        Err(_) => return,
    };
    let t2 = std::thread::spawn(move || {
        let mut buf = [0u8; 65536];
        loop {
            match sr.read(&mut buf) {
                Ok(0) | Err(_) => break,
                Ok(n) => {
                    if cw.write_all(&buf[..n]).is_err() {
                        break;
                    }
                }
            }
        }
        let _ = cw.shutdown(std::net::Shutdown::Write);
    });
    let _ = t1.join();
    let _ = t2.join();
}

fn remove_proxy(state: &Arc<Mutex<FakeState>>, local: &str) {
    let mut st = lock_state(state);
    st.forwards
        .retain(|f| f.local != local && f.remote != local);
    // Shut down the proxy listening on this local spec.
    if let Some(port_str) = local.strip_prefix("tcp:")
        && let Ok(port) = port_str.parse::<u16>()
    {
        let addr: SocketAddr = format!("127.0.0.1:{port}")
            .parse()
            .unwrap_or_else(|_| SocketAddr::new(Ipv4Addr::LOCALHOST.into(), port));
        if let Some(i) = st.proxy_listeners.iter().position(|a| *a == addr) {
            if let Some(flag) = st.proxy_shutdowns.get(i) {
                flag.store(true, Ordering::SeqCst);
            }
            let _ = TcpStream::connect(addr);
        }
    }
}

fn remove_all_proxies(state: &Arc<Mutex<FakeState>>) {
    let mut st = lock_state(state);
    st.forwards.clear();
    for flag in &st.proxy_shutdowns {
        flag.store(true, Ordering::SeqCst);
    }
    for addr in st.proxy_listeners.clone() {
        let _ = TcpStream::connect(addr);
    }
}

// ---------- track-devices ----------

fn track_devices(
    stream: &mut TcpStream,
    state: &Arc<Mutex<FakeState>>,
    shutdown: &Arc<AtomicBool>,
) -> bool {
    let mut last_body = Vec::new();
    loop {
        if shutdown.load(Ordering::SeqCst) {
            return false;
        }
        let body = {
            let st = lock_state(state);
            devices_short_body(&st)
        };
        if body != last_body || last_body.is_empty() {
            if write_body(stream, &body).is_err() {
                return false;
            }
            last_body = body;
        }
        std::thread::sleep(Duration::from_millis(100));
    }
}

#[cfg(test)]
mod smoke_tests {
    use super::*;
    use crate::adb::AdbManager;

    #[test]
    fn manager_version_devices_shell() {
        let fake = FakeAdb::start_with(vec![FakeDevice::ready("emulator-5554")]);
        fake.shell_text("getprop", "34\n");
        let mgr = AdbManager::new().unwrap();

        let (up, ver, _) = mgr.get_adb_info();
        assert!(up);
        assert!(ver.is_some());

        let devs = mgr.list_devices().unwrap();
        assert_eq!(devs.len(), 1);
        assert_eq!(devs[0].serial, "emulator-5554");
        assert_eq!(devs[0].state, "device");

        let r = mgr.shell(Some("emulator-5554"), "getprop ro.build.version.release");
        assert!(r.success, "shell failed: {:?}", r.error);
        assert_eq!(r.output.as_deref(), Some("34\n"));
    }

    #[test]
    fn manager_push_pull() {
        let fake = FakeAdb::start_with(vec![FakeDevice::ready("emu")]);
        let mgr = AdbManager::new().unwrap();

        let local = std::env::temp_dir().join("fake_adb_smoke_push.bin");
        std::fs::write(&local, b"hello-adb").unwrap();
        let r = mgr.push(
            Some("emu"),
            local.to_str().unwrap(),
            "/data/local/tmp/x.bin",
        );
        assert!(r.success, "push failed: {:?}", r.error);
        assert_eq!(
            fake.pushed_file("/data/local/tmp/x.bin").as_deref(),
            Some(&b"hello-adb"[..])
        );

        fake.seed_file("/sdcard/out.txt", b"pulled-bytes");
        let out = std::env::temp_dir().join("fake_adb_smoke_pull.bin");
        let r = mgr.pull(Some("emu"), "/sdcard/out.txt", out.to_str().unwrap());
        assert!(r.success, "pull failed: {:?}", r.error);
        assert_eq!(std::fs::read(&out).unwrap(), b"pulled-bytes");
        let _ = std::fs::remove_file(&local);
        let _ = std::fs::remove_file(&out);
    }

    #[test]
    fn manager_shell_fail_and_framebuffer() {
        let fake = FakeAdb::start_with(vec![FakeDevice::ready("emu")]);
        fake.on_shell(Some("emu"), "badcmd", ShellReply::fail("device offline"));
        let mgr = AdbManager::new().unwrap();

        let r = mgr.shell(Some("emu"), "badcmd");
        assert!(!r.success);

        // 2x2 RGBA framebuffer
        fake.set_framebuffer(2, 2, vec![255u8; 2 * 2 * 4]);
        let img = mgr.framebuffer(Some("emu"));
        assert!(img.is_ok(), "framebuffer failed: {:?}", img.err());
    }
}
