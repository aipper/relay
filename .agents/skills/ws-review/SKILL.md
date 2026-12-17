---
name: ws-review
description: Audit a change before merge and decide whether one review or the spec/quality dual review is required. Use before finishing a change, after gates pass, or when a reviewer must judge risk.
---

# ws-review

Review entry point. Triage the risk, then either converge one general review
or require the dual review (`ws-spec-review` + `ws-quality-review`).

## Triage

| Risk | Condition | Requirement |
|---|---|---|
| Low | docs/comments only, no behavior | one general review |
| Medium | single module, tests cover the behavior | one general review |
| High | boundary, CLI surface, adapter, canonical format, security, migration | dual review: spec + quality |

A single review file that claims to cover both axes does not count as a dual
review. High-risk changes need two independent evidences.

## Inputs

- `git diff` and `git status` for the change branch
- gate results (`npm run verify` output)
- truth docs: `AI_PROJECT.md`, `REQUIREMENTS.md`, `AI_WORKSPACE.md`
- the Change's `proposal.md`, `tasks.md`, `evidence/`
- prior review files under `.aiws/changes/<change-id>/review/`
- the **call surface** of every symbol the diff changes: `grep -n "<symbol>" src/
  test/` for callers, the callee it delegates to, the tests that name it, and the
  README or docs that describe it. A diff-only review is an incomplete review, and
  must say so under `Not checked:`.

**Not findings** (say so instead of reporting them): pre-existing defects inside
gitignored paths, generated files, lockfiles, vendored/upstream skill bodies, and
dependency code that **this diff did not touch**. A finding that applies to every
file is a project rule, not a finding in this review - raise it in `Next:`.

Touching an excluded path is still a finding when the diff itself changed it:
report it as a scope finding and let `ws-spec-review` judge whether the declared
write surface allowed it. "The file is generated/vendored" never excuses a change
to that file.

A pre-existing defect inside an excluded path that the diff merely *reads* may
still be recorded - as `suspected`, under `Not checked:`, so it does not block
this review while not being silently dropped.

## Method

1. **Scope assessment**: `git diff --stat`, `git log --oneline -3`. State what
   the change touches and what it should not touch. Then separate the two meanings
   of "scope", because this repository enforces only one of them:

   - **Permission**: the declared write surface. Crossing it is a violation. The
     judge is `aiws diff check --scope <path>` (repeatable; declare the change's own
     artifact paths too), and it fails closed.
   - **Attention**: what the change can reach. The review's reading surface is
     **wider** than the write surface on purpose - read the callers even though
     they are not yours to edit. Too little reading is a finding, never a
     violation.

   "Nothing else appears in the diff" is not "nothing else is affected".
2. **Two axes** (borrowed from code-review practice):
   - Standards axis: conventions, smells, boundary rules, dead code
   - Spec axis: does the change do what the requirement says, no more, no less
   - The vendored `code-review` skill runs the same two axes but was never brought
     up to this contract: its findings still owe `Not checked:`, a case per
     finding, `Call surface:`, and `Assumed load:` whenever they stand in for the
     quality axis. Convert, do not copy.
3. **Findings first, with a case**: list them ordered by severity. A finding
   needs a file/line **and** a concrete case - the input or state, and the wrong
   result it produces. Without a case it is `suspected`: still record it, but it
   does not block. A finding with neither a location nor a command output is an
   opinion, not a finding.
4. **Next steps**: the minimal fix list and the minimal commands to re-verify.

## Output

Write `.aiws/changes/<change-id>/review/general-review-<YYYY-MM-DD>.md`:

```markdown
# General Review - <change-id>
Risk:      low | medium | high
Verdict:   pass | pass-with-notes | blocked
Findings:  <severity, evidence, file:line, case: input -> wrong result, If we skip it: <cost>>
Call surface: <symbol -> callers found (file:line), or "no shared symbol changed">
Not checked: <callers/tests/commands/platforms not read or run; None if truly none>
Gates:     <command -> exit code>
Next:      <minimal fixes + re-verify commands>
```

For high risk, additionally require:

- `review/spec-review-<date>.md` (`ws-spec-review`)
- `review/quality-review-<date>.md` (`ws-quality-review`)

## Rules

- Review the diff, not the author's summary.
- No review evidence, no merge: a change without a review file is not ready.
- Reviewers do not edit the change they review; findings go to the author.

## Completion

- Review evidence on disk, verdict explicit, findings actionable, and for high
  risk both axes independently recorded.
