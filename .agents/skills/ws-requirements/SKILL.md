---
name: ws-requirements
description: Change or review REQUIREMENTS.md with explicit attribution. Use when acceptance criteria change, when a request alters existing requirements, or when requirements must be audited before planning.
---

# ws-requirements

`REQUIREMENTS.md` is the current-requirements truth. This skill changes it
deliberately or audits it without edits.

## Change flow

1. **Read the truth set**: `AI_PROJECT.md`, `REQUIREMENTS.md`,
   `AI_WORKSPACE.md`, and the active Change's `proposal.md`.
2. **Propose the delta** before writing:
   - summary of the change (1-5 items)
   - impact surface (commands, adapters, boundaries, acceptance)
   - rollback sketch (1-2 items)
3. **Conflict check**: list differences between before and after, and the
   points most likely to break acceptance. One question per round if any
   ambiguity remains.
4. **Write** the `REQUIREMENTS.md` edit, then attribute it:
   - record which Change caused the change (id + revision)
   - note it in the Change's `proposal.md` or evidence
5. **Verify** with the gates:

   ```bash
   aiws validate
   ```

## Review flow (no writes)

Audit `REQUIREMENTS.md` as a whole and report gaps, conflicts, and risks:

```text
## Requirements QA
Scope:      <sections reviewed>
Gaps:       <requirement with no acceptance signal>
Conflicts:  <A vs B, with exact quotes>
Risks:      <drift risk, ambiguity, stale statement>
Attribution:<which changes touched which sections>
Next:       <fix list>
```

## Rules

- Never edit `REQUIREMENTS.md` without a bound Change.
- Never delete acceptance criteria silently; superseded criteria are marked or
  moved, with a reason.
- Non-goals are part of the contract: adding a feature that a non-goal
  forbids requires changing the non-goal first, explicitly.
- Keep requirement language testable: an acceptance criterion must map to a
  command, a file check, or a deterministic observation.

## Completion

- The delta is written, attributed, and `aiws validate` reports no issues.
- Review reports state gaps and conflicts with exact quotes.
