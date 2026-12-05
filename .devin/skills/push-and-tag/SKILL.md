---
name: push-and-tag
description: Run the /push flow to main, then tag the current version as an annotated release tag and push it so the release pipeline (release.yml on v* tags) starts.
argument-hint: "[commit message]"
---

# Push and tag

Push the current work to `origin/main` exactly like the `/push` skill does,
then create and push the release tag for the version currently declared in the
repo so the release pipeline builds and publishes the artifacts.

## Steps

### 1. Push to main

Follow the `/push` skill (.devin/skills/push/SKILL.md) verbatim:

```bash
git status
git diff --cached --stat
git diff --stat
git add -A
git fetch origin
git pull --rebase origin main
git -c user.name="Marcin Uliasz" commit -m "<label message>"
git push origin main
```

If there is nothing to commit, do **not** create an empty commit — but still
continue with the tagging below, because "everything is already on main, just
release it" is the primary use case of this skill. If local `main` is behind
or diverged, `git pull --rebase origin main` first so the tag lands on the
true remote head.

### 2. Resolve the release version

```bash
node -p "require('./package.json').version"
```

Verify it matches the workspace version in `Cargo.toml` (`version = "x.y.z"`
under `[workspace.package]`). If they disagree, stop and report — never tag a
mismatched tree.

### 3. Guard against re-tagging

```bash
git tag -l "v<version>"
git ls-remote --tags origin "v<version>"
```

If the tag exists locally or on the remote, **stop**. Report that this version
is already released and that releasing requires a deliberate version bump
first (`package.json`, `Cargo.toml` workspace version, `CHANGELOG.md` — see
how earlier release commits did it). Never delete, move or re-create an
existing tag.

### 4. Tag and push

Annotated tag, matching the existing convention (e.g. `v3.2.2` carries the
message `Release v3.2.2`):

```bash
git -c user.name="Marcin Uliasz" tag -a "v<version>" -m "Release v<version>"
git push origin "v<version>"
```

Tag the commit that is now the head of `origin/main` — if local `HEAD` is not
at that commit, check out / rebase first or tag the remote head explicitly.

## Notes

- Pushing the tag triggers `.github/workflows/release.yml` (`v*` tags), which
  builds the Windows zip + Scoop manifest and the macOS tarball + Homebrew
  formula and publishes them through the `b2bc-devkit-release` GitHub App.
- After pushing, confirm the release run started:
  `gh run list --workflow release.yml --limit 1` and report the URL.
- Never push tags with `--force`.
- If the release run fails, do not delete the tag to retry silently — report
  the failure first; re-releasing a published version corrupts user update
  expectations.
