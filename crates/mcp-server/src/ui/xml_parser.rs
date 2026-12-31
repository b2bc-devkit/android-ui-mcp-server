//! XML parser for UIAutomator2 hierarchy dumps.
//!
//! Replaces `src/ui/xmlParser.ts`. Parses the XML output from
//! `uiautomator dump` (or the UiAutomator2 server's `/source`) into a tree of
//! `UiNode` structs.

use serde::de::{MapAccess, Visitor};
use serde::ser::SerializeMap;
use serde::{Deserialize, Deserializer, Serialize, Serializer};

/// Node attributes in document order. A flat vector beats a map here: a node
/// carries ~15–25 short attributes and lookups are rare compared to parsing.
/// Serializes as a JSON object.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Attributes(Vec<(Box<str>, Box<str>)>);

impl Attributes {
    /// Get the value for a given attribute name.
    pub fn get(&self, name: &str) -> Option<&str> {
        self.0.iter().find(|(k, _)| &**k == name).map(|(_, v)| &**v)
    }

    /// Insert or update an attribute.
    pub fn insert(&mut self, name: impl Into<Box<str>>, value: impl Into<Box<str>>) {
        let name = name.into();
        let value = value.into();
        if let Some(slot) = self.0.iter_mut().find(|(k, _)| *k == name) {
            slot.1 = value;
        } else {
            self.0.push((name, value));
        }
    }

    /// Number of attributes.
    pub const fn len(&self) -> usize {
        self.0.len()
    }

    /// Whether there are no attributes.
    pub const fn is_empty(&self) -> bool {
        self.0.is_empty()
    }

    /// Iterate over attributes as string slices.
    pub fn iter(&self) -> impl Iterator<Item = (&str, &str)> {
        self.0.iter().map(|(k, v)| (&**k, &**v))
    }
}

impl Serialize for Attributes {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        let mut map = serializer.serialize_map(Some(self.0.len()))?;
        for (k, v) in &self.0 {
            map.serialize_entry(&**k, &**v)?;
        }
        map.end()
    }
}

impl<'de> Deserialize<'de> for Attributes {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        struct AttributesVisitor;
        impl<'de> Visitor<'de> for AttributesVisitor {
            type Value = Attributes;
            fn expecting(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
                f.write_str("a map of string attributes")
            }
            fn visit_map<A: MapAccess<'de>>(self, mut access: A) -> Result<Self::Value, A::Error> {
                let mut attrs = Attributes(Vec::with_capacity(access.size_hint().unwrap_or(0)));
                while let Some((k, v)) = access.next_entry::<String, String>()? {
                    attrs.insert(k, v);
                }
                Ok(attrs)
            }
        }
        deserializer.deserialize_map(AttributesVisitor)
    }
}

/// A single node in the UI hierarchy (maps to an XML element).
/// A single node in the UI hierarchy (maps to an XML element).
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct UiNode {
    /// XML element tag name.
    pub tag: String,
    /// Node attributes in document order.
    #[serde(default)]
    pub attributes: Attributes,
    /// Child nodes.
    #[serde(default)]
    pub children: Vec<Self>,
}

impl UiNode {
    /// Get a node attribute by name.
    pub fn get_attr(&self, name: &str) -> Option<&str> {
        self.attributes.get(name)
    }

    /// Visible text content, preferring `text` over `content-desc`.
    pub fn text(&self) -> Option<&str> {
        self.get_attr("text")
            .filter(|s| !s.is_empty())
            .or_else(|| self.get_attr("content-desc").filter(|s| !s.is_empty()))
    }

    /// Parse the `bounds` attribute into (x1, y1, x2, y2).
    pub fn bounds(&self) -> Option<(i32, i32, i32, i32)> {
        let bounds = self.get_attr("bounds")?;
        parse_bounds(bounds)
    }

    /// Center point of the node bounds.
    pub fn center(&self) -> Option<(i32, i32)> {
        let (x1, y1, x2, y2) = self.bounds()?;
        Some((x1.saturating_add(x2) / 2, y1.saturating_add(y2) / 2))
    }

    /// Whether the node is marked clickable.
    pub fn is_clickable(&self) -> bool {
        self.get_attr("clickable").is_some_and(|v| v == "true")
    }

