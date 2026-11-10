//! UI tools — 32 tools for Android UI automation via UIAutomator2.

use crate::tools::registry::ToolRegistry;
use std::sync::Arc;

mod back;
mod clear_text;
mod click;
mod click_by_text;
mod dismiss_dialog;
mod find_by_image;
mod find_elements;
mod get_clickable_elements;
mod get_clipboard;
mod get_current_activity;
mod get_device_info;
mod get_element_bounds;
mod get_ui_tree;
mod grant_permission;
mod highlight_element;
mod home;
mod input_text;
mod launch_app;
mod ocr;
mod play_actions;
mod press_key;
mod recent_apps;
mod record_actions;
mod rotate;
mod screenshot_element;
mod screenshot_region;
mod scroll_to;
mod set_clipboard;
mod swipe;
mod wait_for_activity;
mod wait_for_element;
mod webview;

/// Register all 32 UI tools into the registry.
pub fn register_all(registry: &mut ToolRegistry) {
    registry.register(Arc::new(click::ClickTool::new()));
    registry.register(Arc::new(click_by_text::ClickByTextTool::new()));
    registry.register(Arc::new(swipe::SwipeTool::new()));
    registry.register(Arc::new(input_text::InputTextTool::new()));
    registry.register(Arc::new(clear_text::ClearTextTool::new()));
    registry.register(Arc::new(back::BackTool::new()));
    registry.register(Arc::new(home::HomeTool::new()));
    registry.register(Arc::new(recent_apps::RecentAppsTool::new()));
    registry.register(Arc::new(press_key::PressKeyTool::new()));
    registry.register(Arc::new(rotate::RotateTool::new()));
    registry.register(Arc::new(get_ui_tree::GetUiTreeTool::new()));
    registry.register(Arc::new(find_elements::FindElementsTool::new()));
    registry.register(Arc::new(
        get_clickable_elements::GetClickableElementsTool::new(),
    ));
    registry.register(Arc::new(get_element_bounds::GetElementBoundsTool::new()));
    registry.register(Arc::new(screenshot_element::ScreenshotElementTool::new()));
    registry.register(Arc::new(screenshot_region::ScreenshotRegionTool::new()));
    registry.register(Arc::new(scroll_to::ScrollToTool::new()));
    registry.register(Arc::new(highlight_element::HighlightElementTool::new()));
    registry.register(Arc::new(launch_app::LaunchAppTool::new()));
    registry.register(Arc::new(get_current_activity::GetCurrentActivityTool::new()));
    registry.register(Arc::new(get_device_info::GetDeviceInfoTool::new()));
    registry.register(Arc::new(wait_for_element::WaitForElementTool::new()));
    registry.register(Arc::new(wait_for_activity::WaitForActivityTool::new()));
    registry.register(Arc::new(grant_permission::GrantPermissionTool::new()));
    registry.register(Arc::new(dismiss_dialog::DismissDialogTool::new()));
    registry.register(Arc::new(get_clipboard::GetClipboardTool::new()));
    registry.register(Arc::new(set_clipboard::SetClipboardTool::new()));
    registry.register(Arc::new(ocr::OcrTool::new()));
    registry.register(Arc::new(find_by_image::FindByImageTool::new()));
    registry.register(Arc::new(play_actions::PlayActionsTool::new()));
    registry.register(Arc::new(record_actions::RecordActionsTool::new()));
    registry.register(Arc::new(webview::WebviewTool::new()));
}

#[cfg(test)]
mod tests;
