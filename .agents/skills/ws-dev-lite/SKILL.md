---
name: ws-dev-lite
description: Fast path for small, single-concern changes with the same gates but minimal ceremony. Use for a one-file fix, a config tweak, a doc correction, or a small test addition.
---

# ws-dev-lite

Small-scope implementation. The ceremony shrinks; the gates do not.

## When to use

- One concern, one or two files, no interface or boundary change.
- The fix is understood (if not, run `ws-analyze` first).
- The Change already exists and is `active`.

Escalate to `ws-dev` when any of these become true:

- more than two files, or more than one module
- a public export, CLI surface, adapter, or directory boundary changes
- a new dependency, a new file format, or a schema change
- the work needs a write worker (opt-in; read-only subagents do not count)

## Role model

The main session implements this change directly. Subagents are for read-only
exploration, research, and independent review; they do not edit source by
default. A write worker is opt-in only when the user explicitly asks for
parallel isolated work.

## Loop

1. Bind:

   ```bash
   git branch --show-current          # must be change/<change-id>
   aiws change show <change-id>
   aiws task advance <change-id> <task-id> --to running --expected-revision <n>
   ```

2. The main session makes the minimal edit inside the declared write scope. Before
   adding a new helper, walk the reuse ladder in `ws-plan` - the lite path skips
   planning, not the "does this already exist" question.
3. Run the narrow check, then the full gates:

   ```bash
   npm run verify
   ```

4. Before commit, audit the changed paths against the declared scope:

   ```bash
   aiws diff check --scope <declared-scope>
   ```

5. Evidence: a short section in the change's evidence file is enough - what
   changed, the exact command, the exit code, the observed output.
6. Close:

   ```bash
   aiws task advance <change-id> <task-id> --to completed --expected-revision <n>
   git add -A && git commit -m "<change-id>: <summary>"
   ```

## Rules

- No gate may be skipped because the change is small.
- No "while I am here" edits: adjacent cleanups become their own task.
- If the diff grows past the plan's write scope, stop and escalate.

## Completion

- Gates green, evidence written, task completed, commit on the change branch.
