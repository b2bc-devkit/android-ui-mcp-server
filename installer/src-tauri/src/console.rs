//! Decoding of child-process console output.
//!
//! Windows console programs (cmd.exe internal commands, PowerShell, taskkill)
//! write stdout/stderr using the console OEM code page — e.g. CP852 on Polish
//! systems — not UTF-8. Decoding such output with `String::from_utf8_lossy`
//! turns localized characters into U+FFFD mojibake. This module decodes via
//! the system OEM code page instead.

/// Calls `MultiByteToWideChar` — isolated so tests can script failures.
#[cfg(windows)]
fn mb2wc(bytes: &[u8], wide: Option<&mut [u16]>) -> i32 {
    use windows::Win32::Globalization::{
        CP_OEMCP, MULTI_BYTE_TO_WIDE_CHAR_FLAGS, MultiByteToWideChar,
    };
    #[cfg(test)]
    {
        if let Some(result) = crate::test_support::take_mb2wc_result() {
            return result;
        }
    }
    // SAFETY: `bytes` is a valid slice; `wide` (when `Some`) is a writable
    // buffer of exactly the length queried by the preceding `None` call.
    unsafe { MultiByteToWideChar(CP_OEMCP, MULTI_BYTE_TO_WIDE_CHAR_FLAGS(0), bytes, wide) }
}

/// Decodes bytes emitted by a child process writing to a console/pipe.
///
/// Tries UTF-8 first (modern tools increasingly emit UTF-8); on failure,
/// transcodes from the system OEM code page via `MultiByteToWideChar`.
#[cfg(windows)]
pub(crate) fn decode_console_output(bytes: &[u8]) -> String {
    // Empty input is valid UTF-8, but checking first keeps the OEM path
    // strictly for non-empty non-UTF-8 data.
    if bytes.is_empty() {
        return String::new();
    }
    if let Ok(text) = std::str::from_utf8(bytes) {
        return text.to_string();
    }

    // SAFETY: `bytes` is a valid slice; `None` queries the required wide length.
    let needed = mb2wc(bytes, None);
    if needed <= 0 {
        return String::from_utf8_lossy(bytes).into_owned();
    }

    let mut wide = vec![0u16; usize::try_from(needed).unwrap_or(0)];
    let written = mb2wc(bytes, Some(&mut wide));
    if written <= 0 {
        return String::from_utf8_lossy(bytes).into_owned();
    }
    String::from_utf16_lossy(&wide[..usize::try_from(written).unwrap_or(0)])
}

/// Decodes bytes emitted by a child process (non-Windows: assumes UTF-8).
#[cfg(not(windows))]
pub(crate) fn decode_console_output(bytes: &[u8]) -> String {
    String::from_utf8_lossy(bytes).into_owned()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::test_support::test_lock;

    #[test]
    fn decodes_empty_input() {
        let _guard = test_lock();
        assert_eq!(decode_console_output(b""), "");
    }

    #[test]
    fn decodes_utf8_passthrough() {
        let _guard = test_lock();
        assert_eq!(
            decode_console_output("héllo wörld".as_bytes()),
            "héllo wörld"
        );
        assert_eq!(decode_console_output(b"plain ascii"), "plain ascii");
    }

    #[cfg(windows)]
    #[test]
    fn decodes_oem_bytes_via_mb2wc() {
        let _guard = test_lock();
        // 0x84 is not valid UTF-8 — forces the OEM code-page path. The real
        // MultiByteToWideChar call must produce *some* string without
        // panicking; exact output depends on the system OEM code page.
        let decoded = decode_console_output(&[0x84, 0x41]);
        assert!(decoded.contains('A'));
    }

    #[cfg(windows)]
    #[test]
    fn falls_back_to_lossy_when_length_query_fails() {
        let _guard = test_lock();
        crate::test_support::push_mb2wc_results(&[-1]);
        // needed <= 0 → from_utf8_lossy path.
        assert_eq!(decode_console_output(&[0xFF]), "\u{FFFD}");
    }

    #[cfg(windows)]
    #[test]
    fn falls_back_to_lossy_when_zero_length() {
        let _guard = test_lock();
        crate::test_support::push_mb2wc_results(&[0]);
        assert_eq!(decode_console_output(&[0xFF]), "\u{FFFD}");
    }

    #[cfg(windows)]
    #[test]
    fn falls_back_to_lossy_when_write_fails() {
        let _guard = test_lock();
        // First call (length query) returns 4, second (write) returns -5.
        crate::test_support::push_mb2wc_results(&[4, -5]);
        assert_eq!(decode_console_output(&[0xFF, 0xFE]), "\u{FFFD}\u{FFFD}");
    }

    #[cfg(windows)]
    #[test]
    fn decodes_wide_chars_from_scripted_result() {
        let _guard = test_lock();
        // needed=3 → buffer of 3 u16; written=2 → decode first 2 (both NUL).
        crate::test_support::push_mb2wc_results(&[3, 2]);
        assert_eq!(decode_console_output(&[0xFF]), "\0\0");
    }
}
