//! Minimal blocking HTTP/1.1 client for the UiAutomator2 server reached via
//! `adb forward` on 127.0.0.1.
//!
//! A plain `TcpStream` keeps calls usable from any thread — including async
//! tool handlers — without the runtime restrictions of `reqwest::blocking`.

use std::io::{BufRead, BufReader, Read, Write};
use std::net::{Ipv4Addr, SocketAddr, TcpStream};
use std::time::Duration;

/// Parsed HTTP response.
#[derive(Debug)]
pub(super) struct HttpResponse {
    pub status: u16,
    pub body: Vec<u8>,
}

/// Render an io error without OS-localized message text — `std::io::Error`'s
/// `Display` for `ErrorKind::TimedOut` embeds the Windows message in the
/// system language (e.g. Polish "Próba połączenia nie powiodła się…"),
/// which reads as noise in the log; "timed out" says the same thing.
fn io_msg(prefix: &str, e: &std::io::Error) -> String {
    match e.kind() {
        std::io::ErrorKind::TimedOut | std::io::ErrorKind::WouldBlock => {
            format!("{prefix}: timed out")
        }
        _ => format!("{prefix}: {e}"),
    }
}

/// `set_read_timeout`/`set_write_timeout` failures are unreachable on a real
/// `TcpStream`, so this wrapper exists as a named fn (directly unit-tested)
/// rather than an inline `map_err` closure that coverage can never execute.
fn socket_timeout_msg(e: std::io::Error) -> String {
    io_msg("socket timeout", &e)
}

/// `write_all` failures after a successful connect are not reproducible with
/// a loopback peer in tests — same rationale as [`socket_timeout_msg`].
fn write_request_msg(e: std::io::Error) -> String {
    io_msg("write request", &e)
}

/// Send one request to `127.0.0.1:port` and read the full response.
pub(super) fn request(
    port: u16,
    method: &str,
    path: &str,
    body: Option<&str>,
    timeout: Duration,
) -> Result<HttpResponse, String> {
    let start = std::time::Instant::now();
    let result = send(port, method, path, body, timeout);
    match &result {
        Ok(r) => log::debug!(
            "[NET] {method} {path} → 127.0.0.1:{port} {} ({}B, {:?})",
            r.status,
            r.body.len(),
            start.elapsed()
        ),
        Err(e) => log::debug!(
            "[NET] {method} {path} → 127.0.0.1:{port} failed: {e} ({:?})",
            start.elapsed()
        ),
    }
    result
}

fn send(
    port: u16,
    method: &str,
    path: &str,
    body: Option<&str>,
    timeout: Duration,
) -> Result<HttpResponse, String> {
    let addr = SocketAddr::from((Ipv4Addr::LOCALHOST, port));
    let mut stream = TcpStream::connect_timeout(&addr, timeout.min(Duration::from_secs(3)))
        .map_err(|e| io_msg(&format!("connect {addr}"), &e))?;
    stream
        .set_read_timeout(Some(timeout))
        .and_then(|()| stream.set_write_timeout(Some(timeout)))
        .map_err(socket_timeout_msg)?;
    let _ = stream.set_nodelay(true);

    let body = body.unwrap_or("");
    let head = format!(
        "{method} {path} HTTP/1.1\r\nHost: 127.0.0.1:{port}\r\nConnection: close\r\n\
         Accept: application/json\r\nContent-Type: application/json; charset=utf-8\r\n\
         Content-Length: {}\r\n\r\n",
        body.len()
    );
    stream
        .write_all(head.as_bytes())
        .and_then(|()| stream.write_all(body.as_bytes()))
        .map_err(write_request_msg)?;
    read_response(BufReader::new(stream))
}

fn read_response<R: Read>(mut reader: BufReader<R>) -> Result<HttpResponse, String> {
    let mut line = String::new();
    reader
        .read_line(&mut line)
        .map_err(|e| io_msg("read status line", &e))?;
    let status = line
        .split_whitespace()
        .nth(1)
        .and_then(|s| s.parse::<u16>().ok())
        .ok_or_else(|| {
            if line.is_empty() {
                // EOF on the first read — the peer accepted then closed
                // without answering (e.g. an adb forward whose device-side
                // server is dead).
                "connection closed before the HTTP status line".to_string()
            } else {
                format!("malformed status line: {}", line.trim())
            }
        })?;

    let mut content_length: Option<usize> = None;
    let mut chunked = false;
    loop {
        line.clear();
        let n = reader
            .read_line(&mut line)
            .map_err(|e| io_msg("read header", &e))?;
        let header = line.trim_end();
        if n == 0 || header.is_empty() {
            break;
        }
        if let Some((name, value)) = header.split_once(':') {
            let value = value.trim();
            if name.eq_ignore_ascii_case("content-length") {
                content_length = value.parse().ok();
            } else if name.eq_ignore_ascii_case("transfer-encoding")
                && value.to_ascii_lowercase().contains("chunked")
            {
                chunked = true;
            }
        }
    }

    let mut body = Vec::with_capacity(content_length.unwrap_or(4096));
    if chunked {
        read_chunked(&mut reader, &mut body)?;
    } else if let Some(len) = content_length {
        body.resize(len, 0);
        reader
            .read_exact(&mut body)
            .map_err(|e| io_msg("read body", &e))?;
    } else {
        reader
            .read_to_end(&mut body)
            .map_err(|e| io_msg("read body", &e))?;
    }
    Ok(HttpResponse { status, body })
}

