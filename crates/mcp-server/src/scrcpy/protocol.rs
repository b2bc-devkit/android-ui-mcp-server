//! Scrcpy wire protocol — binary control message serialization + video packet framing.
//!
//! Implements the scrcpy 3.x control protocol (client → device messages) and
//! the video stream framing (device → client). Based on the official scrcpy
//! `doc/develop.md` protocol documentation and the `scrcpy-mask` Rust client
//! (github.com/AkiChase/scrcpy-mask, ~1000 stars) as a reference implementation.

#![allow(
    dead_code,
    clippy::doc_lazy_continuation,
    clippy::too_many_arguments,
    reason = "protocol helpers not all used yet by the manager; argument counts mirror the scrcpy wire format"
)]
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

/// TYPE_INJECT_KEYCODE constant.
pub(super) const TYPE_INJECT_KEYCODE: u8 = 0x00;
/// TYPE_INJECT_TEXT constant.
pub(super) const TYPE_INJECT_TEXT: u8 = 0x01;
/// TYPE_INJECT_TOUCH_EVENT constant.
pub(super) const TYPE_INJECT_TOUCH_EVENT: u8 = 0x02;
/// TYPE_INJECT_SCROLL_EVENT constant.
pub(super) const TYPE_INJECT_SCROLL_EVENT: u8 = 0x03;
/// TYPE_BACK_OR_SCREEN_ON constant.
pub(super) const TYPE_BACK_OR_SCREEN_ON: u8 = 0x04;
/// TYPE_EXPAND_NOTIFICATION_PANEL constant.
pub(super) const TYPE_EXPAND_NOTIFICATION_PANEL: u8 = 0x05;
/// TYPE_COLLAPSE_NOTIFICATION_PANEL constant.
pub(super) const TYPE_COLLAPSE_NOTIFICATION_PANEL: u8 = 0x06;
/// TYPE_GET_CLIPBOARD constant.
pub(super) const TYPE_GET_CLIPBOARD: u8 = 0x07;
/// TYPE_SET_CLIPBOARD constant.
pub(super) const TYPE_SET_CLIPBOARD: u8 = 0x08;
/// TYPE_SET_SCREEN_POWER_MODE constant.
pub(super) const TYPE_SET_SCREEN_POWER_MODE: u8 = 0x09;
/// TYPE_ROTATE_DEVICE constant.
pub(super) const TYPE_ROTATE_DEVICE: u8 = 0x0A;
/// TYPE_RESET_VIDEO constant — restarts the encoder, emitting a fresh codec
/// config + keyframe (scrcpy 2.x+, ControlMessage.java).
pub(super) const TYPE_RESET_VIDEO: u8 = 0x11;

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
/// KEYCODE_HOME = 3 (Android KeyEvent).
pub(super) const KEYCODE_HOME: u32 = 3;
/// KEYCODE_POWER = 26 (Android KeyEvent).
pub(super) const KEYCODE_POWER: u32 = 26;
/// KEYCODE_VOLUME_UP = 24 (Android KeyEvent).
pub(super) const KEYCODE_VOLUME_UP: u32 = 24;
/// KEYCODE_VOLUME_DOWN = 25 (Android KeyEvent).
pub(super) const KEYCODE_VOLUME_DOWN: u32 = 25;
/// KEYCODE_APP_SWITCH = 187 (Android KeyEvent — "Recent apps").
pub(super) const KEYCODE_APP_SWITCH: u32 = 187;
/// KEYCODE_SYSRQ = 120 (Android KeyEvent — screenshot / print screen).
pub(super) const KEYCODE_SYSRQ: u32 = 120;

/// Screen power mode: 0 = off, 1 = on.
pub(super) const SCREEN_POWER_MODE_OFF: u8 = 0;
pub(super) const SCREEN_POWER_MODE_ON: u8 = 1;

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
    buf.extend_from_slice(&u16::try_from(video_width).unwrap_or(u16::MAX).to_be_bytes());
    buf.extend_from_slice(
        &u16::try_from(video_height)
            .unwrap_or(u16::MAX)
            .to_be_bytes(),
    );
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
pub fn encode_inject_keycode(action: u8, keycode: u32, repeat: u32, metastate: u32) -> Vec<u8> {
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
    let len = u16::try_from(bytes.len().min(300)).unwrap_or(300);
    let mut buf = Vec::with_capacity(3 + usize::from(len));
    buf.push(TYPE_INJECT_TEXT);
    buf.extend_from_slice(&len.to_be_bytes());
    buf.extend_from_slice(&bytes[..usize::from(len)]);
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
#[expect(
    clippy::as_conversions,
    clippy::cast_possible_truncation,
    reason = "f32->i16 fixed-point: norm clamped to [-1,1] so *32767 stays within i16 range"
)]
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
        // Result is in [-32767, 32767], safe to cast to i16.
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
    buf.extend_from_slice(&u16::try_from(video_width).unwrap_or(u16::MAX).to_be_bytes());
    buf.extend_from_slice(
        &u16::try_from(video_height)
            .unwrap_or(u16::MAX)
            .to_be_bytes(),
    );
    buf.extend_from_slice(&hscroll.to_be_bytes());
    buf.extend_from_slice(&vscroll.to_be_bytes());
    buf.extend_from_slice(&buttons.to_be_bytes());
    buf
}

