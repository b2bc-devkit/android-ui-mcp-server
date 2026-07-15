//! Playwright module — WebView controller using CDP.

mod controller;
mod payload;

pub use controller::PlaywrightController;
pub use payload::{PAYLOAD_JS, PAYLOAD_VERSION};
