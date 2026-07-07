# Publishing `android-mcp-server` to npm

This document describes how to publish the **android-mcp-server** package to the
npm registry. The package is distributed as a Node.js CLI tool that exposes the
`android-mcp-server` command (an MCP server for Android UI automation).

- **Package:** [`android-mcp-server`](https://www.npmjs.com/package/android-mcp-server)
- **Version:** 2.0.0
- **Repository:** https://github.com/marcin-uliasz/android-ui-mcp-server
- **Author:** Marcin Uliasz &lt;marcin.uliasz@gmail.com&gt;
- **License:** MIT

## Prerequisites

1. **Be logged in to npm.** If you haven't already:

   ```bash
   npm login
   ```

   You must be authenticated as the owner of the `android-mcp-server` package.

2. **Bump the version** in `package.json` if the current version has already
   been published. npm rejects re-publishing an existing version.

   ```jsonc
   {
     "version": "2.0.1" // bump as needed (patch / minor / major)
   }
   ```

   You can also use npm's version helper:

   ```bash
   npm version patch   # or: minor / major / prerelease
   ```

## Publishing

From the project root:

```bash
npm run publish:npm
```

This runs `scripts/publish-npm.mjs`, which:

1. Reads the current version from `package.json`.
2. Runs `npm run build` to ensure `dist/` (and `ui/dist/`) are up to date.
3. Runs `npm pack --dry-run` to show exactly what will be published — review
   this output before confirming.
4. Runs `npm publish --access public` to publish to the registry.

Clear `[npm-publish]` status messages are printed at each step, and common
failures (not logged in, version already exists) are reported with a helpful
hint.

### Dry run

To preview what would be published **without** actually publishing:

```bash
npm run publish:npm -- --dry-run
```

This performs the build and `npm pack --dry-run` preview, then stops. Nothing
is pushed to the registry.

## What gets published

The package contents are controlled by the `files` field in `package.json`:

```jsonc
"files": [
  "dist/**",                                   // compiled MCP server (TypeScript output)
  "ui/dist/**",                                // built admin dashboard bundle
  "electron/**",                               // Electron main process shell
  "assets/icons/android-ui-mcp-server-512.png",// app icon
  "LICENSE",
  "README.md"
]
```

Source files (`src/`, `ui/src/`), tests, config, and dev-only files are **not**
included — only the built artifacts and metadata needed to run the CLI.

## The `bin` entry

`package.json` declares a CLI entry point:

```jsonc
"bin": {
  "android-mcp-server": "dist/index.js"
}
```

After installation, users get an `android-mcp-server` command on their PATH
that launches the MCP server (`dist/index.js`).

## Installing (for end users)

Once published, users can install and run the server:

```bash
# Global install — adds the `android-mcp-server` command to PATH
npm install -g android-mcp-server
android-mcp-server

# Or run it on demand without a global install
npx android-mcp-server
```

The server speaks the Model Context Protocol over stdio, so it can be wired
directly into any MCP-compatible AI client (Claude Desktop, etc.) as a command.
