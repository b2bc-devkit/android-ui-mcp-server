//! Embedded resources — README files and tool documentation bundled
//! directly into the executable at compile time via `include_dir!` /
//! `include_str!`. This eliminates all runtime filesystem access for
//! documentation: the binary is fully self-contained.
//!
//! The `docs/tools/` directory tree (12 locales × 83 tools ≈ 996 files,
//! ~3.9 MB) and all 12 README translations (~200 KB) are embedded.

use include_dir::{Dir, include_dir};

/// Embedded `docs/tools/` directory (all locales, all tool docs).
static TOOL_DOCS: Dir<'static> = include_dir!("$CARGO_MANIFEST_DIR/../docs/tools");

/// Embedded README files keyed by locale code (`"en"`, `"pl"`, `"zh"`, …).
/// The English README is the fallback when a locale has no translation.
static README_FILES: &[(&str, &str)] = &[
    ("en", include_str!("../../README.md")),
    ("ar", include_str!("../../README.ar.md")),
    ("de", include_str!("../../README.de.md")),
    ("es", include_str!("../../README.es.md")),
    ("fr", include_str!("../../README.fr.md")),
    ("hi", include_str!("../../README.hi.md")),
    ("ja", include_str!("../../README.ja.md")),
    ("ko", include_str!("../../README.ko.md")),
    ("pl", include_str!("../../README.pl.md")),
    ("pt", include_str!("../../README.pt.md")),
    ("ru", include_str!("../../README.ru.md")),
    ("zh", include_str!("../../README.zh.md")),
];

/// English README — the guaranteed fallback. Kept as a named constant so
/// [`readme`] can return `&'static str` directly: the English translation is
/// embedded unconditionally, so a lookup can never come up empty.
const ENGLISH_README: &str = include_str!("../../README.md");

/// Return the README content for the given locale, falling back to English.
///
/// `locale` is validated by the caller (only alphanumeric + `-` allowed).
pub(crate) fn readme(locale: &str) -> &'static str {
    README_FILES
        .iter()
        .find(|(code, _)| *code == locale)
        .map_or(ENGLISH_README, |(_, content)| *content)
}