    /// The `class` attribute (e.g. `android.widget.Button`).
    pub fn class(&self) -> Option<&str> {
        self.get_attr("class")
    }

    /// The `resource-id` attribute.
    pub fn resource_id(&self) -> Option<&str> {
        self.get_attr("resource-id")
    }
}

/// Parse `[x1,y1][x2,y2]` bounds string. Tolerates whitespace anywhere
/// (some Android devices emit `[ 10 , 20 ][ 110 , 220 ]`). Allocation-free.
pub fn parse_bounds(s: &str) -> Option<(i32, i32, i32, i32)> {
    fn expect(it: &mut impl Iterator<Item = u8>, want: u8) -> Option<()> {
        (it.next()? == want).then_some(())
    }
    fn number(it: &mut std::iter::Peekable<impl Iterator<Item = u8>>) -> Option<i32> {
        let negative = match it.peek()? {
            b'-' => {
                it.next();
                true
            }
            b'+' => {
                it.next();
                false
            }
            _ => false,
        };
        let mut value: i64 = 0;
        let mut digits = 0;
        while let Some(&b) = it.peek() {
            if !b.is_ascii_digit() {
                break;
            }
            it.next();
            value = value.checked_mul(10)?.checked_add(i64::from(b - b'0'))?;
            digits += 1;
        }
        if digits == 0 {
            return None;
        }
        i32::try_from(if negative { -value } else { value }).ok()
    }

    let mut it = s.bytes().filter(|b| !b.is_ascii_whitespace()).peekable();
    let mut v = [0i32; 4];
    for pair in 0..2 {
        expect(&mut it, b'[')?;
        v[pair * 2] = number(&mut it)?;
        expect(&mut it, b',')?;
        v[pair * 2 + 1] = number(&mut it)?;
        expect(&mut it, b']')?;
    }
    if it.next().is_some() {
        return None;
    }
    Some(v.into())
}

/// Parse UIAutomator XML dump into a tree of UiNode.
///
/// # Errors
///
/// Returns an error if the XML is malformed or the document is empty.
pub fn parse_ui_hierarchy(xml: &str) -> Result<UiNode, String> {
    parse_hierarchy(xml, false)
}

/// Parse the UiAutomator2 server's `/source` XML.
///
/// Its element names are the view class names (`<android.widget.Button …>`). Every element below the
/// root is renamed to `node` (keeping the class in `class`) so the result is
/// shaped exactly like a `uiautomator dump` tree.
///
/// # Errors
///
/// Returns an error if the XML is malformed or the document is empty.
pub fn parse_server_hierarchy(xml: &str) -> Result<UiNode, String> {
    parse_hierarchy(xml, true)
}

#[expect(
    clippy::fn_params_excessive_bools,
    reason = "normalize flag mirrors the TS parser options"
)]
fn element_to_node(e: &quick_xml::events::BytesStart<'_>, normalize_tag: bool) -> UiNode {
    let name = e.name();
    let raw_tag: &str = name.as_ref();
    let mut attributes = Attributes(Vec::with_capacity(24));
    for attr in e.attributes().flatten() {
        let key: &str = attr.key.as_ref();
        // Values are stored decoded (`&amp;` → `&`, `&#10;` → `\n`) so text
        // matching works on what the user sees on screen.
        #[expect(
            deprecated,
            reason = "unescape_value is deprecated but still the simplest way to decode XML entities"
        )]
        let value = attr.unescape_value().unwrap_or_else(|_| attr.value.clone());
        attributes.0.push((key.into(), value.into()));
    }
    let tag = if normalize_tag && raw_tag != "hierarchy" {
        if attributes.get("class").is_none() {
            attributes.0.push(("class".into(), raw_tag.into()));
        }
        "node".to_string()
    } else {
        raw_tag.to_string()
    };
    UiNode {
        tag,
        attributes,
        children: Vec::new(),
    }
}

