# Scoop manifest — Android UI MCP Server

This directory contains the [Scoop](https://scoop.sh) manifest for installing
the **Android UI MCP Server** desktop app on Windows via Scoop.

## What is Scoop?

Scoop is a command-line installer for Windows. It lets users install apps from
"scoop buckets" (Git repositories containing JSON manifests) with a single
command, and keeps them up to date.

## Install

Users install the app with:

```sh
scoop bucket add marcin-uliasz https://github.com/marcin-uliasz/scoop-bucket
scoop install android-mcp-server
```

To update later:

```sh
scoop update android-mcp-server
```

## Publish a new version

From the project root, after building the Windows installer and creating a
GitHub release tagged `v<version>` (with the NSIS installer uploaded as a
release asset):

```sh
npm run publish:scoop
```

This runs `scripts/publish-scoop.mjs`, which:

1. Reads the current version from `package.json`.
2. Locates the NSIS installer — either locally in `release/` or by downloading
   it from the matching GitHub release.
3. Computes the SHA256 hash of the installer.
4. Updates `public/scoop/android-mcp-server.json` with the correct `version`,
   `url`, and `hash`.
5. Prints instructions for submitting the manifest to the Scoop bucket repo.

Use `--dry-run` to preview without modifying files:

```sh
node scripts/publish-scoop.mjs --dry-run
```

## Prerequisites

- A GitHub release tagged `v<version>` must exist.
- The NSIS installer (produced by `npm run dist:win`, e.g.
  `Android-UI-MCP-Server-Setup-2.0.0.exe`) must be uploaded as a release asset.
- A Scoop bucket repository (e.g. `marcin-uliasz/scoop-bucket`) where the
  manifest is published.

## Auto-update

The manifest uses Scoop's `checkver` and `autoupdate` fields so it stays in
sync with new GitHub releases automatically:

- `checkver: "github"` — Scoop detects the latest version from GitHub releases.
- `autoupdate.url` — when a new version is detected, Scoop fills in the
  download URL using the `$version` placeholder:

  ```
  https://github.com/marcin-uliasz/android-ui-mcp-server/releases/download/v$version/Android-UI-MCP-Server-Setup-$version.exe
  ```

The `hash` field is recomputed by Scoop when `autoupdate` runs, so the
placeholder hash written by the publish script is replaced with the real
SHA256 of the downloaded installer.

## Scoop bucket

The manifest lives in a dedicated Scoop bucket repository. To add it:

```sh
scoop bucket add marcin-uliasz https://github.com/marcin-uliasz/scoop-bucket
```

After publishing an updated manifest (see "Publish a new version" above), users
running `scoop update` will pick up the new version automatically.
