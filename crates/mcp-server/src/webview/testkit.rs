//! Test kit for WebView/CDP tests — compiled only under `cfg(test)`.
//!
//! [`FakeCdp`] is an in-process fake Chrome DevTools Protocol endpoint: one
//! TCP listener that serves the DevTools `/json` HTTP discovery document and
//! accepts WebSocket connections speaking CDP JSON-RPC. [`TestSession`]
//! installs a [`WebViewSession`] backed by a [`FakeCdp`] into the global
//! session slot so `pw_*` tools can be exercised without hardware or a real
//! ADB forward.

use crate::playwright::PlaywrightController;
use crate::webview::{CdpClient, WebViewSession, clear_session_for_test, install_session_for_test};
use futures_util::{SinkExt, StreamExt};
use serde_json::{Value, json};
use std::collections::VecDeque;
use std::net::SocketAddr;
use std::sync::{Arc, Mutex, MutexGuard};
use std::time::Duration;
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::{TcpListener, TcpStream};
use tokio::sync::{Notify, mpsc};
use tokio_tungstenite::WebSocketStream;
use tokio_tungstenite::accept_async;
use tokio_tungstenite::tungstenite::Message;

/// How the fake CDP server should answer one incoming request.
#[derive(Clone, Debug)]
pub(crate) enum CdpReply {
    /// Send `{"id":N,"result":<value>}` — `value` is the full CDP `result`
    /// object (for `Runtime.evaluate` use [`CdpReply::eval_value`]).
    Result(Value),
    /// Send `{"id":N,"error":{"code":-1,"message":<msg>}}`.
    Error(String),
    /// Record the request but never send a response (client times out).
    Hang,
    /// Close the WebSocket without answering (pending requests fail).
    Close,
}

impl CdpReply {
    /// Successful `Runtime.evaluate`-style result carrying `value`.
    pub(crate) fn eval_value(value: Value) -> Self {
        Self::Result(json!({"result": {"value": value}}))
    }

    /// `Runtime.evaluate` result with a boolean `value`.
    #[expect(
        clippy::fn_params_excessive_bools,
        reason = "test helper mirrors the CDP boolean result shape"
    )]
    pub(crate) fn eval_bool(b: bool) -> Self {
        Self::eval_value(json!(b))
    }

    /// `Runtime.evaluate` result with a string `value`.
    pub(crate) fn eval_string(s: impl Into<String>) -> Self {
        Self::eval_value(json!(s.into()))
    }

    /// `Runtime.evaluate` result with an integer `value`.
    pub(crate) fn eval_i64(n: i64) -> Self {
        Self::eval_value(json!(n))
    }

    /// `Runtime.evaluate` result whose JS threw (`exceptionDetails`).
    pub(crate) fn eval_exception(description: &str) -> Self {
        Self::Result(json!({
            "exceptionDetails": {"exception": {"description": description}},
            "result": {"type": "object", "value": null},
        }))
    }
}

impl Default for CdpReply {
    fn default() -> Self {
        Self::Result(json!({"result": {"type": "undefined"}}))
    }
}

/// Command sent from the test to a live fake-CDP connection.
#[derive(Clone, Debug)]
pub(crate) enum ServerCmd {
    /// Send a WebSocket message to the client.
    Message(Message),
    /// Write raw bytes to the socket, bypassing WebSocket framing (used to
    /// trigger client-side protocol errors).
    Raw(Vec<u8>),
    /// Perform a graceful WebSocket close handshake, then drop.
    Close,
}

/// State shared between the accept loop, HTTP handler and every connection
/// task. Locked only for short, non-await critical sections.
#[derive(Default)]
struct Shared {
    /// First-match-wins reply rules keyed by a substring of the request's
    /// `params.expression` (or the whole request JSON when absent).
    rules: Vec<(String, CdpReply)>,
    /// FIFO replies consumed before rules are consulted (scripted sequences).
    script: VecDeque<CdpReply>,
    /// Reply used when no rule or scripted entry matches.
    default: CdpReply,
    /// Every parsed JSON request received, in order.
    requests: Vec<Value>,
    /// Body served for `GET /json` (DevTools page list).
    pages: Value,
}

