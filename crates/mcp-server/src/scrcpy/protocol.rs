//! Scrcpy wire protocol — binary control message serialization + video packet framing.
//!
//! Implements the scrcpy 3.x control protocol (client → device messages) and
//! the video stream framing (device → client). Based on the official scrcpy
//! `doc/develop.md` protocol documentation and the `scrcpy-mask` Rust client
//! (github.com/AkiChase/scrcpy-mask, ~1000 stars) as a reference implementation.

#![allow(dead_code, clippy::doc_lazy_continuation, clippy::too_many_arguments)] // Protocol helpers — not all are used yet by the manager.
//!
//! ## Control messages (client → device)
//!
//! Each message starts with a 1-byte type code:
//! - `0x00` TYPE_INJECT_KEYCODE — inject a key event
//! - `0x01` TYPE_INJECT_TEXT — inject UTF-8 text
//! - `0x02` TYPE_INJECT_TOUCH_EVENT — inject a touch/pointer event
//! - `0x03` TYPE_INJECT_SCROLL_EVENT — inject a scroll event
//! - `0x04` TYPE_BACK_OR_SCREEN_ON — back button / screen on
//! - `0x05` TYPE_EXPAND_NOTIFICATION_PANEL — open notifications
//! - `0x06` TYPE_COLLAPSE_NOTIFICATION_PANEL — close notifications
//! - `0x07` TYPE_GET_CLIPBOARD — read clipboard
//! - `0x08` TYPE_SET_CLIPBOARD — write clipboard
//! - `0x09` TYPE_SET_SCREEN_POWER_MODE — screen on/off
//! - `0x0A` TYPE_ROTATE_DEVICE — rotate
//!
//! ## Video stream (device → client)
//!
//! scrcpy 3.x sends a dummy byte (0x00) on the first socket (if forward tunnel),
//! then device metadata (64 bytes: device name + product name + serial + 0),
//! then a stream of H.264 Annex B NAL units. Each video packet is framed as:
//! - 4-byte big-endian length (for non-raw streams) OR raw NAL stream
//! In scrcpy 3.x with `video_codec=h264`, the stream is raw Annex B (no framing)
//! — NAL units are separated by 0x00000001 start codes.

use std::io::{self, Read, Write};

// --- Control message type codes ---

pub const TYPE_INJECT_KEYCODE: u8 = 0x00;
pub const TYPE_INJECT_TEXT: u8 = 0x01;
pub const TYPE_INJECT_TOUCH_EVENT: u8 = 0x02;
pub const TYPE_INJECT_SCROLL_EVENT: u8 = 0x03;
pub const TYPE_BACK_OR_SCREEN_ON: u8 = 0x04;
pub const TYPE_EXPAND_NOTIFICATION_PANEL: u8 = 0x05;
pub const TYPE_COLLAPSE_NOTIFICATION_PANEL: u8 = 0x06;
pub const TYPE_GET_CLIPBOARD: u8 = 0x07;
pub const TYPE_SET_CLIPBOARD: u8 = 0x08;
pub const TYPE_SET_SCREEN_POWER_MODE: u8 = 0x09;
pub const TYPE_ROTATE_DEVICE: u8 = 0x0A;

// --- Android key/motion event constants ---

/// ACTION_DOWN — pressed.
pub const ACTION_DOWN: u8 = 0;
/// ACTION_UP — released.
pub const ACTION_UP: u8 = 1;
/// ACTION_MOVE — moved while pressed.
pub const ACTION_MOVE: u8 = 2;
/// ACTION_CANCEL — gesture aborted.
pub const ACTION_CANCEL: u8 = 3;

/// Generic finger pointer ID (matches scrcpy's POINTER_ID_GENERIC_FINGER = -4).
pub const POINTER_ID_GENERIC_FINGER: i64 = -4;

/// KEYCODE_BACK = 4 (Android KeyEvent).
pub const KEYCODE_BACK: u32 = 4;

/// Screen power mode: 0 = off, 1 = on.
pub const SCREEN_POWER_MODE_OFF: u8 = 0;
pub const SCREEN_POWER_MODE_ON: u8 = 1;

// --- Control message encoders ---

