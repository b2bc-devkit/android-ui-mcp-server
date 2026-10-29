---
name: update-all-libs
description: Update Rust toolchain, Tauri, all Cargo dependencies, and all package.json dependencies to their latest versions, then verify the build passes.
argument-hint: "[--skip-rust-toolchain] [--skip-cargo] [--skip-npm]"
---

# Update All Libraries

Update **everything** in this repo to the latest versions, then verify the build still passes.

## Steps

### 1. Rust toolchain

```bash
rustup update stable
rustc --version   # confirm new version
```

If `--skip-rust-toolchain` is passed, skip this step.

### 2. Cargo dependencies (workspace + Tauri + installer)

Run `cargo update` for **every** Cargo.lock in the repo. This repo has three independent lock files:

```bash
cargo update                                # workspace root (crates/* + src-tauri)
cargo update --manifest-path installer/src-tauri/Cargo.toml
```

After updating, check for any crates that jumped a **major** version (semver-incompatible). For each major-version bump:

1. Check the crate's CHANGELOG / release notes for breaking changes.
2. If breaking changes affect this codebase, fix the compile errors.
3. If a crate is pinned in `Cargo.toml` with a single major version (e.g. `tauri = "2"`), `cargo update` will only pull the latest **within that major**. To move to a new major, edit `Cargo.toml` first, then `cargo update -p <crate>`.

Special attention for this repo:
- **Tauri** (`tauri`, `tauri-build`, `tauri-plugin-single-instance`, `tauri-plugin-notification`) — check for breaking changes in the Tauri 2.x line.
- `adb_client`, `image`, `imageproc`, `quick-xml`, `reqwest`, `tokio-tungstenite` — commonly have breaking changes.
- `windows` crate (Windows-only) — feature flags change between majors.

If `--skip-cargo` is passed, skip this step.

### 3. package.json dependencies (npm)

```bash
npm outdated
npx npm-check-updates -u        # bumps package.json versions to latest
npm install                     # install the new versions, update package-lock.json
```

Then check the `installer/package.json` if it exists:

```bash
cd installer && npm outdated && npx npm-check-updates -u && npm install && cd ..
```

Special attention for this repo:
- **React 19** + **Ant Design 6** — major API surfaces; check for deprecation warnings in vite build.
- **Vite 8** — plugin compatibility (`@vitejs/plugin-react`, `vite-plugin-circular-dependency`).
- **TypeScript 7** — may surface new type errors.
- **oxlint** — rule names / plugin APIs can change between minors.

If `--skip-npm` is passed, skip this step.

### 4. Verify

After all updates, run the full verification gate from a clean cache:

```bash
npm run clean
npm run verify
```

This runs all 13 gates: `lint:check`, `build:ui`, `cargo:fmt`, `cargo:clippy`, `cargo:deny`, `cargo:machete`, `trivy:scan`, `test:unit`, `test:scripts`, `build:rust`, `build:tauri`, `build:installer`, `readme-nav`.

If any gate fails:
1. Read the error output carefully.
2. For type errors → fix the calling code.
3. For lint errors → fix or update `.oxlintrc.json` if a rule was renamed/removed.
4. For clippy errors → fix or add `#[allow(...)]` only if the new lint is a false positive.
5. For cargo:deny advisories → update the affected crate or add an exception to `deny.toml` (only if no fixed version exists).
6. Re-run `npm run verify` until all gates pass.

### 5. Commit

Commit all changes with a descriptive message listing the major version bumps.

## Notes

- Always run `npm run clean` before `npm run verify` to bypass Wireit's content-hash cache.
- If `cargo update` produces a semver-incompatible change that breaks the build and cannot be quickly fixed, **pin** the crate to its previous version in `Cargo.toml` and note it in the commit message.
- Do NOT update `rust-version` in `Cargo.toml` unless the new Rust toolchain requires it (i.e. a dependency now needs a higher MSRV).
- The `installer/src-tauri` is a separate Cargo workspace — update it independently.
