//! XML parser for UIAutomator2 hierarchy dumps.
//!
//! Replaces `src/ui/xmlParser.ts`. Parses the XML output from
//! `uiautomator dump` into a tree of `UiNode` structs.

use serde::{Deserialize, Serialize};

/// A single node in the UI hierarchy (maps to an XML element).
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct UiNode {
    pub tag: String,
    #[serde(default)]
    pub attributes: serde_json::Map<String, serde_json::Value>,
    #[serde(default)]
    pub children: Vec<Self>,
}

impl UiNode {
    pub fn get_attr(&self, name: &str) -> Option<&str> {
        self.attributes.get(name).and_then(|v| v.as_str())
    }

    pub fn text(&self) -> Option<&str> {
        self.get_attr("text")
            .filter(|s| !s.is_empty())
            .or_else(|| self.get_attr("content-desc").filter(|s| !s.is_empty()))
    }

    pub fn bounds(&self) -> Option<(i32, i32, i32, i32)> {
        let bounds = self.get_attr("bounds")?;
        parse_bounds(bounds)
    }

    pub fn center(&self) -> Option<(i32, i32)> {
        let (x1, y1, x2, y2) = self.bounds()?;
        Some((x1.saturating_add(x2) / 2, y1.saturating_add(y2) / 2))
    }

    pub fn is_clickable(&self) -> bool {
        self.get_attr("clickable").is_some_and(|v| v == "true")
    }

    pub fn class(&self) -> Option<&str> {
        self.get_attr("class")
    }

    pub fn resource_id(&self) -> Option<&str> {
        self.get_attr("resource-id")
    }
}

/// Parse `[x1,y1][x2,y2]` bounds string. Tolerates whitespace within and
/// around the brackets (some Android devices emit `[ 10 , 20 ][ 110 , 220 ]`).
pub fn parse_bounds(s: &str) -> Option<(i32, i32, i32, i32)> {
    let s = s.trim();
    // Format: [x1,y1][x2,y2] (whitespace tolerated inside brackets)
    let inner = s.strip_prefix('[')?.strip_suffix(']')?;
    // Now we have "x1,y1][x2,y2" (possibly with surrounding whitespace).
    // Remove all whitespace so the `][` split works regardless of spacing.
    let inner: String = inner.chars().filter(|c| !c.is_whitespace()).collect();
    let parts: Vec<&str> = inner.split("][").collect();
    if parts.len() != 2 {
        return None;
    }
    let p1: Vec<i32> = parts[0].split(',').filter_map(|s| s.parse().ok()).collect();
    let p2: Vec<i32> = parts[1].split(',').filter_map(|s| s.parse().ok()).collect();
    if p1.len() == 2 && p2.len() == 2 {
        Some((p1[0], p1[1], p2[0], p2[1]))
    } else {
        None
    }
}

/// Parse UIAutomator XML dump into a tree of UiNode.
pub fn parse_ui_hierarchy(xml: &str) -> Result<UiNode, String> {
    use quick_xml::events::Event;
    use quick_xml::Reader;

    // Strip UTF-8 BOM if present — some Android devices include it in the dump.
    let xml = xml.trim_start_matches('\u{FEFF}');

    let mut reader = Reader::from_str(xml);
    reader.config_mut().trim_text(true);

    let mut stack: Vec<UiNode> = Vec::new();
    let mut root: Option<UiNode> = None;
    let mut buf = Vec::new();

    loop {
        match reader.read_event_into(&mut buf) {
            Ok(Event::Start(e)) => {
                let tag = String::from_utf8_lossy(e.name().as_ref()).to_string();
                let mut attributes = serde_json::Map::new();
                for attr in e.attributes().flatten() {
                    let key = String::from_utf8_lossy(attr.key.as_ref()).to_string();
                    let val = String::from_utf8_lossy(&attr.value).to_string();
                    attributes.insert(key, serde_json::Value::String(val));
                }
                let node = UiNode {
                    tag,
                    attributes,
                    children: Vec::new(),
                };
                stack.push(node);
            }
            Ok(Event::End(_)) => {
                if let Some(node) = stack.pop() {
                    if let Some(parent) = stack.last_mut() {
                        parent.children.push(node);
                    } else {
                        root = Some(node);
                    }
                }
            }
            Ok(Event::Empty(e)) => {
                let tag = String::from_utf8_lossy(e.name().as_ref()).to_string();
                let mut attributes = serde_json::Map::new();
                for attr in e.attributes().flatten() {
                    let key = String::from_utf8_lossy(attr.key.as_ref()).to_string();
                    let val = String::from_utf8_lossy(&attr.value).to_string();
                    attributes.insert(key, serde_json::Value::String(val));
                }
                let node = UiNode {
                    tag,
                    attributes,
                    children: Vec::new(),
                };
                if let Some(parent) = stack.last_mut() {
                    parent.children.push(node);
                } else {
                    root = Some(node);
                }
            }
            Ok(Event::Eof) => break,
            Err(e) => return Err(format!("XML parse error: {e}")),
            _ => {}
        }
        buf.clear();
    }

    root.ok_or_else(|| "Empty XML document".to_string())
}

