---
name: push
description: Rebase onto origin/main, commit staged/unstaged changes with the repo's commit convention (plain label message, author Marcin Uliasz, no co-authors), and push.
argument-hint: "[commit message]"
---

# Push

Commit the current changes and push them to `origin/main` using this repo's
commit convention.

## Commit convention

- Message: a **plain descriptive label in English** — a single sentence
  describing the change (e.g. `Refactor UI to IntelliJ New UI docked layout
  with shared primitives and full e2e coverage`). The title and any body text
  must always be written in English regardless of the conversation language —
  never commit Polish or other non-English messages. No conventional-commit
  prefix (`feat:`/`fix:` are fine when they match history, but a plain
  sentence is the default), no body unless needed, **no `Generated with` /
  `Co-Authored-By` trailers**.
- Author: **Marcin Uliasz** — set explicitly with
  `git -c user.name="Marcin Uliasz" commit ...` (do not change repo/global
  git config).
- If a commit message argument is provided, use it; otherwise derive a
  concise label from `git diff --cached --stat` / `git diff` content.

## Steps

```bash
# 1. Review what will be committed
git status
git diff --cached --stat   # staged changes
git diff --stat            # unstaged changes

# 2. Stage everything intended for the commit
git add -A                 # or add specific paths

# 3. Rebase onto the latest remote BEFORE committing, so conflicts are
#    resolved on a clean tree
git fetch origin
git pull --rebase origin main
#    → if conflicts: resolve them, `git add` the files, `git rebase --continue`

# 4. Commit with the convention above
git -c user.name="Marcin Uliasz" commit -m "<label message>"

# 5. Push
git push origin main
```

## Notes

- Always `pull --rebase` **before** committing local work — the rebase then
  replays nothing or just the fresh commit, keeping history linear.
- If the push is rejected afterwards (remote moved again), run
  `git pull --rebase origin main` once more and retry the push.
- Never push with `--force` unless the user explicitly asks.
- Do not create the commit if there is nothing to commit.
