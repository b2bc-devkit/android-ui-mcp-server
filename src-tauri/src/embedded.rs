//! Embedded resources — README files and tool documentation bundled
//! directly into the executable at compile time via `include_dir!` /
//! `include_str!`. This eliminates all runtime filesystem access for
//! documentation: the binary is fully self-contained.
//!
//! The `docs/tools/` directory tree (12 locales × 82 tools ≈ 984 files,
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

/// Return the README content for the given locale, falling back to English.
///
/// `locale` is validated by the caller (only alphanumeric + `-` allowed).
pub(crate) fn readme(locale: &str) -> Option<&'static str> {
    README_FILES
        .iter()
        .find(|(code, _)| *code == locale)
        .map(|(_, content)| *content)
        .or_else(|| {
            README_FILES
                .iter()
                .find(|(code, _)| *code == "en")
                .map(|(_, c)| *c)
        })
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