/// Find all nodes matching an XPath-like query.
/// For now, supports simple tag name and attribute matching.
/// Full XPath support via sxd-xpath is available but requires DOM conversion.
pub fn find_by_xpath<'a>(root: &'a UiNode, xpath: &str) -> Vec<&'a UiNode> {
    // Simple implementation: search by tag name or //tag[@attr='value']
    let mut results = Vec::new();
    collect_matching(root, xpath, &mut results);
    results
}

fn collect_matching<'a>(node: &'a UiNode, xpath: &str, results: &mut Vec<&'a UiNode>) {
    // Simplified XPath support: //tag, //tag[@attr='value'], //tag[contains(@attr,'value')]
    // Full XPath would require sxd-xpath; this covers the common cases used by MCP tools.
    // Note: tag matching is case-insensitive (Android class names vary in case),
    // but predicate values are case-sensitive (text content matters).
    if !xpath.contains("//") {
        for child in &node.children {
            collect_matching(child, xpath, results);
        }
        return;
    }

    let after_slashes = xpath.strip_prefix("//").unwrap_or(xpath);
    // Split tag from predicate using the ORIGINAL xpath (preserve case in predicate).
    let (tag_part_orig, predicate) = match after_slashes.split_once('[') {
        Some((t, p)) => (t.trim(), Some(p.trim_end_matches(']'))),
        None => (after_slashes.trim(), None),
    };
    let tag_part_lower = tag_part_orig.to_lowercase();
    let node_class = node.class().unwrap_or("").to_lowercase();

    if !tag_part_lower.is_empty()
        && (node_class.ends_with(&tag_part_lower) || node.tag.to_lowercase() == tag_part_lower)
    {
        // If there's a predicate, check it; otherwise accept the node.
        if let Some(pred) = predicate {
            if matches_predicate(node, pred) {
                results.push(node);
            }
        } else {
            results.push(node);
        }
    }

    for child in &node.children {
        collect_matching(child, xpath, results);
    }
}

/// Check if a node matches a simplified XPath predicate like `@attr='value'`
/// or `contains(@attr,'value')`. Returns false for unsupported predicates.
fn matches_predicate(node: &UiNode, predicate: &str) -> bool {
    let pred = predicate.trim();
    // contains(@attr,'value')
    if let Some(rest) = pred
        .strip_prefix("contains(")
        .and_then(|s| s.strip_suffix(')'))
    {
        // rest = "@attr,'value'"
        if let Some((attr_part, val_part)) = rest.split_once(',') {
            let attr = attr_part
                .trim()
                .strip_prefix('@')
                .unwrap_or(attr_part)
                .trim();
            let val = val_part.trim().trim_matches('\'').trim_matches('"');
            if let Some(node_val) = node.get_attr(attr) {
                return node_val.contains(val);
            }
        }
        return false;
    }
    // @attr='value' or @attr="value"
    if let Some(rest) = pred.strip_prefix('@') {
        if let Some((attr, val)) = rest.split_once('=') {
            let attr = attr.trim();
            let val = val.trim().trim_matches('\'').trim_matches('"');
            if let Some(node_val) = node.get_attr(attr) {
                return node_val == val;
            }
        }
    }
    // Unsupported predicate — don't match to avoid false positives.
    false
}

/// Find all clickable elements in the tree.
pub fn find_clickable(root: &UiNode) -> Vec<&UiNode> {
    let mut results = Vec::new();
    collect_clickable(root, &mut results);
    results
}