/// Raise the global `log` max level so `trace!`/`debug!` argument expressions
/// are evaluated in tests. `log`'s runtime max level defaults to `Off` until a
/// logger is installed, which would leave those argument lines uncovered.
pub(crate) fn enable_trace_logs() {
    log::set_max_level(log::LevelFilter::Trace);
}

/// Lock a mutex, recovering from poisoning (a panicking test must not wedge
/// later tests).
fn lock_state<T>(mutex: &Mutex<T>) -> MutexGuard<'_, T> {
    mutex
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner)
}

/// In-process fake CDP endpoint. See module docs.
pub(crate) struct FakeCdp {
    addr: SocketAddr,
    shared: Arc<Mutex<Shared>>,
    conns: Arc<Mutex<Vec<mpsc::UnboundedSender<ServerCmd>>>>,
    notify: Arc<Notify>,
    /// Ends the accept loop when notified (see [`FakeCdp::shutdown`]).
    shutdown: Arc<Notify>,
    accept_task: tokio::task::JoinHandle<()>,
}

impl FakeCdp {
    /// Start a fake CDP endpoint on `127.0.0.1:0`.
    pub(crate) async fn start() -> Self {
        enable_trace_logs();
        let listener = TcpListener::bind("127.0.0.1:0")
            .await
            .expect("fake cdp: bind 127.0.0.1:0");
        let addr = listener.local_addr().expect("fake cdp: local_addr");
        let shared = Arc::new(Mutex::new(Shared {
            default: CdpReply::Result(json!({"result": {"type": "undefined"}})),
            pages: json!([{
                "id": "1",
                "type": "page",
                "title": "fake",
                "url": "http://localhost/",
                "webSocketDebuggerUrl": format!("ws://{addr}/devtools/page/1"),
            }]),
            ..Shared::default()
        }));
        let conns = Arc::new(Mutex::new(Vec::new()));
        let notify = Arc::new(Notify::new());
        let shutdown = Arc::new(Notify::new());
        let accept_task = {
            let shared = Arc::clone(&shared);
            let conns = Arc::clone(&conns);
            let notify = Arc::clone(&notify);
            let shutdown = Arc::clone(&shutdown);
            tokio::spawn(async move {
                loop {
                    // `accept` errors and the shutdown signal both surface as
                    // `None`, ending the loop and dropping the listener.
                    let accepted = tokio::select! {
                        result = listener.accept() => result.ok(),
                        () = shutdown.notified() => None,
                    };
                    let Some((stream, _peer)) = accepted else {
                        break;
                    };
                    let shared = Arc::clone(&shared);
                    let conns = Arc::clone(&conns);
                    let notify = Arc::clone(&notify);
                    tokio::spawn(async move {
                        handle_conn(stream, shared, conns, notify).await;
                    });
                }
            })
        };
        Self {
            addr,
            shared,
            conns,
            notify,
            shutdown,
            accept_task,
        }
    }

    /// Stop the accept loop and wait for it to exit. Already-open connections
    /// are unaffected; the listener is dropped with the accept task.
    pub(crate) async fn shutdown(&mut self) {
        self.shutdown.notify_one();
        let _ = tokio::time::timeout(Duration::from_secs(5), &mut self.accept_task).await;
    }

    /// Socket address the endpoint listens on.
    pub(crate) const fn addr(&self) -> SocketAddr {
        self.addr
    }

    /// Port the endpoint listens on.
    pub(crate) const fn port(&self) -> u16 {
        self.addr.port()
    }

    /// `ws://` URL a CDP client would use for this endpoint.
    pub(crate) fn ws_url(&self) -> String {
        format!("ws://{}/devtools/page/1", self.addr)
    }

