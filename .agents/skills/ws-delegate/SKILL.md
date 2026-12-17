---
name: ws-delegate
description: Delegate bounded leaf work to a separate worker process with an explicit scope and audit. Use when work is independent, well specified, and can run in an isolated worker without touching shared files.
---

# ws-delegate

Delegation is explicit and bounded: one leaf task, one worker, one declared
scope, one auditable result. Workers never delegate further.

## When to delegate

Delegate when all of these hold:

- the task is a leaf (no follow-up decisions)
- inputs and outputs are specified (paths, commands, expected artifacts)
- the write surface does not overlap other concurrent work
- the task benefits from an isolated context (long exploration, bulky output,
  or independent verification)

Do not delegate: shared files, public exports, canonical state, or anything
that needs the coordinator's judgment mid-flight.

## Worker contract

```bash
aiws run create <change> <task> <run>
aiws run dispatch <change> <task> <run> \
  --adapter pi-tmux \
  --tmux-executable <abs> --pi-executable <abs> --cwd <rel> \
  --scope-read <path> --scope-write <path> \
  --timeout-ms <n> --output-limit-bytes <n> \
  --budget-wall-ms <n> --budget-no-progress-ms <n> \
  --budget-tool-calls <n> --budget-read-bytes <n> --budget-output-bytes <n> \
  --pi-arg=<arg> [--prompt <text>] [--secret-env <NAME>]
```

- All flags are explicit; there are no defaults that silently start a provider.
- `--scope-read` / `--scope-write` are repeatable and define the worker's
  boundary. The changed-path audit compares the terminal tree against this
  scope; any out-of-scope change fails closed as `blocked`
  (`write_scope_violation` or `write_scope_audit_error`).
- The worker is a leaf: it cannot dispatch further workers.
- No retry, no supersede, no parallel scheduling.

## Observe and adopt

```bash
aiws run observe <change> <task> <run>       # read-only liveness/evidence probe
aiws run adopt <change> <task> <run> --reason "<why the dispatch client died>"
aiws run dispose <change> <task> <run> --reason "<why this run will never execute>"
aiws reconcile run <change> <task> <run>     # re-read record + events + result
```

- `adopt` only for a Run stuck in `running` after its dispatch client died.
- `dispose` for a created Run that will never execute.
- Re-verify the terminal result before trusting it: read the canonical result
  and evidence, do not trust the worker's summary text alone.

## Parent responsibilities

- The coordinator (not the worker) advances Change/Task state.
- The coordinator verifies the result against the declared scope and expected
  artifacts, then records the outcome.
- A failed or out-of-scope worker result is a finding: report it, do not patch
  around it silently.

## Completion

- Run terminal, result re-verified, changed paths inside the declared scope,
  evidence pinned, parent state advanced by the coordinator.
