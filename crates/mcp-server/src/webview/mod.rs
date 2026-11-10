//! WebView module — Chrome DevTools Protocol bridge for WebView automation.

mod cdp_client;
mod session;
#[cfg(test)]
pub(crate) mod testkit;

pub use cdp_client::CdpClient;
#[cfg(test)]
pub(crate) use session::{
    FORCE_DISCONNECT_FAILURE, clear_session_for_test, install_session_for_test,
};
pub use session::{WebViewInfo, WebViewSession};