    /// Register a reply rule: the first rule (in registration order) whose
    /// `needle` is contained in the request match key wins. `needle` is
    /// matched against `params.expression` for `Runtime.evaluate` requests,
    /// or against the whole serialized request otherwise.
    pub(crate) fn add_rule(&self, needle: &str, reply: CdpReply) {
        lock_state(&self.shared)
            .rules
            .push((needle.to_string(), reply));
    }

    /// Queue scripted replies consumed in FIFO order before rules/default.
    pub(crate) fn script(&self, replies: &[CdpReply]) {
        lock_state(&self.shared)
            .script
            .extend(replies.iter().cloned());
    }

    /// Replace the body served for `GET /json`.
    pub(crate) fn set_pages(&self, pages: Value) {
        lock_state(&self.shared).pages = pages;
    }

    /// All parsed JSON requests received so far.
    pub(crate) fn requests(&self) -> Vec<Value> {
        lock_state(&self.shared).requests.clone()
    }

    /// Send a WebSocket message to every connected client.
    pub(crate) fn send_message(&self, msg: Message) {
        let conns = lock_state(&self.conns);
        for tx in conns.iter() {
            let _ = tx.send(ServerCmd::Message(msg.clone()));
        }
    }

    /// Write raw (non-WebSocket-framed) bytes to every connected client.
    pub(crate) fn send_raw(&self, bytes: &[u8]) {
        let conns = lock_state(&self.conns);
        for tx in conns.iter() {
            let _ = tx.send(ServerCmd::Raw(bytes.to_vec()));
        }
    }

    /// Gracefully close every connected client (WebSocket close handshake).
    pub(crate) fn close_all(&self) {
        let conns = lock_state(&self.conns);
        for tx in conns.iter() {
            let _ = tx.send(ServerCmd::Close);
        }
    }
}

impl Drop for FakeCdp {
    fn drop(&mut self) {
        self.accept_task.abort();
        self.notify.notify_waiters();
        let conns = std::mem::take(&mut *lock_state(&self.conns));
        for tx in conns {
            let _ = tx.send(ServerCmd::Close);
        }
    }
}

/// The match key used for reply rules: `params.expression` for evaluate
/// calls, otherwise the whole serialized request.
fn match_key(req: &Value) -> String {
    req.pointer("/params/expression")
        .and_then(Value::as_str)
        .map_or_else(|| req.to_string(), str::to_string)
}

/// Handle one TCP connection: HTTP `/json` discovery or WebSocket CDP.
async fn handle_conn(
    mut stream: TcpStream,
    shared: Arc<Mutex<Shared>>,
    conns: Arc<Mutex<Vec<mpsc::UnboundedSender<ServerCmd>>>>,
    notify: Arc<Notify>,
) {
    // Peek (without consuming) until the HTTP header block is complete so a
    // WebSocket upgrade can be handed to `accept_async` untouched.
    let mut buf = [0u8; 8192];
    let head_len = loop {
        match stream.peek(&mut buf).await {
            Ok(0) | Err(_) => return,
            Ok(n) => {
                let text = String::from_utf8_lossy(&buf[..n]);
                if let Some(pos) = text.find("\r\n\r\n") {
                    break pos + 4;
                }
                if n == buf.len() {
                    return;
                }
            }
        }
        tokio::time::sleep(Duration::from_millis(2)).await;
    };
    let head = String::from_utf8_lossy(&buf[..head_len]).to_lowercase();
    let is_ws = head.contains("upgrade: websocket") || head.contains("sec-websocket-key");
    if is_ws {
        let Ok(ws) = accept_async(stream).await else {
            return;
        };
        let (tx, rx) = mpsc::unbounded_channel();
        lock_state(&conns).push(tx);
        conn_task(ws, shared, rx, notify).await;
        return;
    }
    // Plain HTTP — consume the request head and answer with the page list.
    let mut req_buf = vec![0u8; head_len];
    let _ = stream.read_exact(&mut req_buf).await;
    let pages = lock_state(&shared).pages.clone();
    let body = serde_json::to_string(&pages).unwrap_or_default();
    let resp = format!(
        "HTTP/1.1 200 OK\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}",
        body.len()
    );
    let _ = stream.write_all(resp.as_bytes()).await;
}