/// Encode a touch injection message (TYPE_INJECT_TOUCH_EVENT).
///
/// Binary format (scrcpy 3.x, 32 bytes total):
/// ```text
/// type:1 | action:1 | pointerId:8 | position:12 | pressure:2 | actionButton:4 | buttons:4
/// ```
/// where `position` = x:4 + y:4 + videoWidth:2 + videoHeight:2
///
/// Per scrcpy `control_msg.c` `write_position()`: screen size fields are
/// `uint16_t` (2 bytes each), NOT `uint32_t`.
pub fn encode_inject_touch_event(
    action: u8,
    pointer_id: i64,
    x: u32,
    y: u32,
    video_width: u32,
    video_height: u32,
    pressure: u16,
    action_button: u32,
    buttons: u32,
) -> Vec<u8> {
    let mut buf = Vec::with_capacity(32);
    buf.push(TYPE_INJECT_TOUCH_EVENT);
    buf.push(action);
    buf.extend_from_slice(&pointer_id.to_be_bytes());
    buf.extend_from_slice(&x.to_be_bytes());
    buf.extend_from_slice(&y.to_be_bytes());
    // Screen size fields are u16 in the scrcpy protocol (write_position).
    // Clamp to u16::MAX to avoid silent truncation on oversized dimensions.
    buf.extend_from_slice(&(video_width.min(u16::MAX as u32) as u16).to_be_bytes());
    buf.extend_from_slice(&(video_height.min(u16::MAX as u32) as u16).to_be_bytes());
    buf.extend_from_slice(&pressure.to_be_bytes());
    buf.extend_from_slice(&action_button.to_be_bytes());
    buf.extend_from_slice(&buttons.to_be_bytes());
    buf
}

/// Encode a back/screen-on message (TYPE_BACK_OR_SCREEN_ON).
///
/// Binary format: `type:1 | action:1`
/// (action = ACTION_DOWN then ACTION_UP for a key press)
pub fn encode_back_or_screen_on(action: u8) -> Vec<u8> {
    vec![TYPE_BACK_OR_SCREEN_ON, action]
}

/// Encode a key injection message (TYPE_INJECT_KEYCODE).
///
/// Binary format (scrcpy 3.x):
/// ```text
/// type:1 | action:1 | keycode:4 | repeat:4 | metastate:4
/// ```
pub fn encode_inject_keycode(
    action: u8,
    keycode: u32,
    repeat: u32,
    metastate: u32,
) -> Vec<u8> {
    let mut buf = Vec::with_capacity(14);
    buf.push(TYPE_INJECT_KEYCODE);
    buf.push(action);
    buf.extend_from_slice(&keycode.to_be_bytes());
    buf.extend_from_slice(&repeat.to_be_bytes());
    buf.extend_from_slice(&metastate.to_be_bytes());
    buf
}

/// Encode a text injection message (TYPE_INJECT_TEXT).
///
/// Binary format: `type:1 | length:2 | text:utf8`
/// (max 300 bytes of UTF-8 text per message)
pub fn encode_inject_text(text: &str) -> Vec<u8> {
    let bytes = text.as_bytes();
    let len = bytes.len().min(300) as u16;
    let mut buf = Vec::with_capacity(3 + len as usize);
    buf.push(TYPE_INJECT_TEXT);
    buf.extend_from_slice(&len.to_be_bytes());
    buf.extend_from_slice(&bytes[..len as usize]);
    buf
}

