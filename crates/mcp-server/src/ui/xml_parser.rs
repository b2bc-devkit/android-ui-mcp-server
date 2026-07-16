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
            .or_else(|| self.get_attr("content-desc"))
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

/// Parse `[x1,y1][x2,y2]` bounds string.
pub fn parse_bounds(s: &str) -> Option<(i32, i32, i32, i32)> {
    let s = s.trim();
    // Format: [x1,y1][x2,y2]
    let inner = s.strip_prefix('[')?.strip_suffix(']')?;
    // Now we have "x1,y1][x2,y2"
    let parts: Vec<&str> = inner.split("][").collect();
    if parts.len() != 2 {
        return None;
    }
    let p1: Vec<i32> = parts[0]
        .split(',')
        .filter_map(|s| s.trim().parse().ok())
        .collect();
    let p2: Vec<i32> = parts[1]
        .split(',')
        .filter_map(|s| s.trim().parse().ok())
        .collect();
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
