# Contributing to Android UI MCP Server

Thank you for your interest in contributing! This guide covers setup, code
style, and the pull request process.

## Prerequisites

- **Rust toolchain** — `rustup` with `stable-x86_64-pc-windows-msvc` target
- **Node.js 20+** — for the React frontend (UI) and build scripts
- **Visual Studio 2026 Build Tools** — C++ build tools workload (MSVC v145)
  - VS 2022 Build Tools (MSVC v143) also works as a fallback
- **Android SDK** — with `cmdline-tools/latest`, `platform-tools`, and `emulator`
  (set `ANDROID_HOME` env var)
- **Java 17+** — required by Android emulator tools (set `JAVA_HOME` env var)

## Project structure

See [AGENTS.md](AGENTS.md) for the full architecture overview. Key points:

- **100% Rust backend** — `crates/mcp-server/` (MCP server) + `crates/mcp-common/` (shared)
- **TypeScript frontend only** — `ui/src/` (React admin dashboard)
- **Tauri desktop app** — `src-tauri/` (dashboard shell)
- **Custom installer** — `installer/` (Tauri-based Windows installer)

## Development setup

```bash
# Clone and install dependencies
git clone https://github.com/marcin-uliasz/android-ui-mcp-server.git
cd android-ui-mcp-server
npm install

# Build everything (UI + lint + security scan)
npm run build

# Run the MCP server (Rust binary)
npm start

# Run the frontend dev server (hot reload)
npm run dev:ui

# Run the Tauri desktop app
npm run dist:tauri:fast
```

## Code style

### Rust

- Follow `cargo clippy` with `-D warnings` (enforced in CI)
- One struct per file for MCP tools (file name = tool name in snake_case)
- Use `axum` patterns for HTTP handlers
- Avoid `unwrap()`/`expect()` in production code — use proper error handling
- No `TODO`/`FIXME`/`HACK` comments — create an issue instead

### TypeScript (frontend only)

- Follow Biome linter: `npm run biome:check`
- Use React hooks pattern (one file per concern in `ui/src/hooks/`)
- Use Ant Design components
- Use `camelCase` for variables, `PascalCase` for components/types

### Commit conventions

- Use clear, descriptive commit messages
- Prefix with type: `feat:`, `fix:`, `docs:`, `refactor:`, `test:`, `chore:`
- Reference issues: `fix: resolve WiFi pairing race (#123)`

## Pull request process

1. **Create a branch** from `main`: `git checkout -b feat/my-feature`
2. **Write code** following the style guide above
3. **Verify locally**:
   ```bash
   npm run build          # UI + lint + security scan
   cargo check -p mcp-server
   cargo clippy -p mcp-server -- -D warnings
   ```
4. **Test manually** — run the server and verify your change works in the UI
5. **Create a PR** with a clear description of what and why

### PR checklist

- [ ] `npm run build` passes (UI + biome:check + trivy:scan)
- [ ] `cargo clippy -p mcp-server -- -D warnings` passes
- [ ] No new `unwrap()`/`expect()` in production code
- [ ] No new `TODO`/`FIXME` comments
- [ ] Documentation updated (README, AGENTS.md, CHANGELOG.md if user-facing)
- [ ] Commit messages follow conventions

## Testing

Currently the project has limited automated tests. When adding new features:

- **Rust**: Add `#[cfg(test)]` modules with unit tests for pure logic functions
- **Frontend**: Add React Testing Library tests for key components
- **Manual**: Test the feature in the running app (both Tauri and browser)

See [TODO.md](TODO.md) for the test coverage roadmap.

## Release process

1. Update version in `package.json`, `src-tauri/tauri.conf.json`,
   `installer/src-tauri/tauri.conf.json`
2. Update `CHANGELOG.md`
3. Update Scoop/Winget manifests (`public/scoop/`, `public/winget/`)
4. Tag the release: `git tag v3.x.0`
5. CI builds the installer and uploads as an artifact
6. Create a GitHub Release and attach the installer

## Questions?

- Open an issue on [GitHub](https://github.com/marcin-uliasz/android-ui-mcp-server/issues)
- See [AGENTS.md](AGENTS.md) for detailed architecture docs
- See [TODO.md](TODO.md) for known issues and roadmap