/// Per-connection CDP loop: inbound requests get canned/scripted replies,
/// outbound `ServerCmd`s are injected by the test.
async fn conn_task(
    mut ws: WebSocketStream<TcpStream>,
    shared: Arc<Mutex<Shared>>,
    mut rx: mpsc::UnboundedReceiver<ServerCmd>,
    notify: Arc<Notify>,
) {
    loop {
        // `biased` polls the shutdown notify first so `FakeCdp::drop`'s
        // `notify_waiters` deterministically wins over queued commands.
        tokio::select! {
            biased;
            () = notify.notified() => break,
            inbound = ws.next() => {
                match inbound {
                    Some(Ok(Message::Text(text))) => {
                        if !handle_text(&mut ws, &shared, &text).await {
                            break;
                        }
                    }
                    Some(Ok(_) | Err(_)) | None => break,
                }
            }
            cmd = rx.recv() => {
                match cmd {
                    Some(ServerCmd::Message(msg)) => {
                        // A failed send means the peer is gone; the next
                        // `ws.next()` observes the closed stream and breaks.
                        let _ = ws.send(msg).await;
                    }
                    Some(ServerCmd::Raw(bytes)) => {
                        let _ = ws.get_mut().write_all(&bytes).await;
                    }
                    Some(ServerCmd::Close) | None => {
                        let _ = ws.close(None).await;
                        break;
                    }
                }
            }
        }
    }
}

/// Record a request and send its reply. Returns `false` when the connection
/// should be closed (reply was [`CdpReply::Close`]).
async fn handle_text(
    ws: &mut WebSocketStream<TcpStream>,
    shared: &Arc<Mutex<Shared>>,
    text: &str,
) -> bool {
    let parsed: Option<Value> = serde_json::from_str(text).ok();
    {
        let mut st = lock_state(shared);
        st.requests
            .push(parsed.clone().unwrap_or_else(|| json!({"_raw": text})));
    }
    let Some(req) = parsed else {
        return true;
    };
    let Some(id) = req.get("id").and_then(Value::as_u64) else {
        return true;
    };
    let key = match_key(&req);
    let reply = {
        let mut st = lock_state(shared);
        st.script.pop_front().unwrap_or_else(|| {
            st.rules
                .iter()
                .find(|(needle, _)| key.contains(needle.as_str()))
                .map_or_else(|| st.default.clone(), |(_, reply)| reply.clone())
        })
    };
    let out = match reply {
        CdpReply::Result(value) => json!({"id": id, "result": value}),
        CdpReply::Error(msg) => json!({"id": id, "error": {"code": -1, "message": msg}}),
        CdpReply::Hang => return true,
        CdpReply::Close => {
            let _ = ws.close(None).await;
            return false;
        }
    };
    let _ = ws
        .send(Message::Text(
            serde_json::to_string(&out).unwrap_or_default().into(),
        ))
        .await;
    true
}

/// Serializes tests that install or observe the global [`WebViewSession`].
/// The session slot is process-global, so every test touching it must hold
/// this guard for its whole duration.
static SESSION_TEST_LOCK: tokio::sync::Mutex<()> = tokio::sync::Mutex::const_new(());

/// RAII guard serializing access to the global WebView session in tests.
pub(crate) struct SessionTestGuard {
    _lock: tokio::sync::MutexGuard<'static, ()>,
}

/// Acquire the session-test lock.
pub(crate) async fn session_test_guard() -> SessionTestGuard {
    enable_trace_logs();
    SessionTestGuard {
        _lock: SESSION_TEST_LOCK.lock().await,
    }
}

