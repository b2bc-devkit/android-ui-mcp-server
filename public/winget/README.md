# Publishing `Android UI MCP Server` to WinGet

This document describes how to publish the **Android UI MCP Server** desktop app
to [WinGet](https://learn.microsoft.com/windows/package-manager/winget/), the
Windows Package Manager. The app is an Electron desktop app packaged with
`@electron/packager`; the Windows installer is a Tauri-based `.exe` produced by
`npm run dist:tauri:offline` (output in `release/`).

- **Package identifier:** `marcinuliasz.AndroidMCPServer`
- **Version:** 2.0.0
- **Repository:** https://github.com/marcin-uliasz/android-ui-mcp-server
- **Author / Publisher:** Marcin Uliasz &lt;marcin.uliasz@gmail.com&gt;
- **License:** MIT

## Installing (for end users)

Once the manifests have been merged into the winget-pkgs repository, Windows
users can install the app with a single command:

```powershell
winget install marcinuliasz.AndroidMCPServer
```

Other useful commands:

```powershell
winget search marcinuliasz            # find the package
winget show marcinuliasz.AndroidMCPServer   # show package details
winget upgrade marcinuliasz.AndroidMCPServer  # upgrade to the latest version
winget uninstall marcinuliasz.AndroidMCPServer  # remove the app
```

## Prerequisites

1. **Build the Windows installer.** From the project root:

   ```bash
   npm run dist:tauri:offline
   ```

   This produces a Tauri installer in `release/`, e.g.
   `Android-UI-MCP-Server-Setup-2.0.0.exe`.

2. **Create a GitHub release** tagged `v<version>` (e.g. `v2.0.0`) and upload the
   installer as a release asset. The release URL pattern is:

   ```
   https://github.com/marcin-uliasz/android-ui-mcp-server/releases/download/v2.0.0/Android-UI-MCP-Server-Setup-2.0.0.exe
   ```

   > When uploading, rename the file to use dashes (`Android-UI-MCP-Server-Setup-2.0.0.exe`)
   > so the download URL has no spaces.

3. **Bump the version** in `package.json` if needed — the publish script reads
   the version from there and updates all manifests to match.

## Publishing

From the project root:

```bash
npm run publish:winget
```

This runs `scripts/publishWinget.mjs`, which:

1. Reads the current version from `package.json`.
2. Reads the installer manifest from
   `public/winget/marcinuliasz.AndroidMCPServer.installer.yaml`.
3. Downloads the installer from the GitHub release (or finds it locally in
   `release/` if a matching file is present).
4. Computes the SHA-256 hash of the installer.
5. Updates all three manifest files with the correct version and hash.
6. Prints instructions on how to submit the manifests to the
   [winget-pkgs](https://github.com/microsoft/winget-pkgs) repository.

Clear `[winget-publish]` status messages are printed at each step.

### Dry run

To preview what would be done **without** modifying any files:

```bash
npm run publish:winget -- --dry-run
```

This computes the hash and shows the manifest changes that would be applied,
then stops. No files are written.

## Submitting to winget-pkgs

WinGet manifests are not hosted in this repository — they live in the
community-maintained [microsoft/winget-pkgs](https://github.com/microsoft/winget-pkgs)
repository. After running the publish script, submit the generated manifests via
a pull request:

1. **Fork** https://github.com/microsoft/winget-pkgs on GitHub.

2. **Copy the manifest files** into the correct path inside your fork. The
   directory structure is based on the package identifier, using the first
   letter of the publisher name and the publisher/package name segments:

   ```
   manifests/m/marcinuliasz/AndroidMCPServer/2.0.0/
   ├── marcinuliasz.AndroidMCPServer.yaml
   ├── marcinuliasz.AndroidMCPServer.installer.yaml
   └── marcinuliasz.AndroidMCPServer.locale.en-US.yaml
   ```

   Copy the three files from `public/winget/` into that directory.

3. **Create a pull request** against `microsoft/winget-pkgs` with a title like:

   ```
   Add marcinuliasz.AndroidMCPServer version 2.0.0
   ```

   The winget-pkgs maintainers will review and merge it. Once merged, the
   package becomes available via `winget install` (usually within a few hours,
   after the index is updated).

> For new packages, the first submission also requires adding the publisher to
> the `manifests/m/marcinuliasz/` directory. The winget-pkgs bot
> ([`winget-pkgs-automationbot`](https://github.com/winget-pkgs-automationbot))
> and maintainers will guide you through the review.

## Manifest structure

WinGet uses a multi-file manifest format (ManifestVersion 1.6.0). Three files
make up this package:

| File | ManifestType | Purpose |
| --- | --- | --- |
| `marcinuliasz.AndroidMCPServer.yaml` | `merged` | Combined package metadata (identifier, version, publisher, license, description, tags) |
| `marcinuliasz.AndroidMCPServer.installer.yaml` | `installer` | Installer details (type, architecture, download URL, SHA-256 hash, install switches) |
| `marcinuliasz.AndroidMCPServer.locale.en-US.yaml` | `locale` | English (US) locale metadata (publisher URLs, support URL, package name, description, tags) |

The `merged` manifest is a convenience format that combines the default locale
and version metadata into a single file. The `installer` manifest is the one the
publish script updates with the real SHA-256 hash (replacing the `AUTO`
placeholder) and the correct version number.
