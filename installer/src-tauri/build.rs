fn main() {
    #[cfg(windows)]
    {
        // tauri-build embeds the comctl32-v6 app manifest only into bin
        // targets. The lib unit-test binary links rfd's TaskDialogIndirect
        // import which requires Common-Controls v6 — without the manifest the
        // loader fails with STATUS_ENTRYPOINT_NOT_FOUND before main runs.
        // Disable tauri-build's bins-only manifest and embed an identical
        // one for every linker target (bins, lib test harness, cdylib) so
        // each binary carries exactly one RT_MANIFEST resource.
        tauri_build::try_build(
            tauri_build::Attributes::default()
                .windows_attributes(tauri_build::WindowsAttributes::new_without_app_manifest()),
        )
        .expect("tauri build failed");
        embed_resource::compile_for_everything("test-manifest.rc", embed_resource::NONE)
            .manifest_required()
            .expect("failed to compile test manifest resource");
    }
    #[cfg(not(windows))]
    {
        tauri_build::build();
    }
}
