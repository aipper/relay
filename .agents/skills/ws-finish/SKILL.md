---
name: ws-finish
description: "Land a change: verify gates on the final tree, merge, push, observe CI, and close the Change. Use when implementation, verification, and review are complete and the branch is ready to merge."
---

# ws-finish

Landing is a sequence with no skips. Every step either passes or stops the
landing.

## Pre-merge checklist

1. Working tree clean, all task work committed on `change/<change-id>`:

   ```bash
   git status --short
   git log --oneline main..HEAD
   ```

2. Gates green on the final tree:

   ```bash
   npm run verify
   aiws validate
   ```

3. Review evidence present:
   - general review for low/medium risk
   - `review/spec-review-*.md` + `review/quality-review-*.md` for high risk
4. Evidence obligation met for the change: `proposal.md`, `tasks.md`,
   `evidence/`, `review/`, `handoff-evidence.md`.
5. Canonical tasks completed:

   ```bash
   aiws task list <change-id>
   ```

6. Merge, push, and release are authorized. Merging to the shared branch,
   pushing, tagging, and publishing are **not** standing rights: each needs an
   explicit authorization for that instance.

## Landing sequence

```bash
git checkout main
git merge --no-ff change/<change-id> -m "merge change/<change-id>: <summary>"
npm run verify                         # re-verify on the merged tree
git push origin main
```

- Observe CI after the push. A red CI is a landing blocker, not a follow-up
  item; if CI infrastructure itself is broken, record it as a known unclosed
  gate with evidence.
- Re-verify on the merged tree; a merge can change behavior even without
  conflicts.

## Memory bank

Sink the change's durable decisions into the bank before closing: one
`decision/<topic>/<file>.md` entry per decision (context, decision,
consequences, source change id) and a refreshed `progress.md`. `aiws memory
record` is the write entry while the change is still `active`, but it can only
write `status: candidate`; promotion to `accepted` stays a hand edit plus git
review. Then refresh the hot layer with `aiws memory digest --write`. Keep
`npm run check:memory` green (it runs inside `npm run verify`): a `candidate`
entry whose bound change is `completed` is a violation, so promote or discard it
before advancing the Change.

## Closing the Change

```bash
aiws change advance <change-id> --to completed --expected-revision <n>
```

- Close only after the merge is verified. Closing is a Coordinator write.
- The Change's canonical record is the source of truth; `tasks.md` is the
  human projection.

## Release boundary

Tagging and publishing need their own explicit authorization and their own
evidence (dry-run first, then the real run). Version bumps are a separate
decision; never publish as a side effect of landing.

## Rollback

State the rollback before merging:

- revert commit (preferred): `git revert <merge-sha>`
- patch release for a published artifact
- never rewrite shared history, never force-push a shared branch

## Completion

- Merged, pushed, CI observed (green or documented infrastructure failure),
  merged tree re-verified, Change `completed`, rollback path stated in the
  handoff evidence.
