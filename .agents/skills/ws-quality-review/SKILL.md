---
name: ws-quality-review
description: "Review a change for implementation quality: behavior, boundaries, test coverage, and gate depth. Use for high-risk changes or as one axis of the dual review."
---

# ws-quality-review

The quality axis of the dual review. It answers: does the code behave correctly
at the edges, and would the tests catch it if it stopped doing so?

## What this axis checks

1. **Behavior - read the four neighbours, not just the diff** - for every changed
   function or exported symbol, read its **callers, callees, tests, and the README
   or docs that describe it**. The diff names what changed; the callers name who
   pays for it. List the call sites you found (`git grep -n "<symbol>"` from the
   repo root works everywhere; in this repo the code is under `packages/aiws/src`
   with tests under `packages/aiws/test`)
   and say which of them the change can reach.

   Signature changes widen this to a hard requirement: a new/removed parameter,
   renamed field, changed JSON key, changed parsed-value shape, or changed error
   code means **every** call site is checked, not only the ones inside the diff.
2. **Boundaries** - empty input, missing files, corrupt data, path escapes,
   symlinks, non-ASCII/encoding, large inputs, and repeated runs (idempotence).
3. **Failure modes** - the change fails closed with a structured code instead
   of guessing success; error paths are testable.
4. **Tests** - each new behavior has a test that fails without the change; the
   red test was actually observed failing before the fix.
5. **Gate depth** - the narrowest useful check plus the full chain; no gate
   skipped or reordered; static checks extended when a new invariant is
   mechanical.
6. **Maintainability** - naming, dead code, duplicated logic, single source of
   truth for data (no second state store), and no forbidden mechanisms
   (daemons, watchers, implicit network, destructive operations).
7. **Load** - declare the load the code actually serves, then ask: check-then-write
   race, unbounded growth, a query per item (N+1), O(n^2) scans over data that can
   grow, and per-process duplication of state. A design that is correct at today's
   size and wrong at 10x is a finding, not a preference.

8. **Call surface** - a change that fixes one call site and leaves a sibling caller
   on the old behaviour is a finding, not a style note. When two callers need the
   same behaviour, the repair belongs in the shared function; patching only the
   caller the diff happened to touch creates silent divergence that the next
   reader has no way to see.

   Also separate the two meanings of "scope":

   - **Permission**: the declared write surface. Crossing it is a violation, and
     `aiws diff check --scope <path>` is the judge - fail closed.
   - **Attention**: what the change can reach. The review's reading surface is
     **wider** than the write surface on purpose; reading outside it is expected,
     not a breach. Too little reading is a finding, never a violation.

   "Nothing else in the diff" is not "nothing else affected".

## Inputs

```bash
git diff
npm run verify            # or the repository's documented gate chain
aiws validate
```

Plus: relevant source, tests, and fixtures.

## Output

Write `.aiws/changes/<change-id>/review/quality-review-<YYYY-MM-DD>.md`:

```markdown
# Quality Review - <change-id>
Verdict:   pass | pass-with-notes | blocked
Assumed load: <concrete size/traffic/data volume, or `n/a` for docs-only changes>
Call surface: <symbol -> call sites found (file:line), or "no shared symbol changed">
Calls missing: <caller found and confirmed but left on the old behaviour, or None>
Findings:  <severity, evidence, file:line, case: input -> wrong result, optional Should fix / Nice to have>
Not checked: <callers/tests/commands/platforms not read or run; None if truly none>
Boundaries:<case -> covered by which test>
Gates:     <command -> exit code>
Residual:  <known risks, accepted tradeoffs>
Next:      <minimal fixes + regression commands>
```

Each finding carries four parts: **What** (the thing), **Problem** (why it is
wrong, with the case), **Fix** (the smallest repair), **If we skip it** (the
cost of not fixing). `Should fix` and `Nice to have` are optional labels on a
finding, not new verdicts.

`Assumed load:` has a floor: when the change involves concurrency, data volume, or
external IO (files, network, subprocesses), write a **concrete magnitude**
("one workspace, ~10^4 revision records"; "at most 5 backup runs per update").
`n/a` is only honest for text/doc-only changes that also change **no runtime
contract**: a prompt, skill body, `AGENTS.md` rule or policy default that decides
which processes run, how much gets read, or what is retained *is* a contract - state
the magnitude it moves even though the diff is prose.

`Calls missing:` and `Not checked:` are not interchangeable: `Calls missing:` names a
caller you **found and confirmed** but did not fix (a finding, blocking at `Should
fix`); `Not checked:` declares a range you never looked at (a coverage claim).
## Severity rules

- BLOCKER/HIGH findings need an executable reproduction or a quoted code path
  **and** a concrete case (input/state -> wrong result). No case, no blocking
  finding: record it as `suspected`.
- Uncovered edge cases are findings even when current tests pass.
- A test that cannot fail (asserts nothing, or mocks the thing under test) is
  a BLOCKER-level finding.
- A caller left on the old behaviour (`Calls missing:`) is at least `Should fix`:
  it is a live defect, not a preference about style.
- A shortcut/debt marker that states its ceiling, an observable upgrade trigger, and
  a `ref:` is a **decision, not a finding**. The form is
  `// aiws-debt: <ceiling>; trigger: <predicate>; ref: <change-id|Dn>`, with the
  legacy `shortcut:` / `ponytail:` spellings accepted. Report only a marker missing
  one of those fields, or one whose trigger nobody could observe.

## Rules

- Read-only: this skill never edits the change it reviews.
- Distinguish "not covered" from "covered but wrong" - they have different
  fixes.
- Verify idempotence claims by running the operation twice when cheap.
- Reading beyond the declared write scope is required, not a breach: the write
  surface bounds edits, never reading (see the two meanings of scope, item 8).

## Completion

- Quality review evidence on disk with an explicit verdict, boundary coverage
  notes, and actionable findings.
