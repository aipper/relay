---
name: ws-spec-review
description: "Review a change for spec conformance: requirement attribution, change binding, evidence paths, and gate completeness. Use for high-risk changes or as one axis of the dual review."
---

# ws-spec-review

The spec axis of the dual review. It answers: does this change belong to the
requirement it claims, and is the evidence complete enough to trust?

## What this axis checks

1. **Attribution** - the change maps to a requirement, an issue, or an
   explicitly user-directed decision. No orphan changes.
2. **Binding** - branch, canonical Change, tasks, and evidence belong to the
   same change id; revisions and owners are consistent.
3. **Scope** - touched files are inside the declared write surface; anything
   outside is a violation, even if it looks harmless. This is the *permission*
   meaning of scope only: reading outside the write surface is expected, and
   reading too little is a finding, not a violation (see `ws-review` Method 1).
4. **Evidence** - every acceptance criterion has an artifact: a command with
   exit code, a file check, or a hash. Missing evidence is a blocker.
5. **Gates** - the full gate chain ran on the final tree and is reported
   verbatim, not summarized as "all green".
6. **Truth alignment** - `AI_PROJECT.md` boundaries and `REQUIREMENTS.md`
   non-goals are respected; documentation was updated when the CLI surface,
   adapter surface, directory boundary, or safety rules changed.

## Inputs

```bash
git diff --stat
aiws change show <change-id>
aiws task list <change-id>
aiws validate
```

Plus: `proposal.md`, `tasks.md`, `evidence/`, `review/` of the change, and the
truth docs.

## Output

Write `.aiws/changes/<change-id>/review/spec-review-<YYYY-MM-DD>.md`:

```markdown
# Spec Review - <change-id>
Verdict:     conform | conform-with-notes | blocked
Attribution: <requirement/decision -> artifact>
Binding:     <change/task/revision evidence>
Scope:       <declared vs actual touched paths>
Evidence:    <criterion -> artifact>
Gates:       <commands -> exit codes>
Blockers:    <list, each with file/line or command, case, and If we skip it: <cost>>
Not checked: <requirement clauses, docs or call sites not read; None if truly none>
Next:        <minimal fixes + re-verify commands>
```

## Severity rules

- BLOCKER/HIGH findings must quote the exact line, command, or record path.
- PASS/LOW findings may be one line, but every blocker still states the cost of
  not fixing it (`If we skip it:`) so a reader can rank it against other work.
- A finding with no reproducible evidence (no case: input/state -> wrong result,
  no exact line, no command output) is recorded as "suspected" and does not
  block. The `Not checked:` line is mandatory; `None` is a claim you must be able
  to defend.

## Rules

- Read-only: this skill never edits the change it reviews.
- A green gate run is necessary but not sufficient; look for the gate that
  should have existed but did not.
- Report what the change does not cover, not only what it does.

## Completion

- Spec review evidence on disk with an explicit verdict and actionable
  findings.