/// Start a [`FakeCdp`] and connect a [`CdpClient`] to it. No session is
/// installed — use for `CdpClient`/`PlaywrightController` unit tests.
pub(crate) async fn connect_cdp() -> (FakeCdp, CdpClient) {
    enable_trace_logs();
    let server = FakeCdp::start().await;
    let client = CdpClient::connect(&server.ws_url())
        .await
        .expect("fake cdp connect");
    (server, client)
}

/// A [`WebViewSession`] installed into the global slot, backed by a
/// [`FakeCdp`]. Hold the returned value for the test's duration; call
/// [`Self::disconnect`] (or let the next `connect` replace it) to clean up.
pub(crate) struct TestSession {
    /// The fake CDP endpoint backing the session's controller.
    pub(crate) cdp: FakeCdp,
    _guard: SessionTestGuard,
}

impl TestSession {
    /// Install a session with default CDP replies.
    pub(crate) async fn connect() -> Self {
        Self::with_rules(&[]).await
    }

    /// Install a session, pre-registering CDP reply rules.
    pub(crate) async fn with_rules(rules: &[(&str, CdpReply)]) -> Self {
        let guard = session_test_guard().await;
        let cdp = FakeCdp::start().await;
        for (needle, reply) in rules {
            cdp.add_rule(needle, reply.clone());
        }
        let client = CdpClient::connect(&cdp.ws_url())
            .await
            .expect("fake cdp connect");
        let session = WebViewSession {
            controller: PlaywrightController::new(client),
            connected_package: "com.test.app".to_string(),
            connected_socket: "com.test.app_devtools_remote".to_string(),
            local_port: 0,
            serial: "test-serial".to_string(),
        };
        install_session_for_test(session).await;
        Self { cdp, _guard: guard }
    }