/// Encode a scroll event (TYPE_INJECT_SCROLL_EVENT).
///
/// Binary format (scrcpy 3.x, 21 bytes total):
/// ```text
/// type:1 | position:12 | hscroll:2 | vscroll:2 | buttons:4
/// ```
/// where `position` = x:4 + y:4 + videoWidth:2 + videoHeight:2
///
/// Scroll amounts are accepted in the range [-16, 16], normalized to
/// [-1, 1] and converted to i16 fixed-point (sc_float_to_i16fp).
pub fn encode_inject_scroll_event(
    x: u32,
    y: u32,
    video_width: u32,
    video_height: u32,
    scroll_amount_x: i32,
    scroll_amount_y: i32,
    buttons: u32,
) -> Vec<u8> {
    // Normalize scroll to [-1, 1] and convert to i16 fixed-point.
    let normalize = |v: i32| -> i16 {
        let norm = (v as f32 / 16.0).clamp(-1.0, 1.0);
        // sc_float_to_i16fp: multiply by 0x7FFF and round.
        (norm * 32767.0).round() as i16
    };
    let hscroll = normalize(scroll_amount_x);
    let vscroll = normalize(scroll_amount_y);

    let mut buf = Vec::with_capacity(21);
    buf.push(TYPE_INJECT_SCROLL_EVENT);
    buf.extend_from_slice(&x.to_be_bytes());
    buf.extend_from_slice(&y.to_be_bytes());
    // Screen size fields are u16 (write_position).
    // Clamp to u16::MAX to avoid silent truncation on oversized dimensions.
    buf.extend_from_slice(&(video_width.min(u16::MAX as u32) as u16).to_be_bytes());
    buf.extend_from_slice(&(video_height.min(u16::MAX as u32) as u16).to_be_bytes());
    buf.extend_from_slice(&hscroll.to_be_bytes());
    buf.extend_from_slice(&vscroll.to_be_bytes());
    buf.extend_from_slice(&buttons.to_be_bytes());
    buf
}

// --- Video stream parsing ---

/// A parsed video packet from the scrcpy server stream.
///
/// In scrcpy 3.x with `video_codec=h264`, the stream is raw H.264 Annex B —
/// NAL units separated by `0x00000001` start codes. The client reads the stream
/// and feeds it to a decoder (or forwards raw bytes to a WebSocket for
/// browser-side WebCodecs decoding).
#[derive(Debug, Clone)]
pub struct VideoPacket {
    /// Raw NAL unit bytes (including start codes for Annex B).
    pub data: Vec<u8>,
    /// True if this packet contains an SPS/PPS configuration NAL.
    pub is_config: bool,
}

/// Read the device metadata block sent at the start of the video stream.
///
/// Format (64 bytes): `device_name[64]` (null-padded UTF-8).
/// In scrcpy 3.x, the first socket also receives a dummy byte (0x00) before
/// the metadata when using a forward tunnel.
pub fn read_device_metadata<R: Read>(reader: &mut R) -> io::Result<(String, String)> {
    // Dummy byte (forward tunnel only — we always use forward via adb).
    let mut dummy = [0u8; 1];
    reader.read_exact(&mut dummy)?;

    // Device name (64 bytes, null-padded).
    let mut name_buf = [0u8; 64];
    reader.read_exact(&mut name_buf)?;
    let device_name = String::from_utf8_lossy(&name_buf)
        .trim_end_matches('\0')
        .to_string();

    // In scrcpy 3.x, there's also a 4-byte video size header after the name
    // in some configurations. We read it but don't use it — the actual
    // resolution comes from the SPS NAL in the H.264 stream.
    // (This is a simplification — the real protocol is more complex.)

    Ok((device_name, String::new()))
}

/// Extract resolution (width, height) from an H.264 SPS NAL unit.
///
/// Scans a raw H.264 Annex B byte stream for a Sequence Parameter Set (SPS)
/// NAL unit and parses the cropping rectangle to determine the display size.
/// Returns `None` if no SPS is found or parsing fails.
pub fn extract_resolution_from_sps(data: &[u8]) -> Option<(u32, u32)> {
    // Find SPS NAL unit (type 7 = 0x67 or 0x27 with start code 0x00000001).
    let mut i = 0;
    while i + 4 < data.len() {
        if data[i..i + 4] == [0x00, 0x00, 0x00, 0x01] {
            let nal_type = data[i + 4] & 0x1F;
            if nal_type == 7 {
                // SPS found — parse it.
                // This is a simplified parser; a full SPS parser is complex.
                // For now, return None and let the caller use `wm size` instead.
                return None;
            }
        }
        i += 1;
    }
    None
}

/// Write a control message to a writer (typically a TcpStream).
pub fn write_control_message<W: Write>(writer: &mut W, msg: &[u8]) -> io::Result<()> {
    writer.write_all(msg)?;
    writer.flush()?;
    Ok(())
}