fn read_chunked<R: Read>(reader: &mut BufReader<R>, body: &mut Vec<u8>) -> Result<(), String> {
    let mut line = String::new();
    loop {
        line.clear();
        reader
            .read_line(&mut line)
            .map_err(|e| io_msg("read chunk size", &e))?;
        let size_str = line.trim().split(';').next().unwrap_or("");
        let size = usize::from_str_radix(size_str, 16)
            .map_err(|_| format!("bad chunk size: {}", line.trim()))?;
        if size == 0 {
            return Ok(());
        }
        let start = body.len();
        body.resize(start + size, 0);
        reader
            .read_exact(&mut body[start..])
            .map_err(|e| io_msg("read chunk", &e))?;
        let mut crlf = [0u8; 2];
        reader
            .read_exact(&mut crlf)
            .map_err(|e| io_msg("read chunk terminator", &e))?;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn parse(raw: &str) -> HttpResponse {
        read_response(BufReader::new(raw.as_bytes())).unwrap()
    }

    fn parse_result(raw: &str) -> Result<HttpResponse, String> {
        read_response(BufReader::new(raw.as_bytes()))
    }

    #[test]
    fn parses_content_length_body() {
        let r = parse("HTTP/1.1 200 OK\r\nContent-Length: 5\r\n\r\nhelloEXTRA");
        assert_eq!(r.status, 200);
        assert_eq!(r.body, b"hello");
    }

    #[test]
    fn parses_chunked_body() {
        let r = parse(
            "HTTP/1.1 404 Not Found\r\nTransfer-Encoding: chunked\r\n\r\n3\r\nabc\r\n2;x=y\r\nde\r\n0\r\n\r\n",
        );
        assert_eq!(r.status, 404);
        assert_eq!(r.body, b"abcde");
    }

    #[test]
    fn parses_body_until_eof_without_length() {
        let r = parse("HTTP/1.0 200 OK\r\n\r\n{\"a\":1}");
        assert_eq!(r.body, b"{\"a\":1}");
    }

    #[test]
    fn rejects_malformed_status() {
        assert!(read_response(BufReader::new(&b"garbage\r\n\r\n"[..])).is_err());
        assert!(read_response(BufReader::new(&b"HTTP/1.1 ABC X\r\n\r\n"[..])).is_err());
    }

    #[test]
    fn io_msg_renders_timeouts_uniformly() {
        let timed_out = std::io::Error::new(std::io::ErrorKind::TimedOut, "os detail");
        assert_eq!(io_msg("prefix", &timed_out), "prefix: timed out");
        let would_block = std::io::Error::new(std::io::ErrorKind::WouldBlock, "os detail");
        assert_eq!(io_msg("prefix", &would_block), "prefix: timed out");
        let other = std::io::Error::other("boom");
        assert_eq!(io_msg("prefix", &other), "prefix: boom");
    }

    #[test]
    fn socket_error_wrappers_render_their_prefix() {
        // `send`'s socket-timeout and write-request `map_err` arms cannot be
        // triggered over a real loopback `TcpStream`, so the message builders
        // are named fns exercised directly here.
        let e = std::io::Error::other("boom");
        assert_eq!(socket_timeout_msg(e), "socket timeout: boom");
        let e = std::io::Error::other("boom");
        assert_eq!(write_request_msg(e), "write request: boom");
    }

    /// Reader that serves `data` then fails once `fail_after` bytes have been
    /// delivered in total — simulates a peer that dies mid-response.
    struct FailAfter {
        data: &'static [u8],
        pos: usize,
        limit: usize,
    }

    impl FailAfter {
        fn new(data: &'static [u8], limit: usize) -> Self {
            Self {
                data,
                pos: 0,
                limit,
            }
        }
    }

    impl Read for FailAfter {
        fn read(&mut self, buf: &mut [u8]) -> std::io::Result<usize> {
            if self.pos >= self.limit {
                return Err(std::io::Error::new(
                    std::io::ErrorKind::ConnectionReset,
                    "peer went away",
                ));
            }
            let end = self.data.len().min(self.pos + buf.len()).min(self.limit);
            let n = end - self.pos;
            buf[..n].copy_from_slice(&self.data[self.pos..end]);
            self.pos = end;
            Ok(n)
        }
    }

    fn parse_failing(data: &'static [u8], fail_after: usize) -> Result<HttpResponse, String> {
        read_response(BufReader::new(FailAfter::new(data, fail_after)))
    }

    #[test]
    fn fails_when_status_line_unreadable() {
        let err = parse_failing(b"HTTP/1.1 200 OK\r\n\r\n", 0).unwrap_err();
        assert!(err.contains("read status line"), "unexpected: {err}");
    }

    #[test]
    fn reports_closed_connection_on_empty_status() {
        let err = read_response(BufReader::new(&b""[..])).unwrap_err();
        assert_eq!(err, "connection closed before the HTTP status line");
        // Whitespace-only first line is also "empty" after trim? No — the
        // check is `line.is_empty()`, so "\r\n" parses as malformed instead.
        let err = read_response(BufReader::new(&b"\r\n\r\n"[..])).unwrap_err();
        assert!(err.contains("malformed status line"), "unexpected: {err}");
    }

    #[test]
    fn fails_when_header_unreadable() {
        // Exactly the status line (17 bytes) is delivered, then the peer dies.
        let err = parse_failing(b"HTTP/1.1 200 OK\r\nContent-Length: 1\r\n\r\nx", 17).unwrap_err();
        assert!(err.contains("read header"), "unexpected: {err}");
    }

    #[test]
    fn fails_when_eof_body_unreadable() {
        // No Content-Length → the `read_to_end` arm; the peer dies after
        // delivering only part of the body (headers end at byte 19, `limit`
        // cuts the body at byte 21).
        let err = parse_failing(b"HTTP/1.1 200 OK\r\n\r\nBODY", 21).unwrap_err();
        assert!(err.contains("read body"), "unexpected: {err}");
    }

    #[test]
    fn skips_headers_without_colon_and_bad_content_length() {
        // `no-colon` line is skipped; `Content-Length: abc` fails to parse →
        // falls back to read-until-EOF.
        let r = parse("HTTP/1.1 200 OK\r\nno-colon-header\r\nContent-Length: abc\r\n\r\nBODY");
        assert_eq!(r.status, 200);
        assert_eq!(r.body, b"BODY");
    }

    #[test]
    fn fails_when_declared_body_is_truncated() {
        let err =
            parse_failing(b"HTTP/1.1 200 OK\r\nContent-Length: 10\r\n\r\nshort", 4096).unwrap_err();
        assert!(err.contains("read body"), "unexpected: {err}");
    }

    #[test]
    fn chunked_rejects_bad_size_and_truncated_data() {
        let err = parse_result("HTTP/1.1 200 OK\r\nTransfer-Encoding: chunked\r\n\r\nZZ\r\n")
            .unwrap_err();
        assert!(err.contains("bad chunk size"), "unexpected: {err}");
        // Declared 5 bytes, only 2 arrive before EOF.
        let err = parse_result("HTTP/1.1 200 OK\r\nTransfer-Encoding: chunked\r\n\r\n5\r\nab")
            .unwrap_err();
        assert!(err.contains("read chunk"), "unexpected: {err}");
        // Chunk data present but CRLF terminator missing.
        let err = parse_result("HTTP/1.1 200 OK\r\nTransfer-Encoding: chunked\r\n\r\n2\r\nab")
            .unwrap_err();
        assert!(err.contains("read chunk terminator"), "unexpected: {err}");
    }

    #[test]
    fn chunked_fails_when_size_line_unreadable() {
        let raw: &'static [u8] = b"HTTP/1.1 200 OK\r\nTransfer-Encoding: chunked\r\n\r\n1\r\na\r\n";
        let err = parse_failing(raw, raw.len()).unwrap_err();
        assert!(err.contains("read chunk size"), "unexpected: {err}");
    }

    #[test]
    fn chunked_takes_priority_over_content_length() {
        let r = parse(
            "HTTP/1.1 200 OK\r\nContent-Length: 99\r\nTransfer-Encoding: Chunked\r\n\r\n2\r\nhi\r\n0\r\n\r\n",
        );
        assert_eq!(r.body, b"hi");
    }

    #[test]
    fn non_chunked_transfer_encoding_falls_back_to_length() {
        let r =
            parse("HTTP/1.1 200 OK\r\nTransfer-Encoding: identity\r\nContent-Length: 2\r\n\r\nhi");
        assert_eq!(r.body, b"hi");
    }

    /// Total request size in bytes once the head has arrived: position of
    /// the `\r\n\r\n` terminator + 4 + the declared `Content-Length` body.
    /// `None` while the head terminator is still missing.
    fn request_len(buf: &[u8]) -> Option<usize> {
        let p = buf.windows(4).position(|w| w == b"\r\n\r\n")?;
        let head = String::from_utf8_lossy(&buf[..p]);
        let len = head
            .lines()
            .find_map(|l| {
                let (k, v) = l.split_once(':')?;
                k.trim()
                    .eq_ignore_ascii_case("content-length")
                    .then(|| v.trim().parse::<usize>().ok())
                    .flatten()
            })
            .unwrap_or(0);
        Some(p + 4 + len)
    }

    /// True once `buf` holds the complete request (head + declared body).
    fn request_complete(buf: &[u8]) -> bool {
        request_len(buf).is_some_and(|want| buf.len() >= want)
    }

    /// One-shot HTTP server that accepts a single connection, drains the
    /// request (headers + Content-Length body — closing early with unread
    /// bytes makes Windows send RST and can drop the reply), then replies
    /// with `response`. Returns the bound port.
    fn spawn_responder(response: &'static str) -> u16 {
        let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        let port = listener.local_addr().unwrap().port();
        std::thread::spawn(move || {
            let (mut stream, _) = listener.accept().unwrap();
            let mut buf = Vec::new();
            let mut chunk = [0u8; 4096];
            while buf.len() < (1 << 22) && !request_complete(&buf) {
                match stream.read(&mut chunk) {
                    Ok(0) | Err(_) => break,
                    Ok(n) => buf.extend_from_slice(&chunk[..n]),
                }
            }
            let _ = stream.write_all(response.as_bytes());
        });
        port
    }

    #[test]
    fn request_roundtrip_and_connect_failure() {
        let port = spawn_responder(
            "HTTP/1.1 200 OK\r\nContent-Type: application/json\r\nContent-Length: 2\r\n\r\n{}",
        );
        let r = request(port, "GET", "/status", None, Duration::from_secs(2)).unwrap();
        assert_eq!(r.status, 200);
        assert_eq!(r.body, b"{}");

        // Nothing listens on this port → connect error.
        let dead = {
            let l = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
            l.local_addr().unwrap().port()
        };
        let err = request(dead, "GET", "/status", None, Duration::from_secs(2)).unwrap_err();
        assert!(err.contains("connect"), "unexpected: {err}");
    }

    #[test]
    fn request_times_out_when_peer_stays_silent() {
        // Hold the listening socket open without ever accepting: the TCP
        // handshake still completes via the kernel backlog, so `request`
        // connects and writes, then blocks on the response until the read
        // timeout fires. (No `accept` is needed — a silent backlog peer
        // produces the same timeout without an unreachable error arm.)
        let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        let port = listener.local_addr().unwrap().port();
        std::thread::spawn(move || {
            std::thread::sleep(Duration::from_secs(3));
            drop(listener);
        });
        let err = request(port, "GET", "/status", None, Duration::from_millis(150)).unwrap_err();
        assert!(err.contains("timed out"), "unexpected: {err}");
    }

    #[test]
    fn request_fails_when_peer_closes_without_response() {
        // Accept then close immediately → EOF before the status line.
        let port = spawn_responder("");
        let err = request(port, "GET", "/status", None, Duration::from_secs(2)).unwrap_err();
        assert!(
            err.contains("connection closed before the HTTP status line"),
            "unexpected: {err}"
        );
    }

    #[test]
    fn responder_tolerates_truncated_request() {
        // Complete head + declared Content-Length body that never arrives,
        // then EOF: the drain loop must give up on `Ok(0)` and the mock
        // still writes its reply before closing.
        let port = spawn_responder("HTTP/1.1 200 OK\r\nContent-Length: 0\r\n\r\n");
        let mut s = TcpStream::connect(("127.0.0.1", port)).unwrap();
        s.write_all(b"POST /x HTTP/1.1\r\nHost: x\r\nContent-Length: 2\r\n\r\n")
            .unwrap();
        s.shutdown(std::net::Shutdown::Write).unwrap();
        let mut resp = Vec::new();
        let mut b = [0u8; 512];
        while let Ok(n) = s.read(&mut b) {
            if n == 0 {
                break;
            }
            resp.extend_from_slice(&b[..n]);
        }
        let text = String::from_utf8_lossy(&resp);
        assert!(text.starts_with("HTTP/1.1 200"), "got: {text}");
    }
}