/// Parse XML into a UiNode tree.
///
/// # Errors
///
/// Returns an error if XML parsing fails.
/// Parse XML into a UiNode tree.
///
/// # Errors
///
/// Returns an error if XML parsing fails.
#[expect(
    clippy::fn_params_excessive_bools,
    reason = "signature mirrors the original TS parser options"
)]
fn parse_hierarchy(xml: &str, normalize_tags: bool) -> Result<UiNode, String> {
    use quick_xml::Reader;
    use quick_xml::events::Event;

    // Strip UTF-8 BOM if present — some Android devices include it in the dump.
    let xml = xml.trim_start_matches('\u{FEFF}');

    let mut reader = Reader::from_str(xml);
    reader.config_mut().trim_text(true);

    let mut stack: Vec<UiNode> = Vec::new();
    let mut root: Option<UiNode> = None;

    loop {
        match reader.read_event() {
            Ok(Event::Start(e)) => {
                stack.push(element_to_node(&e, normalize_tags));
            }
            Ok(Event::End(_)) => {
                // quick-xml only emits `End` for a tag with a matching
                // `Start` (check_end_names + allow_unmatched_ends=false),
                // and our stack tracks every `Start`, so `pop` always
                // yields the element being closed.
                let node = stack.pop().expect("end tag always matches an open element");
                if let Some(parent) = stack.last_mut() {
                    parent.children.push(node);
                } else {
                    root = Some(node);
                }
            }
            Ok(Event::Empty(e)) => {
                let node = element_to_node(&e, normalize_tags);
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
    }

    root.ok_or_else(|| "Empty XML document".to_string())
}

/// Simplified XPath predicate, parsed once per query.
#[derive(Debug)]
enum Predicate<'q> {
    /// Attribute equals a value.
    Equals { attr: &'q str, value: &'q str },
    /// Attribute contains a value.
    Contains { attr: &'q str, value: &'q str },
    /// Predicate not supported.
    Unsupported,
}

impl<'q> Predicate<'q> {
    /// Parse a predicate string like `@attr='value'` or `contains(@attr,'value')`.
    ///
    /// # Panics
    ///
    /// This function does not panic.
    fn parse(predicate: &'q str) -> Self {
        let pred = predicate.trim();
        if let Some(rest) = pred
            .strip_prefix("contains(")
            .and_then(|s| s.strip_suffix(')'))
        {
            return rest.split_once(',').map_or(Self::Unsupported, |(a, v)| {
                let attr = a.trim().strip_prefix('@').unwrap_or(a).trim();
                let value = v.trim().trim_matches('\'').trim_matches('"');
                Self::Contains { attr, value }
            });
        }
        if let Some((attr, value)) = pred.strip_prefix('@').and_then(|r| r.split_once('=')) {
            return Self::Equals {
                attr: attr.trim(),
                value: value.trim().trim_matches('\'').trim_matches('"'),
            };
        }
        Self::Unsupported
    }

    fn matches(&self, node: &UiNode) -> bool {
        match self {
            Self::Equals { attr, value } => node.get_attr(attr) == Some(*value),
            Self::Contains { attr, value } => {
                node.get_attr(attr).is_some_and(|v| v.contains(value))
            }
            Self::Unsupported => false,
        }
    }
}

/// `//tag[predicate]` query compiled once before walking the tree.
#[derive(Debug)]
struct XPathQuery<'q> {
    /// Lowercase tag name to match.
    tag_lower: String,
    /// Whether tag is ASCII-only (faster comparison).
    ascii: bool,
    /// Optional predicate to filter nodes.
    predicate: Option<Predicate<'q>>,
}

impl<'q> XPathQuery<'q> {
    /// Compile an XPath-like query string.
    fn compile(xpath: &'q str) -> Option<Self> {
        if !xpath.contains("//") {
            return None;
        }
        let after_slashes = xpath.strip_prefix("//").unwrap_or(xpath);
        let (tag, predicate) = match after_slashes.split_once('[') {
            Some((t, p)) => (t.trim(), Some(Predicate::parse(p.trim_end_matches(']')))),
            None => (after_slashes.trim(), None),
        };
        if tag.is_empty() {
            return None;
        }
        let tag_lower = tag.to_lowercase();
        Some(Self {
            ascii: tag_lower.is_ascii(),
            tag_lower,
            predicate,
        })
    }

