//! UI module — UIAutomator2 bridge for Android UI automation.

pub mod clipboard;
mod selector_engine;
mod ui_automator_bridge;
mod uia2_http;
pub mod uia2_server;
pub mod xml_parser;

pub use ui_automator_bridge::UiAutomatorBridge;
pub use uia2_server::{UiAutomatorState, UiAutomatorStatus};
pub use xml_parser::{UiNode, parse_ui_hierarchy};