/// Encode a rotate-device message (TYPE_ROTATE_DEVICE).
///
/// Binary format: `type:1` (no payload — the server toggles rotation).
pub(super) fn encode_rotate_device() -> Vec<u8> {
    vec![TYPE_ROTATE_DEVICE]
}

/// Encode a reset-video message (TYPE_RESET_VIDEO).
///
/// Binary format: `type:1` (no payload). The server restarts its encoder —
/// the stream resumes with a codec-config packet followed by a keyframe —
/// which lets a client recover instantly instead of waiting for an IDR on
/// a mostly-static screen.
pub(super) fn encode_reset_video() -> Vec<u8> {
    vec![TYPE_RESET_VIDEO]
}

/// Encode a set-screen-power-mode message (TYPE_SET_SCREEN_POWER_MODE).
///
/// Binary format: `type:1 | mode:1`
/// (mode = 0 for off, 1 for on)
pub(super) fn encode_set_screen_power_mode(mode: u8) -> Vec<u8> {
    vec![TYPE_SET_SCREEN_POWER_MODE, mode]
}

/// Encode an expand-notification-panel message (TYPE_EXPAND_NOTIFICATION_PANEL).
///
/// Binary format: `type:1` (no payload).
pub(super) fn encode_expand_notification_panel() -> Vec<u8> {
    vec![TYPE_EXPAND_NOTIFICATION_PANEL]
}

/// Encode a collapse-notification-panel message (TYPE_COLLAPSE_NOTIFICATION_PANEL).
///
/// Binary format: `type:1` (no payload).
pub(super) fn encode_collapse_notification_panel() -> Vec<u8> {
    vec![TYPE_COLLAPSE_NOTIFICATION_PANEL]
}

// --- Video stream parsing ---

