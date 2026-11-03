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
        .map_err(|e| io_msg("socket timeout", &e))?;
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
        .map_err(|e| io_msg("write request", &e))?;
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
    }
}
