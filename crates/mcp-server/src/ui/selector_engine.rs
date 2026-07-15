//! Selector engine — XPath and attribute-based element selection.
//!
//! Replaces `src/ui/selectorEngine.ts`. All XPath queries use
//! `find_by_xpath` from `xml_parser` directly (tag/attribute matching).
//! Full XPath support via sxd-xpath can be added later if needed.