/// Return the tool documentation Markdown for the given locale and tool name.
///
/// Falls back to English (`en`) when the localized doc is unavailable.
/// Returns `None` when neither the localized nor the English doc exists.
pub(crate) fn tool_doc(locale: &str, name: &str) -> Option<&'static str> {
    let primary = TOOL_DOCS
        .get_file(format!("{locale}/{name}.md"))
        .and_then(|f| f.contents_utf8());
    primary.or_else(|| {
        TOOL_DOCS
            .get_file(format!("en/{name}.md"))
            .and_then(|f| f.contents_utf8())
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Every locale listed in [`README_FILES`] resolves to its own embedded
    /// content (the `include_str!` paths are compile-time checked, so this
    /// mainly guards against a locale being dropped from the table).
    #[test]
    fn readme_resolves_every_known_locale() {
        for (locale, _) in README_FILES {
            let content = readme(locale);
            assert!(!content.is_empty(), "{locale} README is empty");
        }
    }

    /// An unknown locale falls back to the English README rather than
    /// returning `None` — the UI always gets renderable content.
    #[test]
    fn readme_unknown_locale_falls_back_to_english() {
        assert_eq!(readme("xx"), readme("en"));
        assert_eq!(readme(""), readme("en"));
    }

    /// A localized tool doc that exists in both locales returns the
    /// requested locale's content (contents differ across translations).
    #[test]
    fn tool_doc_returns_localized_content() {
        let en = tool_doc("en", "adb_devices").expect("en doc missing");
        let pl = tool_doc("pl", "adb_devices").expect("pl doc missing");
        assert_ne!(en, pl, "locales should embed distinct translations");
    }

    /// When the localized doc is absent but the English one exists, the
    /// lookup falls back to English instead of failing.
    #[test]
    fn tool_doc_falls_back_to_english() {
        // `adb_devices` exists for every locale; use a locale/tool pair that
        // is guaranteed missing by probing a bogus locale first — the
        // fallback must kick in and return the English doc.
        let fallback = tool_doc("zz", "adb_devices").expect("en fallback missing");
        assert_eq!(fallback, tool_doc("en", "adb_devices").unwrap());
    }

    /// A tool name with no doc in any locale returns `None`.
    #[test]
    fn tool_doc_missing_returns_none() {
        assert!(tool_doc("en", "no_such_tool_zzz").is_none());
        assert!(tool_doc("en", "").is_none());
    }

    /// Every registered tool has an embedded English doc. The lookup keys on
    /// the exact tool name, so a doc file whose name deviates from the
    /// registry name (e.g. a stale camelCase `adb_broadcastIntent.md` vs the
    /// snake_case tool `adb_broadcast_intent`) is dead weight that the UI can
    /// never render — this test is the guard against that regression.
    #[test]
    fn every_registered_tool_has_an_embedded_doc() {
        let registry = mcp_server::tools::registry::ToolRegistry::new();
        let definitions = registry.list_definitions();
        let missing: Vec<&str> = definitions
            .iter()
            .map(|d| d.name.as_str())
            .filter(|name| tool_doc("en", name).is_none())
            .collect();
        assert!(
            missing.is_empty(),
            "tools without embedded docs: {missing:?}"
        );
    }

    /// Extract parameter names from the generated parameter table delimited
    /// by `TOOL_PARAMETERS` markers. The docs generator owns the exact table
    /// layout; this parser intentionally checks only the contract that matters
    /// to readers — which parameter names are documented.
    fn generated_parameter_names(doc: &str) -> Vec<String> {
        const START: &str = "<!-- TOOL_PARAMETERS_START -->";
        const END: &str = "<!-- TOOL_PARAMETERS_END -->";
        let start = doc.find(START).expect("generated parameter block missing");
        let end = doc[start..]
            .find(END)
            .map(|offset| start + offset)
            .expect("generated parameter block not terminated");
        doc[start..end]
            .lines()
            .filter(|line| line.starts_with('|'))
            .filter(|line| !line.chars().all(|c| matches!(c, '|' | '-' | ':' | ' ')))
            .filter_map(|line| line.split('|').nth(1).map(str::trim))
            .filter(|name| *name != "Parameter")
            .map(ToOwned::to_owned)
            .collect()
    }

    /// The generated English parameter tables must expose exactly the same
    /// top-level parameter names as the live MCP `input_schema()` values.
    /// This catches both directions of documentation drift: rows for removed
    /// parameters and missing rows for newly added parameters.
    #[test]
    fn english_parameter_tables_match_registered_schemas() {
        let registry = mcp_server::tools::registry::ToolRegistry::new();
        let mut mismatches = Vec::new();
        for definition in registry.list_definitions() {
            let doc = tool_doc("en", &definition.name)
                .expect("registered tool should have an embedded English doc");
            let mut expected: Vec<String> = definition
                .input_schema
                .get("properties")
                .and_then(serde_json::Value::as_object)
                .map_or_else(Vec::new, |properties| properties.keys().cloned().collect());
            expected.sort_unstable();
            let mut actual = generated_parameter_names(doc);
            actual.sort_unstable();
            if actual != expected {
                mismatches.push(format!(
                    "{}: documented {actual:?}, schema {expected:?}",
                    definition.name
                ));
            }
        }
        assert!(
            mismatches.is_empty(),
            "parameter documentation/schema mismatches:\n{}",
            mismatches.join("\n")
        );
    }
    /// Collect the parsed JSON objects of every fenced ```json block inside
    /// the English `## Examples` section. Blocks in other sections (response
    /// shapes, nested action formats) are not tool invocations and are
    /// deliberately skipped.
    fn english_example_inputs(doc: &str) -> Vec<serde_json::Map<String, serde_json::Value>> {
        let mut inputs = Vec::new();
        let mut in_examples = false;
        let mut fence: Option<String> = None;
        for line in doc.lines() {
            if let Some(heading) = line.strip_prefix("## ") {
                in_examples = heading.trim() == "Examples";
                continue;
            }
            if !in_examples {
                continue;
            }
            match (&mut fence, line.trim()) {
                (Some(block), "```") => {
                    let parsed: serde_json::Value =
                        serde_json::from_str(block).expect("example block is not valid JSON");
                    let object = parsed
                        .as_object()
                        .expect("example block must be a JSON object")
                        .clone();
                    inputs.push(object);
                    fence = None;
                }
                (Some(block), _) => {
                    block.push_str(line);
                    block.push('\n');
                }
                (None, "```json") => fence = Some(String::new()),
                (None, _) => {}
            }
        }
        inputs
    }

    /// Every JSON example in the English docs must be a valid invocation of
    /// the tool it documents: only top-level keys declared in `input_schema()`
    /// and every required key present. Examples are the part of the docs that
    /// agents and humans copy verbatim, so drift here is worse than in prose.
    #[test]
    fn english_examples_are_valid_schema_inputs() {
        let registry = mcp_server::tools::registry::ToolRegistry::new();
        let mut violations = Vec::new();
        for definition in registry.list_definitions() {
            let doc = tool_doc("en", &definition.name)
                .expect("registered tool should have an embedded English doc");
            let schema = &definition.input_schema;
            let properties = schema
                .get("properties")
                .and_then(serde_json::Value::as_object)
                .cloned()
                .unwrap_or_default();
            let required: Vec<&str> = schema
                .get("required")
                .and_then(serde_json::Value::as_array)
                .map(|values| {
                    values
                        .iter()
                        .filter_map(serde_json::Value::as_str)
                        .collect()
                })
                .unwrap_or_default();
            for (index, example) in english_example_inputs(doc).iter().enumerate() {
                for key in example.keys().filter(|key| !properties.contains_key(*key)) {
                    violations.push(format!(
                        "{} example #{}: unknown parameter `{key}`",
                        definition.name,
                        index + 1
                    ));
                }
                for key in required.iter().filter(|key| !example.contains_key(**key)) {
                    violations.push(format!(
                        "{} example #{}: missing required parameter `{key}`",
                        definition.name,
                        index + 1
                    ));
                }
            }
        }
        assert!(
            violations.is_empty(),
            "example/schema violations:\n{}",
            violations.join("\n")
        );
    }
}