fn collect_clickable<'a>(node: &'a UiNode, results: &mut Vec<&'a UiNode>) {
    if node.is_clickable() {
        results.push(node);
    }
    for child in &node.children {
        collect_clickable(child, results);
    }
}

/// Find elements by text content.
pub fn find_by_text<'a>(root: &'a UiNode, text: &str) -> Vec<&'a UiNode> {
    let mut results = Vec::new();
    collect_by_text(root, text, &mut results);
    results
}

fn collect_by_text<'a>(node: &'a UiNode, text: &str, results: &mut Vec<&'a UiNode>) {
    if let Some(node_text) = node.text() {
        if node_text.contains(text) {
            results.push(node);
        }
    }
    for child in &node.children {
        collect_by_text(child, text, results);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn attr_node(tag: &str, attrs: &[(&str, &str)]) -> UiNode {
        let mut attributes = serde_json::Map::new();
        for (k, v) in attrs {
            attributes.insert((*k).to_string(), json!(v));
        }
        UiNode {
            tag: tag.to_string(),
            attributes,
            children: Vec::new(),
        }
    }

    #[test]
    fn parse_bounds_valid() {
        assert_eq!(parse_bounds("[10,20][110,220]"), Some((10, 20, 110, 220)));
        assert_eq!(parse_bounds("[0,0][1080,2400]"), Some((0, 0, 1080, 2400)));
    }

    #[test]
    fn parse_bounds_with_whitespace() {
        assert_eq!(
            parse_bounds(" [ 10 , 20 ] [ 110 , 220 ] "),
            Some((10, 20, 110, 220))
        );
    }

    #[test]
    fn parse_bounds_negative_coords() {
        assert_eq!(parse_bounds("[-5,-10][100,200]"), Some((-5, -10, 100, 200)));
    }

    #[test]
    fn parse_bounds_invalid_formats() {
        assert_eq!(parse_bounds("not bounds"), None);
        assert_eq!(parse_bounds("[10,20]"), None); // missing second pair
        assert_eq!(parse_bounds("[10,20][110]"), None); // incomplete second pair
        assert_eq!(parse_bounds("[10,20][110,abc]"), None); // non-numeric
        assert_eq!(parse_bounds(""), None);
    }

    #[test]
    fn node_get_attr_returns_value() {
        let node = attr_node("button", &[("text", "Save"), ("class", "android.Button")]);
        assert_eq!(node.get_attr("text"), Some("Save"));
        assert_eq!(node.get_attr("class"), Some("android.Button"));
        assert_eq!(node.get_attr("missing"), None);
    }

    #[test]
    fn node_text_prefers_text_over_content_desc() {
        let node = attr_node("btn", &[("text", "Hello"), ("content-desc", "alt")]);
        assert_eq!(node.text(), Some("Hello"));
    }

    #[test]
    fn node_text_falls_back_to_content_desc_when_text_empty() {
        let node = attr_node("btn", &[("text", ""), ("content-desc", "alt")]);
        assert_eq!(node.text(), Some("alt"));
    }

    #[test]
    fn node_text_returns_none_when_both_empty() {
        let node = attr_node("btn", &[("text", ""), ("content-desc", "")]);
        assert_eq!(node.text(), None);
    }

    #[test]
    fn node_center_is_midpoint() {
        let node = attr_node("btn", &[("bounds", "[0,0][100,200]")]);
        assert_eq!(node.center(), Some((50, 100)));
    }

    #[test]
    fn node_center_saturates_on_overflow() {
        let node = attr_node("btn", &[("bounds", "[2147483640,0][2147483647,100]")]);
        // saturating_add(2147483640, 2147483647) = 2147483647 (i32::MAX), /2 = 1073741823
        let (cx, cy) = node.center().unwrap();
        assert_eq!(cx, 1_073_741_823);
        assert_eq!(cy, 50);
    }

    #[test]
    fn node_is_clickable_true() {
        let node = attr_node("btn", &[("clickable", "true")]);
        assert!(node.is_clickable());
    }

    #[test]
    fn node_is_clickable_false_for_other_values() {
        let node_false = attr_node("btn", &[("clickable", "false")]);
        let node_missing = attr_node("btn", &[]);
        assert!(!node_false.is_clickable());
        assert!(!node_missing.is_clickable());
    }

    #[test]
    fn parse_ui_hierarchy_simple() {
        let xml = r#"<?xml version='1.0' encoding='UTF-8'?>
<hierarchy>
  <node text="Hello" bounds="[0,0][100,100]">
    <child text="World" />
  </node>
</hierarchy>"#;
        let root = parse_ui_hierarchy(xml).unwrap();
        assert_eq!(root.tag, "hierarchy");
        assert_eq!(root.children.len(), 1);
        let first = &root.children[0];
        assert_eq!(first.tag, "node");
        assert_eq!(first.get_attr("text"), Some("Hello"));
        assert_eq!(first.children.len(), 1);
        assert_eq!(first.children[0].get_attr("text"), Some("World"));
    }

    #[test]
    fn parse_ui_hierarchy_strips_utf8_bom() {
        let xml = "\u{FEFF}<?xml version='1.0'?><root><child/></root>";
        let root = parse_ui_hierarchy(xml).unwrap();
        assert_eq!(root.tag, "root");
        assert_eq!(root.children.len(), 1);
    }

    #[test]
    fn parse_ui_hierarchy_self_closing_root() {
        let xml = "<?xml version='1.0'?><root/>";
        let root = parse_ui_hierarchy(xml).unwrap();
        assert_eq!(root.tag, "root");
        assert!(root.children.is_empty());
    }

    #[test]
    fn parse_ui_hierarchy_empty_returns_error() {
        assert!(parse_ui_hierarchy("").is_err());
        assert!(parse_ui_hierarchy("not xml").is_err());
    }

    #[test]
    fn find_clickable_collects_all_levels() {
        let mut root = attr_node("root", &[]);
        let mut parent = attr_node("parent", &[("clickable", "false")]);
        parent
            .children
            .push(attr_node("child1", &[("clickable", "true")]));
        parent
            .children
            .push(attr_node("child2", &[("clickable", "false")]));
        root.children.push(parent);
        root.children
            .push(attr_node("top", &[("clickable", "true")]));
        let clickable = find_clickable(&root);
        assert_eq!(clickable.len(), 2);
        assert_eq!(clickable[0].tag, "child1");
        assert_eq!(clickable[1].tag, "top");
    }

    #[test]
    fn find_by_text_matches_text_and_content_desc() {
        let mut root = attr_node("root", &[]);
        root.children
            .push(attr_node("a", &[("text", "Save changes")])); // contains "Save"
        root.children.push(attr_node(
            "b",
            &[("text", ""), ("content-desc", "Save all")],
        )); // content-desc fallback
        root.children.push(attr_node("c", &[("text", "Delete")])); // no match
        let matches = find_by_text(&root, "Save");
        assert_eq!(matches.len(), 2);
    }

    #[test]
    fn find_by_xpath_matches_by_tag_case_insensitive() {
        let mut root = attr_node("root", &[]);
        root.children
            .push(attr_node("node", &[("class", "android.widget.Button")]));
        root.children
            .push(attr_node("node", &[("class", "android.widget.TextView")]));
        let buttons = find_by_xpath(&root, "//Button");
        assert_eq!(buttons.len(), 1);
    }

    #[test]
    fn find_by_xpath_with_attribute_predicate() {
        let mut root = attr_node("root", &[]);
        root.children.push(attr_node(
            "node",
            &[("text", "Save"), ("class", "android.Button")],
        ));
        root.children.push(attr_node(
            "node",
            &[("text", "Delete"), ("class", "android.Button")],
        ));
        let matches = find_by_xpath(&root, "//Button[@text='Save']");
        assert_eq!(matches.len(), 1);
        assert_eq!(matches[0].get_attr("text"), Some("Save"));
    }

    #[test]
    fn find_by_xpath_with_contains_predicate() {
        let mut root = attr_node("root", &[]);
        root.children.push(attr_node(
            "node",
            &[("text", "Save changes"), ("class", "android.Button")],
        ));
        root.children.push(attr_node(
            "node",
            &[("text", "Delete"), ("class", "android.Button")],
        ));
        let matches = find_by_xpath(&root, "//Button[contains(@text,'Save')]");
        assert_eq!(matches.len(), 1);
        assert_eq!(matches[0].get_attr("text"), Some("Save changes"));
    }

    #[test]
    fn find_by_xpath_returns_empty_for_no_match() {
        let root = attr_node("root", &[]);
        assert!(find_by_xpath(&root, "//Nonexistent").is_empty());
    }
}
