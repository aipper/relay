---
name: ws-plan
description: Freeze the approach, write scope, and acceptance criteria into a plan projection before implementation. Use after intake or requirements work, whenever a change spans more than one file or one concern.
---

# ws-plan

Planning converts a frozen requirement into an executable plan: decisions,
scope, tasks, and acceptance. The plan is a projection; canonical state lives
in `.aiws/core`.

## Plan projection template

Write `.aiws/plan/<YYYY-MM-DD>-<change-id>.md`:

```markdown
# Plan - <title>
Plan_Projection_ID: PLAN-PROJ-<date>-<slug>
Goal: <goal-id + candidate, or "none (user-directed)">
Status: IN_PROGRESS

## Goal
## Scope
- write surface (exhaustive paths)
- read-only inputs
- explicit non-goals
## Reuse
- which rung answered it: existence / repository / AIWS / stdlib / dependency / new
- `Not applicable: <why>` or `Checked, none: <command or symbol>` for the rest
## Acceptance
- each criterion maps to a command or a file check
## Rollback
```

## Steps

1. **Confirm the Change binding**

   ```bash
   aiws change show <change-id>
   ```

   The Change must be `active`; if it is not, advance it with an explicit
   expected revision:

   ```bash
   aiws change advance <change-id> --to active --expected-revision <n>
   ```

2. **Freeze decisions** as `D1..Dn`, each with rationale. A decision that is
   still open is a blocker, not an assumption. Walk the reuse ladder (below)
   **before** freezing a new mechanism: if a rung already answers it, that answer
   is the decision, and the plan's `## Reuse` section records which rung it was.
3. **Enumerate the write scope** as exact paths (directories allowed with a
   glob). Anything not listed is out of scope.
4. **Create the tasks**

   ```bash
   aiws task create <change-id> t01-design --title "Design freeze: <what>"
   aiws task create <change-id> t02-implementation --title "Implement: <what>"
   aiws task create <change-id> t03-verify --title "Verify: gates + smoke"
   aiws task create <change-id> t04-review --title "Review: spec + quality"
   aiws task create <change-id> t05-landing --title "Land: commit + evidence"
   ```

5. **Link a goal candidate** when the plan serves an active goal:

   ```bash
   aiws goal candidate-add --goal <goal-id> --candidate <cid> --title "<title>" --source <ref>
   ```

6. **State the verification order** up front: which gates run, in which order,
   and what counts as red. A plan without a red-test design is incomplete.

## Reuse ladder (walk it before planning a mechanism)

A plan that invents a new mechanism without walking this ladder is incomplete.
Climb from the cheapest answer down. Each rung is recorded in the plan's
`## Reuse` section with one of two notations, because "I skipped it" and "I
looked and found nothing" are different facts:

- `Not applicable: <why>` - the rung does not apply to this kind of artifact
- `Checked, none: <command or symbol>` - the rung applies, you looked, and it is
  empty (paste the command you ran)

1. **Does it need to exist?** Deleting or shrinking the requirement beats
   building anything. Say why the requirement cannot shrink.
2. **Is it already in the repository?** `git grep -n <term>`, the existing
   skills, `aiws memory search <term>`. Name the file or command you checked.
3. **Does this repository already do it?** A CLI command, a `core/` module, an
   existing `scripts/*.mjs` - including one already wired into a gate
   (`npm run check:*`, `npm run verify`): an existing gate that fails on the same
   condition is a reuse, not a reason to write another script.
4. **Does the standard library do it?** Node built-ins before dependencies:
   name the built-in, not "the stdlib".
5. **Does an installed dependency do it?** Check `package.json` (root and the
   package you are editing) before adding a dependency: a new dependency is a
   maintenance decision, not a detail.
6. **Otherwise write the smallest thing that works** - one place, no speculative
   options - and record in the plan *why* rungs 1-5 failed.

Reuse a match, not a resemblance: a near-fit that needs contortions to reach is a
reason to write rung 6 and record it, not a reason to force the abstraction. The
ladder is a judgement, not a reuse quota.

The answer belongs in the plan's `## Reuse` section or the evidence file, never
in a new ledger: no `REUSE.md`-style files, no CSVs, no second state store. A
scratch index under `.aiws/tmp/` is allowed but must stay under 100 lines **in
total**, and it may never be cited as evidence - the plan holds the answer.
Reuse is not debt: if you want it machine-visible in code, the word is
`aiws-reuse:` (see `ws-dev` for the marker form), which no debt gate counts.

## Rules

- The plan is not canonical state. Do not duplicate Change/Task/Run records
  into it; reference them.
- Shared files and public exports are serialized: plan them as a single lane,
  not parallel work.
- Non-goals are binding: implementing one requires a new plan decision and the
  user's confirmation.
- Walk the reuse ladder above before planning a new mechanism; "we already have
  something close" is a finding against the plan, not a follow-up.
- Do not plan mechanisms that the boundary forbids (daemons, watchers, hidden
  background processes, implicit network, parallel scheduling, auto-retry).

## Completion

- Decisions frozen, write scope exhaustive, tasks created, acceptance
  testable, rollback stated.
- The user can approve the plan without asking a follow-up question.