    /// Remove the session from the global slot and clean it up.
    pub(crate) async fn disconnect(self) {
        clear_session_for_test().await;
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use tokio_tungstenite::connect_async;

    /// `GET /json` over plain TCP; returns the raw HTTP response.
    async fn http_get_json_raw(port: u16) -> String {
        let mut s = TcpStream::connect(("127.0.0.1", port))
            .await
            .expect("connect fake cdp");
        s.write_all(b"GET /json HTTP/1.1\r\nHost: x\r\nConnection: close\r\n\r\n")
            .await
            .expect("write request");
        let mut buf = Vec::new();
        s.read_to_end(&mut buf).await.expect("read response");
        String::from_utf8_lossy(&buf).into_owned()
    }

    #[tokio::test]
    async fn shutdown_stops_accept_loop() {
        let mut server = FakeCdp::start().await;
        server.shutdown().await;
        // The accept task exited, so the listener is gone and the port refuses
        // new connections.
        assert!(TcpStream::connect(server.addr()).await.is_err());
    }

    /// Build a `Runtime.evaluate` JSON-RPC request as a WS text message.
    fn eval_request(id: u64, expression: &str) -> Message {
        Message::Text(
            json!({
                "id": id,
                "method": "Runtime.evaluate",
                "params": {"expression": expression},
            })
            .to_string()
            .into(),
        )
    }

    /// Read one text frame from a client websocket, failing on timeout/close.
    async fn recv_text<S>(ws: &mut WebSocketStream<S>) -> String
    where
        S: tokio::io::AsyncRead + tokio::io::AsyncWrite + Unpin,
    {
        let item = tokio::time::timeout(Duration::from_secs(2), ws.next())
            .await
            .expect("timed out waiting for ws message")
            .expect("ws stream ended")
            .expect("ws error");
        item.into_text().expect("expected text frame").to_string()
    }

    /// Assert the next inbound item is *not* a successful text frame —
    /// used after close/error injections.
    async fn assert_no_text_reply<S>(ws: &mut WebSocketStream<S>)
    where
        S: tokio::io::AsyncRead + tokio::io::AsyncWrite + Unpin,
    {
        let item = tokio::time::timeout(Duration::from_secs(2), ws.next())
            .await
            .expect("timed out waiting for ws close");
        assert!(
            !matches!(item, Some(Ok(Message::Text(_)))),
            "unexpected text reply: {item:?}"
        );
    }

    #[tokio::test]
    async fn serves_json_page_list_over_http() {
        let cdp = FakeCdp::start().await;
        assert_eq!(cdp.addr().port(), cdp.port());
        let resp = http_get_json_raw(cdp.port()).await;
        assert!(resp.starts_with("HTTP/1.1 200 OK"), "bad response: {resp}");
        assert!(
            resp.contains("webSocketDebuggerUrl"),
            "missing ws url: {resp}"
        );
        assert!(resp.contains(&cdp.ws_url()), "missing page url: {resp}");

        // set_pages replaces the served document.
        cdp.set_pages(json!([]));
        let resp = http_get_json_raw(cdp.port()).await;
        assert!(resp.ends_with("\r\n\r\n[]"), "unexpected body: {resp}");
    }

    #[tokio::test]
    async fn ignores_bare_tcp_connection() {
        let cdp = FakeCdp::start().await;
        // Connect and immediately close: the server peek sees EOF and returns.
        let s = TcpStream::connect(cdp.addr()).await.expect("connect");
        drop(s);
        tokio::time::sleep(Duration::from_millis(40)).await;
        // The endpoint is still alive for real clients afterwards.
        let resp = http_get_json_raw(cdp.port()).await;
        assert!(resp.contains("webSocketDebuggerUrl"));
    }

    #[tokio::test]
    async fn drops_oversized_header_block() {
        let cdp = FakeCdp::start().await;
        let mut s = TcpStream::connect(cdp.addr()).await.expect("connect");
        // More than the 8 KiB peek buffer without a header terminator.
        let mut req = b"GET /json HTTP/1.1\r\nX-Pad: ".to_vec();
        req.extend_from_slice(&[b'a'; 9000]);
        s.write_all(&req).await.expect("write");
        tokio::time::sleep(Duration::from_millis(40)).await;
    }

    #[tokio::test]
    async fn accepts_dribbled_headers() {
        let cdp = FakeCdp::start().await;
        let mut s = TcpStream::connect(cdp.addr()).await.expect("connect");
        // Partial headers force the peek loop's retry/sleep path.
        s.write_all(b"GET /json HTTP/1.1\r\n")
            .await
            .expect("write1");
        tokio::time::sleep(Duration::from_millis(25)).await;
        s.write_all(b"Host: x\r\n\r\n").await.expect("write2");
        let mut buf = Vec::new();
        s.read_to_end(&mut buf).await.expect("read");
        let resp = String::from_utf8_lossy(&buf);
        assert!(
            resp.contains("webSocketDebuggerUrl"),
            "bad response: {resp}"
        );
    }

    #[tokio::test]
    async fn drops_failed_websocket_handshake() {
        let cdp = FakeCdp::start().await;
        let mut s = TcpStream::connect(cdp.addr()).await.expect("connect");
        // Claims a websocket upgrade but lacks the handshake headers
        // `accept_async` requires → the accept fails and the conn returns.
        s.write_all(
            b"GET /devtools/page/1 HTTP/1.1\r\nHost: x\r\nUpgrade: websocket\r\nConnection: Upgrade\r\n\r\n",
        )
        .await
        .expect("write");
        tokio::time::sleep(Duration::from_millis(40)).await;
        // A real client can still connect afterwards.
        let (_ws, _) = connect_async(cdp.ws_url()).await.expect("ws connect");
    }

    #[tokio::test]
    async fn websocket_json_rpc_roundtrip() {
        let cdp = FakeCdp::start().await;
        cdp.add_rule("Runtime.enable", CdpReply::eval_string("enabled!"));
        let (mut ws, _) = connect_async(cdp.ws_url()).await.expect("ws connect");

        // Non-JSON text → recorded as _raw, connection stays open.
        ws.send(Message::Text("not json".into()))
            .await
            .expect("send");
        // JSON without an id (event-shaped) → recorded, no reply.
        ws.send(Message::Text(
            json!({"method": "Page.frameNavigated", "params": {}})
                .to_string()
                .into(),
        ))
        .await
        .expect("send");
        // Real request → rule reply.
        ws.send(Message::Text(
            json!({"id": 7, "method": "Runtime.enable", "params": {}})
                .to_string()
                .into(),
        ))
        .await
        .expect("send");

        let resp = recv_text(&mut ws).await;
        let v: Value = serde_json::from_str(&resp).expect("response json");
        assert_eq!(v["id"], json!(7));
        assert_eq!(v["result"]["result"]["value"], json!("enabled!"));

        let reqs = cdp.requests();
        assert_eq!(reqs.len(), 3);
        assert_eq!(reqs[0]["_raw"], json!("not json"));
        assert_eq!(reqs[1]["method"], json!("Page.frameNavigated"));
        assert_eq!(reqs[2]["id"], json!(7));
    }

    #[tokio::test]
    async fn scripted_replies_are_fifo_then_default() {
        let cdp = FakeCdp::start().await;
        cdp.script(&[CdpReply::eval_i64(1), CdpReply::eval_i64(2)]);
        let (mut ws, _) = connect_async(cdp.ws_url()).await.expect("ws connect");

        for expected in [1_i64, 2] {
            ws.send(eval_request(1, "expr")).await.expect("send");
            let resp = recv_text(&mut ws).await;
            let v: Value = serde_json::from_str(&resp).expect("response json");
            assert_eq!(v["result"]["result"]["value"], json!(expected));
        }
        // Script exhausted → falls back to the default (undefined) reply.
        ws.send(eval_request(1, "expr")).await.expect("send");
        let resp = recv_text(&mut ws).await;
        let v: Value = serde_json::from_str(&resp).expect("response json");
        assert_eq!(v["result"]["result"]["type"], json!("undefined"));
    }

    #[tokio::test]
    async fn hang_reply_produces_no_response() {
        let cdp = FakeCdp::start().await;
        cdp.script(&[CdpReply::Hang]);
        let (mut ws, _) = connect_async(cdp.ws_url()).await.expect("ws connect");
        ws.send(eval_request(1, "expr")).await.expect("send");
        let item = tokio::time::timeout(Duration::from_millis(120), ws.next()).await;
        assert!(item.is_err(), "Hang reply must not respond: {item:?}");
    }

    #[tokio::test]
    async fn close_reply_closes_connection() {
        let cdp = FakeCdp::start().await;
        cdp.script(&[CdpReply::Close]);
        let (mut ws, _) = connect_async(cdp.ws_url()).await.expect("ws connect");
        ws.send(eval_request(1, "expr")).await.expect("send");
        assert_no_text_reply(&mut ws).await;
    }

    #[tokio::test]
    async fn send_message_pushes_event_to_client() {
        let cdp = FakeCdp::start().await;
        let (mut ws, _) = connect_async(cdp.ws_url()).await.expect("ws connect");
        cdp.send_message(Message::Text(
            json!({"method": "Runtime.consoleAPICalled", "params": {"type": "log"}})
                .to_string()
                .into(),
        ));
        let text = recv_text(&mut ws).await;
        assert!(text.contains("consoleAPICalled"), "unexpected: {text}");
    }

    #[tokio::test]
    async fn send_raw_injects_garbage_bytes() {
        let cdp = FakeCdp::start().await;
        let (mut ws, _) = connect_async(cdp.ws_url()).await.expect("ws connect");
        cdp.send_raw(b"\x83\x05hello");
        // The client observes a protocol error — never a text reply.
        assert_no_text_reply(&mut ws).await;
    }

    #[tokio::test]
    async fn close_all_gracefully_closes_clients() {
        let cdp = FakeCdp::start().await;
        let (mut ws, _) = connect_async(cdp.ws_url()).await.expect("ws connect");
        cdp.close_all();
        assert_no_text_reply(&mut ws).await;
    }
}