    /// Tag match is case-insensitive (Android class names vary in case);
    /// predicate values stay case-sensitive.
    /// Check if a node matches the query tag.
    fn tag_matches(&self, node: &UiNode) -> bool {
        let class = node.class().unwrap_or("");
        if self.ascii {
            let want = self.tag_lower.as_bytes();
            let class = class.as_bytes();
            (class.len() >= want.len()
                && class[class.len() - want.len()..].eq_ignore_ascii_case(want))
                || node.tag.as_bytes().eq_ignore_ascii_case(want)
        } else {
            class.to_lowercase().ends_with(&self.tag_lower)
                || node.tag.to_lowercase() == self.tag_lower
        }
    }

    fn matches(&self, node: &UiNode) -> bool {
        self.tag_matches(node) && self.predicate.as_ref().is_none_or(|p| p.matches(node))
    }
}

/// Find all nodes matching an XPath-like query.
/// Supports `//tag`, `//tag[@attr='value']` and `//tag[contains(@attr,'value')]`.
pub fn find_by_xpath<'a>(root: &'a UiNode, xpath: &str) -> Vec<&'a UiNode> {
    let mut results = Vec::new();
    if let Some(query) = XPathQuery::compile(xpath) {
        collect_matching(root, &query, &mut results);
    }
    results
}

fn collect_matching<'a>(node: &'a UiNode, query: &XPathQuery<'_>, results: &mut Vec<&'a UiNode>) {
    if query.matches(node) {
        results.push(node);
    }
    for child in &node.children {
        collect_matching(child, query, results);
    }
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
    // Match the `text` attribute and the `content-desc` attribute
    // independently — the documented contract is "text or
    // content-description matches". `UiNode::text()` would not do here: it
    // falls back to content-desc only when `text` is empty, so a button with
    // both attributes (e.g. text uppercased by Android, content-desc in the
    // original casing) could never be found through its description.
    let text_match = node
        .get_attr("text")
        .is_some_and(|t| !t.is_empty() && t.contains(text));
    let desc_match = node
        .get_attr("content-desc")
        .is_some_and(|t| !t.is_empty() && t.contains(text));
    if text_match || desc_match {
        results.push(node);
    }
    for child in &node.children {
        collect_by_text(child, text, results);
    }
}

/// Find elements by resource ID.
pub fn find_by_resource_id<'a>(root: &'a UiNode, resource_id: &str) -> Vec<&'a UiNode> {
    let mut results = Vec::new();
    collect_by_resource_id(root, resource_id, &mut results);
    results
}

