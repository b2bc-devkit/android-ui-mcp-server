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
}
