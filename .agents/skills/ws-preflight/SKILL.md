---
name: ws-preflight
description: Run the AIWS session start checklist before touching code. Use at the first command of a session, after a workspace move, or when the environment looks inconsistent.
---

# ws-preflight

Verify the environment and the workspace truth before any work starts. Preflight
is read-only except for projecting bundled skills.

## Checklist

1. **Environment probe**

   ```bash
   git rev-parse --show-toplevel
   git branch --show-current
   git status --short
   node --version
   aiws --version
   ```

2. **Canonical state**

   ```bash
   aiws status
   aiws validate
   ```

   - `issues` must be empty. Warnings may include pre-existing Run warnings;
     report them, do not hide them.
   - `corePresent: false` on a fresh workspace is expected until the first
     Change exists.

3. **Skill projection**

   ```bash
   ls .agents/skills 2>/dev/null | wc -l
   aiws init --dry-run   # only when .agents/skills is missing or stale
   ```

   `aiws init` installs/refreshes bundled skills; `aiws update` also prunes
   managed skills this version no longer ships. Both write only
   `.agents/skills/**` and never touch user-authored skills.

4. **Change binding**

   - Implementation work must sit on a `change/<change-id>` branch with a
     canonical Change in `draft` or `active` state:

     ```bash
     aiws change list
     aiws change show <change-id>
     ```

   - No branch and no Change: stop and report instead of editing files.

5. **Goal binding**

   An active goal outranks ad-hoc work: render its driver prompt and read the
   `resume` block before touching anything.

   ```bash
   aiws goal list
   aiws goal show <goal-id>
   aiws goal driver-prompt <goal-id>
   ```

   - `next_action.kind` decides the work: `resume_candidate` means a candidate is
     in flight — read the handoff named in the `resume` block first.
   - `resume.handoff.present: false` while work is in flight: stop and report the
     gap instead of guessing. Otherwise execute exactly what the driver prompt
     says and honour its `## Session boundary` section.

## Memory bank

**First turn, before the rest of the checklist:** read the hot layer
`.aiws/memory-bank/DIGEST.md` — the budgeted `accepted` summaries — and quote its
counts line (`accepted=... candidates=... corpus=.../...`) in your first report.

```bash
sed -n '1,4p' .aiws/memory-bank/DIGEST.md
aiws memory digest --check      # non-zero when the projection drifted
```

Missing, empty, or stale is reported in one line and never blocks the session,
and it is never hand-edited (the repair is `aiws memory digest --write`).

Then search the full bank for depth — the hot layer holds one line per entry:

```bash
aiws memory search --kind rule
aiws memory search --kind decision
```

Read a hit with `aiws memory read <reference>` before designing anything in
that area. The bank is optional and non-canonical: `NOT_FOUND` means "no bank
or no match yet", not an environment failure.

## Report format

```text
Environment: <root>, branch <name>, clean|dirty
Core:        changes=<n> tasks=<n> runs=<n>, issues=<n>, warnings=<n>
Skills:      <n> projected, snapshot <present|missing>
Memory:      <digest counts line + rule/decision hits, or "no bank">
Change:      <id> <status> rev <n> (or "none")
Goal:        <goal-id> <status> next_action=<kind> resume=<handoff present|missing|none>
Blockers:    <list or "none">
```

## Blockers

- Truth docs unreadable or contradictory
- `aiws validate` issues, `CORRUPT`, or `CONFLICT`
- Work requested without a Change binding
- Dirty tree on an unrelated change branch

Report blockers and stop. Do not "fix" canonical state by hand; only the
Coordinator facade writes Change/Task state.
