---
name: ws-handoff
description: Write a session handoff so the next session can continue without re-deriving context. Use when the session ends mid-flight, when work pauses across days, or after landing a change.
---

# ws-handoff

A handoff is a projection for humans: short, factual, and anchored to
artifacts. Write it to `.aiws/changes/<change-id>/handoff-evidence.md`.

## Template

```markdown
# Handoff Evidence - <change-id>

## One line
<what changed and why, in one sentence>

## State chain
<requirement -> change -> tasks -> runs -> review -> landing, with revisions>

## Evidence anchors
| Phase | Artifact |
|---|---|
| Design | evidence/T01-*.md |
| Implementation | evidence/T02-*.md |
| Verify | evidence/T03-*.md |
| Review | review/spec-review-*.md, review/quality-review-*.md |
| Landing | evidence/T05-*.md, commit <sha> |

## Behavior delta
- New: <commands/artifacts/behaviors>
- Changed: <what changed in existing behavior>
- Unchanged: <explicitly preserved contracts>

## Residual
<known risks, accepted tradeoffs, unclosed gates, pending authorizations>

## Rollback
<exact command and scope>
```

## Rules

- Facts only. No plans, no optimism, no "should work".
- Reference artifacts by path and, where useful, hash.
- Include what is **not** done: unmerged branches, unpublished versions,
  pending authorizations, skipped tests.
- Include the next action for a fresh session: the exact command to resume
  from.
- Do not duplicate canonical state; link to it.

## When to write

- A session ends with work in flight
- Before a long pause
- After landing, as the closing artifact of the change
- At a goal candidate boundary, to pin the next session's task (`Mode: session-boundary`)
- Before handing to a different operator

## Handoff modes

A handoff has three modes, selected by a `Mode:` line directly under the title:

- `Mode: closeout` (default when the line is absent) — the change landed or is
  parked; the six sections below describe the final state.
- `Mode: mid-flight` — the session is ending with work in flight; the file must
  additionally carry a `## Resume` section.
- `Mode: session-boundary` — this candidate is finished (landed or explicitly
  stopped) and the next session's task is pinned on this change; the file must
  carry a `## Resume` section describing that plan. Pinning that task is a
  four-step move (`aiws change create` → `aiws goal link` →
  `aiws goal candidate-advance --to open` → write this handoff), and
  `npm run check:handoff` reds when an unfinished change carries no resumable
  handoff (R2a) or when queued/open candidates remain after every linked change
  completed (R2b).

```markdown
Mode: mid-flight

## Resume
- next command: `aiws goal driver-prompt <goal-id>` (then execute the reported next action)
- in flight: task t02-implementation (running, revision 2); change <change-id> (active, revision 2)
- uncommitted: packages/aiws/src/cli.ts, packages/aiws/skills/ws-goal/SKILL.md
- blocked on: authorization | user input | gate failure | none
- already verified: `npm run verify` exit 0 at <date> (repo <commit>); <what was NOT verified>
```

```markdown
Mode: session-boundary

## Resume
- first action: read proposal.md / tasks.md, then `aiws change advance <change-id> --to active`
- next command: `aiws goal driver-prompt <goal-id>` (then execute the reported next action)
- plan: .aiws/changes/<change-id>/proposal.md, .aiws/changes/<change-id>/tasks.md
- carry over: <what the previous session settled, and what it did not>
- blocked on: authorization | user input | gate failure | none
```

Write or refresh it before the session ends, before switching candidates, and
before a long pause. `aiws goal show` / `aiws goal driver-prompt` report the
handoff path, mode and sha256 in their `resume` block; a `Mode: mid-flight` or
`Mode: session-boundary` handoff without a `## Resume` section is not usable by
the next session.

## Memory bank

Before finishing the handoff, sink anything durable into the bank:

- add a `decision/<topic>/<file>.md` entry for each decision made this session;
- refresh `progress.md` (done / in flight / pending authorizations / residue).

Files only — there is no write command — and `npm run check:memory` must stay
green.

## Completion

- A fresh session can resume from the handoff alone: it knows where the work
  is, what is verified, what remains, and how to roll back.
