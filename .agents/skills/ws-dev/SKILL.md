---
name: ws-dev
description: Implement a change inside its declared scope with canonical task state, evidence, and green gates. Use for any code, config, or test change that is already planned and bound to a Change.
---

# ws-dev

The implementation loop: bind, advance, execute, evidence, verify, commit.
No work happens outside a Change and a declared write scope.

## Preconditions

- A `change/<change-id>` branch is checked out.
- The Change is `active` and its plan (`ws-plan`) lists an exhaustive write
  scope.
- The task exists:

  ```bash
  aiws task list <change-id>
  ```

## Role model

- The main session owns implementation and integration: it reads the context,
  edits source, runs tests, and records evidence.
- Subagents are read-only by default: codebase mapping, research, test-gap
  analysis, and independent review. They may run tests but must not edit source.
- A write worker is opt-in only for explicitly requested parallel isolated
  work; it still gets a declared write scope and the changed-path audit.

## Reuse before writing

Before adding a function, walk the ladder in `ws-plan` (existence -> repository ->
what this repository already does -> stdlib -> installed dependency) and record
which rung answered it. A second copy of something already in the tree is a
review finding, not a style preference; so is a forced reuse of a near-fit that
needs contortions.

Markers, one definition for both:

- `// aiws-reuse: <existing capability>` - you reused something. Not debt; no gate
  counts it.
- `// aiws-debt: <ceiling>; trigger: <predicate>; ref: <change-id|Dn>` - a
  deliberate shortcut. All three fields are required (`ws-quality-review` treats a
  missing one as a finding), and it is **not** a reuse marker.

## Loop

1. **Start the task**

   ```bash
   aiws task advance <change-id> <task-id> --to running --expected-revision <n>
   ```

2. **Stay inside the scope.** Every file you touch must be in the plan's write
   surface. If the work needs a new file outside it: stop, update the plan with
   the user, and only then continue.
3. **Work in small verified steps.** After each step, run the narrowest check
   that can fail (a unit test, a type check, a smoke command).
4. **Record evidence** as you go, not at the end:
   - commands actually run, with exit codes
   - key outputs and artifact paths
   - hashes when the artifact matters
5. **Run the gates** in the repository's order (see `AI_WORKSPACE.md`), for
   this repository:

   ```bash
   npm run verify        # build -> lint -> test -> scripts -> boundary -> guardrails -> skills-drift -> diff -> validate
   ```

   Gates are not optional and not reorderable to make a failure disappear.
6. **Audit changed paths** against the plan's write scope before committing:

   ```bash
   aiws diff check --scope <declared-scope>
   ```

7. **Write the evidence file** at
   `.aiws/changes/<change-id>/evidence/T0N-<phase>-<date>.md`, then finish the
   task:

   ```bash
   aiws task advance <change-id> <task-id> --to completed --expected-revision <n>
   ```

8. **Commit on the change branch** with a message that names the change:

   ```bash
   git add -A
   git commit -m "<change-id>: <task range> - <summary>"
   ```

## Opt-in worker execution

This is not the default path. Read-only research, analysis, and review need no
Run. A write worker is used only when the user explicitly requests parallel
isolated work; it goes through the explicit dispatch path (see `ws-delegate`):

```bash
aiws run create <change> <task> <run>
aiws run dispatch <change> <task> <run> --adapter pi-tmux ...   # all flags explicit
aiws run observe <change> <task> <run>                          # read-only probe
```

- `--adapter fake-local` is for contract tests, not for real work.
- `--scope-read` / `--scope-write` declare the worker's boundary; the
  changed-path audit fails closed on any out-of-scope write.
- There is no implicit provider, daemon, watcher, or retry.

## Rules

- Never write Change/Task parent state from inside a Run; only the coordinator
  does that.
- Never commit secrets, tokens, `.env*`, or private keys.
- Never use destructive git or shell operations (`git reset --hard`,
  `git clean -fdx`, `rm -rf` on shared paths).
- A failing gate is a finding, not an obstacle: fix the cause or report
  `BLOCKED` with the exact failing command.
- Walk the reuse ladder (see above) before writing a new helper; a duplicate is
  a finding, and so is a forced reuse of a near-fit.

## Completion

- Task `completed`, evidence file written, gates green, commit on the change
  branch, working tree clean.