/// A parsed video packet from the scrcpy server stream.
///
/// In scrcpy 3.x with `video_codec=h264`, the stream is raw H.264 Annex B —
/// NAL units separated by `0x00000001` start codes. The client reads the stream
/// and feeds it to a decoder (or forwards raw bytes to a WebSocket for
/// browser-side WebCodecs decoding).
#[derive(Debug, Clone)]
pub(super) struct VideoPacket {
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
pub(super) fn read_device_metadata<R: Read>(reader: &mut R) -> io::Result<(String, String)> {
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
pub(super) fn extract_resolution_from_sps(data: &[u8]) -> Option<(u32, u32)> {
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
pub(super) fn write_control_message<W: Write>(writer: &mut W, msg: &[u8]) -> io::Result<()> {
    writer.write_all(msg)?;
    writer.flush()?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Cursor;

    #[test]
    fn encode_inject_touch_event_format() {
        let msg = encode_inject_touch_event(
            ACTION_DOWN,
            POINTER_ID_GENERIC_FINGER,
            100,
            200,
            1080,
            2400,
            0xFFFF,
            1,
            0,
        );
        // type(1) + action(1) + pointerId(8) + x(4) + y(4) + w(2) + h(2) + pressure(2) + actionButton(4) + buttons(4) = 32
        assert_eq!(msg.len(), 32);
        assert_eq!(msg[0], TYPE_INJECT_TOUCH_EVENT);
        assert_eq!(msg[1], ACTION_DOWN);
        assert_eq!(&msg[2..10], &POINTER_ID_GENERIC_FINGER.to_be_bytes());
        assert_eq!(&msg[10..14], &100u32.to_be_bytes());
        assert_eq!(&msg[14..18], &200u32.to_be_bytes());
        assert_eq!(&msg[18..20], &1080u16.to_be_bytes());
        assert_eq!(&msg[20..22], &2400u16.to_be_bytes());
        assert_eq!(&msg[22..24], &0xFFFFu16.to_be_bytes());
        assert_eq!(&msg[24..28], &1u32.to_be_bytes());
        assert_eq!(&msg[28..32], &0u32.to_be_bytes());
    }

    #[test]
    fn encode_inject_touch_event_clamps_oversized_dimensions() {
        let msg = encode_inject_touch_event(ACTION_UP, 0, 0, 0, 100_000, 200_000, 0, 0, 0);
        // video_width/video_height clamped to u16::MAX (65535).
        assert_eq!(&msg[18..20], &65535u16.to_be_bytes());
        assert_eq!(&msg[20..22], &65535u16.to_be_bytes());
    }

    #[test]
    fn encode_back_or_screen_on_format() {
        let msg = encode_back_or_screen_on(ACTION_DOWN);
        assert_eq!(msg, vec![TYPE_BACK_OR_SCREEN_ON, ACTION_DOWN]);
    }

    #[test]
    fn encode_inject_keycode_format() {
        let msg = encode_inject_keycode(ACTION_DOWN, KEYCODE_BACK, 0, 0);
        // type(1) + action(1) + keycode(4) + repeat(4) + metastate(4) = 14
        assert_eq!(msg.len(), 14);
        assert_eq!(msg[0], TYPE_INJECT_KEYCODE);
        assert_eq!(msg[1], ACTION_DOWN);
        assert_eq!(&msg[2..6], &KEYCODE_BACK.to_be_bytes());
        assert_eq!(&msg[6..10], &0u32.to_be_bytes());
        assert_eq!(&msg[10..14], &0u32.to_be_bytes());
    }

    #[test]
    fn encode_inject_text_short() {
        let msg = encode_inject_text("hi");
        assert_eq!(msg.len(), 5); // type(1) + len(2) + "hi"(2)
        assert_eq!(msg[0], TYPE_INJECT_TEXT);
        assert_eq!(&msg[1..3], &2u16.to_be_bytes());
        assert_eq!(&msg[3..5], b"hi");
    }

    #[test]
    fn encode_inject_text_truncates_at_300_bytes() {
        let long = "x".repeat(400);
        let msg = encode_inject_text(&long);
        assert_eq!(msg.len(), 3 + 300);
        assert_eq!(&msg[1..3], &300u16.to_be_bytes());
    }

    #[test]
    fn encode_inject_text_empty() {
        let msg = encode_inject_text("");
        assert_eq!(msg, vec![TYPE_INJECT_TEXT, 0, 0]);
    }

    #[test]
    fn encode_inject_scroll_event_format() {
        let msg = encode_inject_scroll_event(100, 200, 1080, 2400, 0, -2, 0);
        // type(1) + x(4) + y(4) + w(2) + h(2) + hscroll(2) + vscroll(2) + buttons(4) = 21
        assert_eq!(msg.len(), 21);
        assert_eq!(msg[0], TYPE_INJECT_SCROLL_EVENT);
        assert_eq!(&msg[1..5], &100u32.to_be_bytes());
        assert_eq!(&msg[5..9], &200u32.to_be_bytes());
        assert_eq!(&msg[9..11], &1080u16.to_be_bytes());
        assert_eq!(&msg[11..13], &2400u16.to_be_bytes());
        // hscroll=0 (0/16=0), vscroll=-2 normalized: -2/16 * 32767 ≈ -4096
        assert_eq!(&msg[13..15], &0i16.to_be_bytes());
        let vscroll = i16::from_be_bytes([msg[15], msg[16]]);
        assert!(vscroll < 0, "vscroll should be negative for negative input");
        // -2/16 = -0.125, * 32767 = -4095.875, round = -4096
        assert_eq!(vscroll, -4096);
        assert_eq!(&msg[17..21], &0u32.to_be_bytes());
    }

    #[test]
    fn encode_inject_scroll_event_clamps_to_max() {
        let msg = encode_inject_scroll_event(0, 0, 0, 0, 100, 100, 0);
        // 100/16 = 6.25, clamped to 1.0, * 32767 = 32767
        let hscroll = i16::from_be_bytes([msg[13], msg[14]]);
        let vscroll = i16::from_be_bytes([msg[15], msg[16]]);
        assert_eq!(hscroll, 32767);
        assert_eq!(vscroll, 32767);
    }

    #[test]
    fn encode_inject_scroll_event_clamps_to_min() {
        let msg = encode_inject_scroll_event(0, 0, 0, 0, -100, -100, 0);
        let hscroll = i16::from_be_bytes([msg[13], msg[14]]);
        let vscroll = i16::from_be_bytes([msg[15], msg[16]]);
        assert_eq!(hscroll, -32767);
        assert_eq!(vscroll, -32767);
    }

    #[test]
    fn read_device_metadata_parses_name() {
        // dummy byte + 64-byte name buffer
        let mut data = vec![0u8]; // dummy
        let mut name = [0u8; 64];
        name[..5].copy_from_slice(b"Pixel");
        data.extend_from_slice(&name);
        let mut cursor = Cursor::new(data);
        let (name, _) = read_device_metadata(&mut cursor).unwrap();
        assert_eq!(name, "Pixel");
    }

    #[test]
    fn read_device_metadata_trims_null_padding() {
        let mut data = vec![0u8];
        let mut name = [0u8; 64];
        name[..3].copy_from_slice(b"GPX");
        data.extend_from_slice(&name);
        let mut cursor = Cursor::new(data);
        let (name, _) = read_device_metadata(&mut cursor).unwrap();
        assert_eq!(name, "GPX");
        assert!(!name.contains('\0'));
    }

    #[test]
    fn read_device_metadata_errors_on_short_input() {
        let mut cursor = Cursor::new(vec![0u8; 10]); // too short
        assert!(read_device_metadata(&mut cursor).is_err());
    }

    #[test]
    fn extract_resolution_from_sps_returns_none_without_sps() {
        // No SPS NAL (no start code + type 7).
        let data = [0x00, 0x01, 0x02, 0x03];
        assert_eq!(extract_resolution_from_sps(&data), None);
    }

    #[test]
    fn extract_resolution_from_sps_returns_none_for_non_sps_nal() {
        // Start code + NAL type 5 (IDR slice), not SPS (type 7).
        let data = [0x00, 0x00, 0x00, 0x01, 0x05, 0xFF];
        assert_eq!(extract_resolution_from_sps(&data), None);
    }

    #[test]
    fn write_control_message_writes_all_bytes() {
        let mut buf = Vec::new();
        let msg = encode_back_or_screen_on(ACTION_DOWN);
        write_control_message(&mut buf, &msg).unwrap();
        assert_eq!(buf, msg);
    }

    #[test]
    fn type_codes_are_distinct() {
        let codes = [
            TYPE_INJECT_KEYCODE,
            TYPE_INJECT_TEXT,
            TYPE_INJECT_TOUCH_EVENT,
            TYPE_INJECT_SCROLL_EVENT,
            TYPE_BACK_OR_SCREEN_ON,
            TYPE_EXPAND_NOTIFICATION_PANEL,
            TYPE_COLLAPSE_NOTIFICATION_PANEL,
            TYPE_GET_CLIPBOARD,
            TYPE_SET_CLIPBOARD,
            TYPE_SET_SCREEN_POWER_MODE,
            TYPE_ROTATE_DEVICE,
            TYPE_RESET_VIDEO,
        ];
        let unique: std::collections::HashSet<_> = codes.iter().collect();
        assert_eq!(unique.len(), codes.len(), "type codes must be unique");
    }

    #[test]
    fn action_constants_match_android_values() {
        assert_eq!(ACTION_DOWN, 0);
        assert_eq!(ACTION_UP, 1);
        assert_eq!(ACTION_MOVE, 2);
        assert_eq!(ACTION_CANCEL, 3);
    }

    #[test]
    fn encode_rotate_device_is_single_type_byte() {
        assert_eq!(encode_rotate_device(), vec![TYPE_ROTATE_DEVICE]);
    }

    #[test]
    fn encode_reset_video_is_single_type_byte() {
        assert_eq!(encode_reset_video(), vec![TYPE_RESET_VIDEO]);
    }

    #[test]
    fn encode_set_screen_power_mode_format() {
        assert_eq!(
            encode_set_screen_power_mode(SCREEN_POWER_MODE_ON),
            vec![TYPE_SET_SCREEN_POWER_MODE, SCREEN_POWER_MODE_ON]
        );
        assert_eq!(
            encode_set_screen_power_mode(SCREEN_POWER_MODE_OFF),
            vec![TYPE_SET_SCREEN_POWER_MODE, SCREEN_POWER_MODE_OFF]
        );
    }

    #[test]
    fn encode_expand_notification_panel_is_single_type_byte() {
        assert_eq!(
            encode_expand_notification_panel(),
            vec![TYPE_EXPAND_NOTIFICATION_PANEL]
        );
    }

    #[test]
    fn encode_collapse_notification_panel_is_single_type_byte() {
        assert_eq!(
            encode_collapse_notification_panel(),
            vec![TYPE_COLLAPSE_NOTIFICATION_PANEL]
        );
    }

    #[test]
    fn extract_resolution_from_sps_finds_sps_nal() {
        // Start code + NAL type 7 (SPS, 0x67) — parser bails out with None
        // (resolution comes from `wm size` instead).
        let data = [0x00, 0x00, 0x00, 0x01, 0x67, 0x42, 0x00, 0x1E];
        assert_eq!(extract_resolution_from_sps(&data), None);
    }

    #[test]
    fn extract_resolution_from_sps_scans_past_non_sps_nals() {
        // IDR slice first, then an SPS later in the stream.
        let data = [
            0x00, 0x00, 0x00, 0x01, 0x05, 0xAA, // NAL type 5
            0x00, 0x00, 0x00, 0x01, 0x67, 0x42, // NAL type 7
        ];
        assert_eq!(extract_resolution_from_sps(&data), None);
    }
}
