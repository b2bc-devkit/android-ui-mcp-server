//! Decoding of child-process console output.
//!
//! Windows console programs (cmd.exe internal commands, PowerShell, taskkill)
//! write stdout/stderr using the console OEM code page — e.g. CP852 on Polish
//! systems — not UTF-8. Decoding such output with `String::from_utf8_lossy`
//! turns localized characters into U+FFFD mojibake. This module decodes via
//! the system OEM code page instead.

/// Decodes bytes emitted by a child process writing to a console/pipe.
///
/// Tries UTF-8 first (modern tools increasingly emit UTF-8); on failure,
/// transcodes from the system OEM code page via `MultiByteToWideChar`.
#[cfg(windows)]
pub(crate) fn decode_console_output(bytes: &[u8]) -> String {
    use windows::Win32::Globalization::{
        CP_OEMCP, MULTI_BYTE_TO_WIDE_CHAR_FLAGS, MultiByteToWideChar,
    };

    if let Ok(text) = std::str::from_utf8(bytes) {
        return text.to_string();
    }
    if bytes.is_empty() {
        return String::new();
    }

    // SAFETY: `bytes` is a valid slice; `None` queries the required wide length.
    let needed = unsafe {
        MultiByteToWideChar(CP_OEMCP, MULTI_BYTE_TO_WIDE_CHAR_FLAGS(0), bytes, None)
    };
    if needed <= 0 {
        return String::from_utf8_lossy(bytes).into_owned();
    }

    let mut wide = vec![0u16; usize::try_from(needed).unwrap_or(0)];
    // SAFETY: `wide` has exactly `needed` elements, the size queried above.
    let written = unsafe {
        MultiByteToWideChar(
            CP_OEMCP,
            MULTI_BYTE_TO_WIDE_CHAR_FLAGS(0),
            bytes,
            Some(&mut wide),
        )
    };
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
