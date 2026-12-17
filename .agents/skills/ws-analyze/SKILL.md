---
name: ws-analyze
description: Analyze a problem, gather context, and locate the root cause without changing files. Use when the problem is unclear, when a bug resists explanation, or before committing to an approach.
---

# ws-analyze

Read-only investigation. Analysis produces a conclusion, never a patch.

## Rules

- Zero writes. No file edits, no canonical writes, no commits.
- Facts come from the environment, not from the user: read the code, run the
  read-only commands, inspect the diff.
- Separate observations (what is true) from hypotheses (what might be true).
- Stop when the root cause is stated with evidence, or when more context is
  required to continue.

## Read-only probes

```bash
aiws status
aiws validate
aiws change list
aiws change show <change-id>
aiws task list <change-id>
aiws context spec-show <change> <task> <spec-id>
aiws context manifest-show <change> <task> <run> <manifest-id>
aiws memory search <topic> [--kind <kind>]
aiws memory read <reference>
aiws run observe <change> <task> <run>
aiws reconcile run <change> <task> <run>
```

Git side:

```bash
git diff --stat
git log --oneline -10
git status --short
```

## Method

1. Restate the problem in one sentence, including the observed vs expected
   behavior.
2. Collect evidence: files, commands, outputs, hashes. Quote exact lines.
3. Reduce: find the smallest reproduction or the exact boundary where behavior
   diverges.
4. State the root cause, or state precisely which fact is missing.
5. List options with tradeoffs; recommend one and note its risk.

## Output

```text
Problem:    <one sentence>
Evidence:   <commands + key outputs>
Root cause: <statement, or "unknown; missing fact: ...">
Options:    <option -> tradeoff -> risk>
Next:       ws-intake | ws-plan | ws-dev | blocked
```

## Escalation

- Requirement unclear: hand off to `ws-intake`.
- Cause known and the fix is small: hand off to `ws-dev-lite`.
- Cause known and the fix spans modules: hand off to `ws-plan`.
- Missing capability or evidence: report `NEEDS_CONTEXT` and stop.
