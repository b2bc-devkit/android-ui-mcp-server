//! Playwright/WebView tools — 28 tools for WebView automation via CDP.

use crate::tools::registry::ToolRegistry;
use std::sync::Arc;

mod clear_console_log;
mod click;
mod dump_react_tree;
mod eval;
mod fill;
mod find_interactive;
mod get_console_log;
mod get_page_info;
mod get_react_fiber_key;
mod get_react_tree;
mod get_text;
mod health_check;
pub(crate) mod helpers;
mod inject_script;
mod poll_eval;
mod press;
mod query_selector;
mod query_selector_all;
mod react_click;
mod react_set_input;
mod scroll;
mod scroll_into_view;
mod scroll_to;
mod select_react_component;
mod set_value;
mod wait_for_network_idle;
mod wait_for_react_update;
mod wait_for_selector;
mod wait_for_text_change;

/// Register all 28 Playwright/WebView tools into the registry.
pub fn register_all(registry: &mut ToolRegistry) {
    registry.register(Arc::new(health_check::HealthCheckTool::new()));
    registry.register(Arc::new(click::ClickTool::new()));
    registry.register(Arc::new(fill::FillTool::new()));
    registry.register(Arc::new(press::PressTool::new()));
    registry.register(Arc::new(eval::EvalTool::new()));
    registry.register(Arc::new(poll_eval::PollEvalTool::new()));
    registry.register(Arc::new(get_text::GetTextTool::new()));
    registry.register(Arc::new(query_selector::QuerySelectorTool::new()));
    registry.register(Arc::new(query_selector_all::QuerySelectorAllTool::new()));
    registry.register(Arc::new(wait_for_selector::WaitForSelectorTool::new()));
    registry.register(Arc::new(wait_for_text_change::WaitForTextChangeTool::new()));
    registry.register(Arc::new(
        wait_for_network_idle::WaitForNetworkIdleTool::new(),
    ));
    registry.register(Arc::new(scroll::ScrollTool::new()));
    registry.register(Arc::new(scroll_to::ScrollToTool::new()));
    registry.register(Arc::new(scroll_into_view::ScrollIntoViewTool::new()));
    registry.register(Arc::new(set_value::SetValueTool::new()));
    registry.register(Arc::new(get_page_info::GetPageInfoTool::new()));
    registry.register(Arc::new(get_console_log::GetConsoleLogTool::new()));
    registry.register(Arc::new(clear_console_log::ClearConsoleLogTool::new()));
    registry.register(Arc::new(inject_script::InjectScriptTool::new()));
    registry.register(Arc::new(get_react_tree::GetReactTreeTool::new()));
    registry.register(Arc::new(dump_react_tree::DumpReactTreeTool::new()));
    registry.register(Arc::new(get_react_fiber_key::GetReactFiberKeyTool::new()));
    registry.register(Arc::new(react_click::ReactClickTool::new()));
    registry.register(Arc::new(react_set_input::ReactSetInputTool::new()));
    registry.register(Arc::new(
        select_react_component::SelectReactComponentTool::new(),
    ));
    registry.register(Arc::new(
        wait_for_react_update::WaitForReactUpdateTool::new(),
    ));
    registry.register(Arc::new(find_interactive::FindInteractiveTool::new()));
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn register_all_registers_28_pw_tools() {
        // ToolRegistry::new() already registers every tool category; calling
        // pw::register_all again must be idempotent (no duplicate pw_ tools).
        let mut registry = ToolRegistry::new();
        register_all(&mut registry);
        let pw_count = registry
            .list_definitions()
            .iter()
            .filter(|d| d.name.starts_with("pw_"))
            .count();
        assert_eq!(pw_count, 28);
        for name in [
            "pw_health_check",
            "pw_click",
            "pw_eval",
            "pw_wait_for_selector",
            "pw_find_interactive",
        ] {
            assert!(registry.definition(name).is_some(), "missing {name}");
        }
    }
}