fn collect_by_resource_id<'a>(node: &'a UiNode, resource_id: &str, results: &mut Vec<&'a UiNode>) {
    if node.resource_id() == Some(resource_id) {
        results.push(node);
    }
    for child in &node.children {
        collect_by_resource_id(child, resource_id, results);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn attr_node(tag: &str, attrs: &[(&str, &str)]) -> UiNode {
        let mut attributes = Attributes::default();
        for (k, v) in attrs {
            attributes.insert(*k, *v);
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

    // NOTE: `stack.pop()` in the End-event branch cannot yield `None` —
    // quick-xml rejects unmatched/mismatched close tags before emitting
    // `Event::End`, so the stack always holds the closing element.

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
    fn find_by_text_matches_content_desc_even_when_text_differs() {
        // Regression test: a button whose visible text is uppercased by
        // Android (`PRIMARY BUTTON`) but whose content-desc keeps the original
        // casing (`Primary Button`) must be findable through either string —
        // the old implementation consulted content-desc only when text was
        // empty, so the description could never match.
        let mut root = attr_node("root", &[]);
        root.children.push(attr_node(
            "btn",
            &[
                ("text", "PRIMARY BUTTON"),
                ("content-desc", "Primary Button"),
            ],
        ));
        assert_eq!(find_by_text(&root, "Primary Button").len(), 1);
        assert_eq!(find_by_text(&root, "PRIMARY BUTTON").len(), 1);
        assert_eq!(find_by_text(&root, "unrelated").len(), 0);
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

    #[test]
    fn parse_decodes_attribute_entities() {
        let xml = r#"<hierarchy><node text="A &amp; B &quot;q&quot;&#10;x" content-desc="&lt;tag&gt;" /></hierarchy>"#;
        let root = parse_ui_hierarchy(xml).unwrap();
        let node = &root.children[0];
        assert_eq!(node.get_attr("text"), Some("A & B \"q\"\nx"));
        assert_eq!(node.get_attr("content-desc"), Some("<tag>"));
        assert_eq!(find_by_text(&root, "A & B").len(), 1);
    }

    #[test]
    fn parse_server_hierarchy_normalizes_class_tags() {
        let xml = r#"<?xml version="1.0" encoding="UTF-8"?>
<hierarchy rotation="0" width="1080" height="2400">
  <android.widget.FrameLayout index="0" class="android.widget.FrameLayout" bounds="[0,0][1080,2400]">
    <android.widget.Button index="0" text="OK" clickable="true" bounds="[10,10][110,60]" />
  </android.widget.FrameLayout>
</hierarchy>"#;
        let root = parse_server_hierarchy(xml).unwrap();
        assert_eq!(root.tag, "hierarchy");
        let frame = &root.children[0];
        assert_eq!(frame.tag, "node");
        assert_eq!(frame.class(), Some("android.widget.FrameLayout"));
        let button = &frame.children[0];
        assert_eq!(button.tag, "node");
        assert_eq!(button.class(), Some("android.widget.Button"));
        assert_eq!(find_by_xpath(&root, "//node[@text='OK']").len(), 1);
        assert_eq!(find_by_xpath(&root, "//Button").len(), 1);
    }

    #[test]
    fn attributes_serialize_as_object_and_roundtrip() {
        let node = attr_node("node", &[("text", "Hi"), ("bounds", "[0,0][1,1]")]);
        let json = serde_json::to_value(&node).unwrap();
        assert_eq!(json["attributes"]["text"], "Hi");
        assert_eq!(json["attributes"]["bounds"], "[0,0][1,1]");
        let back: UiNode = serde_json::from_value(json).unwrap();
        assert_eq!(back.get_attr("text"), Some("Hi"));
        assert_eq!(back.get_attr("bounds"), Some("[0,0][1,1]"));
        assert_eq!(back.attributes.len(), 2);
    }

    #[test]
    fn find_by_xpath_without_double_slash_matches_nothing() {
        let root = attr_node("node", &[("class", "android.widget.Button")]);
        assert!(find_by_xpath(&root, "Button").is_empty());
        assert!(find_by_xpath(&root, "//").is_empty());
    }

    #[test]
    fn parse_bounds_rejects_trailing_garbage_and_overflow() {
        assert_eq!(parse_bounds("[0,0][1,1]x"), None);
        assert_eq!(parse_bounds("[0,0][1,99999999999]"), None);
        assert_eq!(parse_bounds("[+1,2][3,4]"), Some((1, 2, 3, 4)));
    }

    #[test]
    fn parse_bounds_rejects_i64_and_empty_digit_overflows() {
        // 20 digits overflows the i64 accumulator before the i32 check.
        assert_eq!(parse_bounds("[0,0][1,99999999999999999999]"), None);
        // A sign with no digits is not a number.
        assert_eq!(parse_bounds("[-,1][2,3]"), None);
        assert_eq!(parse_bounds("[+,1][2,3]"), None);
        // Brackets/commas in the wrong places fail `expect`.
        assert_eq!(parse_bounds("(1,2)[3,4]"), None);
        assert_eq!(parse_bounds("[1;2][3,4]"), None);
        assert_eq!(parse_bounds("[1,2][3,4"), None);
    }

    #[test]
    fn attributes_insert_updates_existing_key() {
        let mut attributes = Attributes::default();
        attributes.insert("text", "old");
        attributes.insert("text", "new");
        attributes.insert("class", "android.Button");
        assert_eq!(attributes.len(), 2);
        assert_eq!(attributes.get("text"), Some("new"));
        assert!(!attributes.is_empty());
        let collected: Vec<(&str, &str)> = attributes.iter().collect();
        assert_eq!(
            collected,
            vec![("text", "new"), ("class", "android.Button")]
        );
        assert!(Attributes::default().is_empty());
    }

    #[test]
    fn attributes_deserialize_rejects_non_map() {
        let json = serde_json::json!({"tag": "node", "attributes": ["not", "a", "map"]});
        assert!(serde_json::from_value::<UiNode>(json).is_err());
    }

    #[test]
    fn parse_ui_hierarchy_reports_xml_syntax_errors() {
        // Truncated markup hits quick_xml's UnexpectedEof → Err arm.
        assert!(parse_ui_hierarchy("<root").is_err());
        assert!(parse_ui_hierarchy("<root><child").is_err());
        assert!(parse_ui_hierarchy("<root a='").is_err());
    }

    #[test]
    fn parse_ui_hierarchy_keeps_raw_attr_value_when_entity_invalid() {
        // `&` not starting a valid entity makes unescape_value fail → the
        // raw attribute bytes are kept as a fallback.
        let xml = "<hierarchy><node text=\"a & b\" /></hierarchy>";
        let root = parse_ui_hierarchy(xml).unwrap();
        assert_eq!(root.children[0].get_attr("text"), Some("a & b"));
    }

    #[test]
    fn node_accessors_handle_missing_attributes() {
        let node = attr_node("node", &[]);
        assert_eq!(node.bounds(), None);
        assert_eq!(node.center(), None);
        assert_eq!(node.class(), None);
        assert_eq!(node.resource_id(), None);
        assert_eq!(node.text(), None);
    }

    #[test]
    fn find_by_resource_id_matches_and_recurses() {
        let mut root = attr_node("root", &[]);
        let mut parent = attr_node("parent", &[("resource-id", "other.id")]);
        parent
            .children
            .push(attr_node("child", &[("resource-id", "com.app:id/btn")]));
        parent.children.push(attr_node("plain", &[]));
        root.children.push(parent);
        root.children
            .push(attr_node("top", &[("resource-id", "com.app:id/btn")]));
        let matches = find_by_resource_id(&root, "com.app:id/btn");
        assert_eq!(matches.len(), 2);
        assert_eq!(matches[0].tag, "child");
        assert_eq!(matches[1].tag, "top");
        assert!(find_by_resource_id(&root, "absent.id").is_empty());
    }

    #[test]
    fn find_by_text_ignores_nodes_without_text() {
        let mut root = attr_node("root", &[]);
        root.children.push(attr_node("bare", &[]));
        root.children.push(attr_node("txt", &[("text", "needle")]));
        let matches = find_by_text(&root, "needle");
        assert_eq!(matches.len(), 1);
        assert_eq!(matches[0].tag, "txt");
    }

    #[test]
    fn find_by_xpath_unsupported_predicates_match_nothing() {
        let mut root = attr_node("root", &[]);
        root.children.push(attr_node(
            "node",
            &[("text", "x"), ("class", "android.Button")],
        ));
        // contains() without a comma → Unsupported predicate.
        assert!(find_by_xpath(&root, "//Button[contains(abc)]").is_empty());
        // Non-attribute predicate → Unsupported.
        assert!(find_by_xpath(&root, "//Button[position()=1]").is_empty());
        // Empty tag after // → compile fails → no matches.
        assert!(find_by_xpath(&root, "//[@text='x']").is_empty());
    }

    #[test]
    fn find_by_xpath_supports_double_quoted_equals() {
        let mut root = attr_node("root", &[]);
        root.children.push(attr_node(
            "node",
            &[("text", "Save"), ("class", "android.Button")],
        ));
        let matches = find_by_xpath(&root, "//Button[@text=\"Save\"]");
        assert_eq!(matches.len(), 1);
    }

    #[test]
    fn find_by_xpath_non_ascii_tag_uses_lowercase_path() {
        let mut root = attr_node("root", &[]);
        root.children
            .push(attr_node("node", &[("class", "android.widget.Bütton")]));
        root.children
            .push(attr_node("BÜTNODE", &[("class", "x.BÜTNODE")]));
        // Non-ASCII query tag exercises the to_lowercase() comparison arms.
        let matches = find_by_xpath(&root, "//bütton");
        assert_eq!(matches.len(), 1);
        assert_eq!(matches[0].class(), Some("android.widget.Bütton"));
    }
}
