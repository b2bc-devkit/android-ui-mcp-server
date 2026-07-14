//! UI module — UIAutomator2 bridge for Android UI automation.

mod selector_engine;
mod ui_automator_bridge;
pub mod xml_parser;

pub use ui_automator_bridge::UiAutomatorBridge;
pub use xml_parser::{parse_ui_hierarchy, UiNode};
