---
name: ws-intake
description: Clarify a new request until the requirements are frozen, then record the Change and draft the proposal. Use when a request arrives that is not yet specified, when scope is ambiguous, or before any planning starts.
---

# ws-intake

Turn a vague request into frozen, testable requirements. Intake ends with a
canonical Change and a reviewable proposal draft, not with code.

## Rules

- Ask one question per round. Give 2-4 concrete options and a recommendation.
- Do not write files while a blocking question is open.
- Freeze means: scope in, scope out, acceptance criteria, and non-goals are
  written down and the user has confirmed them.
- Facts are your job: look up what you can instead of asking.

## Steps

1. **Restate** the request in one paragraph and list the assumptions you are
   making. Confirm or correct them with one question.
2. **Explore** the workspace for prior art:

   ```bash
   aiws status
   aiws change list
   grep -rn "<keyword>" AGENTS.md AI_PROJECT.md REQUIREMENTS.md AI_WORKSPACE.md
   ```

3. **Clarify** the remaining unknowns one round at a time. Typical frontier:
   - target behavior and the observable acceptance signal
   - non-goals and forbidden mechanisms
   - write scope and verification commands
   - rollout/rollback expectation
4. **Freeze** and record:

   ```bash
   git checkout -b change/<change-id>
   aiws change create <change-id> --title "<title>"
   aiws change advance <change-id> --to active --expected-revision 1
   ```

5. **Draft the proposal** at `.aiws/changes/<change-id>/proposal.md` with:

   ```markdown
   ## Problem
   ## Proposal (approach, decisions D1..Dn)
   ## Write scope
   ## Non-goals
   ## Acceptance criteria
   ## Risks and rollback
   ```

6. If the request changes `REQUIREMENTS.md`, run `ws-requirements` next.

## Output

- Canonical Change in `active` state
- `proposal.md` draft with frozen acceptance criteria
- Explicit non-goals and write scope

## Completion

- No open question blocks the plan.
- Acceptance criteria are testable by a command or a file check.
- The user confirmed scope in and scope out.

## Escalation

- The request is a requirement change to an existing contract:
  `ws-requirements`.
- The approach is already obvious and bounded: `ws-plan`.
