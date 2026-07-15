//! WebView module — Chrome DevTools Protocol bridge for WebView automation.

mod cdp_client;
mod session;

pub use cdp_client::CdpClient;
pub use session::{WebViewInfo, WebViewSession};
