//! Selector engine — XPath and attribute-based element selection.
//!
//! Replaces `src/ui/selectorEngine.ts`. For now, uses the simplified
//! find_by_xpath from xml_parser (tag/attribute matching). Full XPath
//! support via sxd-xpath can be added later if needed.

use crate::ui::xml_parser::UiNode;

/// Evaluate an XPath-like expression against the UI hierarchy.
/// Currently supports simplified queries: //TagName, //TagName[@attr='value']
#[allow(dead_code)]
pub fn xpath_query(root: &UiNode, xpath: &str) -> Vec<UiNode> {
    crate::ui::xml_parser::find_by_xpath(root, xpath)
        .into_iter()
        .cloned()
        .collect()
}
