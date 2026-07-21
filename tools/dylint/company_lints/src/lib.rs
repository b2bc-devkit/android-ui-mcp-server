#![feature(rustc_private)]

extern crate rustc_hir;

use rustc_hir::{Item, ItemKind};
use rustc_lint::{LateContext, LateLintPass};

dylint_linting::declare_late_lint! {
    /// ### What it does
    ///
    /// Rejects public APIs whose names start with `internal_`.
    ///
    /// ### Why is this bad?
    ///
    /// An `internal_` prefix promises an implementation detail while a public
    /// item makes that detail part of the crate's supported API surface.
    ///
    /// ### Example
    ///
    /// ```rust
    /// pub fn internal_parse_response() {}
    /// ```
    ///
    /// Use instead:
    ///
    /// ```rust
    /// pub(crate) fn internal_parse_response() {}
    /// ```
    pub COMPANY_NO_INTERNAL_PUBLIC_API,
    Deny,
    "public APIs must not use the internal_ prefix"
}

impl<'tcx> LateLintPass<'tcx> for CompanyNoInternalPublicApi {
    fn check_item(&mut self, cx: &LateContext<'tcx>, item: &'tcx Item<'tcx>) {
        let def_id = item.owner_id.def_id;
        let is_internal_function = matches!(item.kind, ItemKind::Fn { .. })
            && cx
                .tcx
                .opt_item_ident(def_id)
                .is_some_and(|ident| ident.name.as_str().starts_with("internal_"));

        if is_internal_function && cx.tcx.visibility(def_id).is_public() {
            cx.tcx
                .dcx()
                .span_err(item.span, "public APIs must not use the internal_ prefix");
        }
    }
}

#[test]
fn ui() {
    dylint_testing::ui_test(env!("CARGO_PKG_NAME"), "ui");
}
