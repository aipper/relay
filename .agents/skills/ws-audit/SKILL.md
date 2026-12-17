---
name: ws-audit
description: Audit a whole repository for its most expensive defects, read-only. Use when there is no diff to review - a repo just inherited, a module no change has touched, or the user asks what is dangerous, what can be deleted, or what to fix first. Not for reviewing a change.
---

# ws-audit

Read-only audit of a whole repository. It produces a ranked report, never a patch.

## When this is the wrong skill

- A change is on the table: `ws-review` triages it, then `ws-spec-review` and
  `ws-quality-review` judge it.
- One known defect needs its root cause: `ws-analyze`.
- The problem is already understood and the fix is small: `ws-dev-lite`.

An audit exists for what no diff will ever show: code that has been there for
years, was never touched by a change, and therefore was never reviewed.

## Rules

- Zero writes. No edits, no canonical writes, no commits, no backups.
- Read from the outside in before reading files: README, build and deploy
  config, dependency list, entry points (main, routes, handlers, jobs, CLI
  commands), test layout. That is where load and blast radius are recorded;
  walking files in path order is the expensive way to learn less.
- Spend depth where a mistake costs the most. A module that validates user
  input, moves money, or writes data gets read line by line. A helper that
  formats a string gets read once.
- State the load you assume before you judge scale, using the `Assumed load:`
  rule in `ws-quality-review`. An audit has no diff to hint at scale, so say it
  first: a single-user script and a multi-process service fail differently, and
  "fine for one user" is not a verdict.
- At most 20 findings. If you left more out, say how many. Twenty ranked
  findings change behaviour; two hundred change nothing.
- Each finding follows the four-part format defined in `ws-quality-review`
  (`What / Problem / Fix / If we skip it`). Do not restate that format here;
  that skill owns it.
- A finding needs a concrete case: an input or a situation that produces a
  wrong result. Without a case, record it under `Not checked:` as suspected,
  do not rank it.
- A complete `aiws-debt:` marker is a decision, not a finding. The form and
  its rules live in `ws-dev`; a marker that fails the form is a finding.
- No score, no percentage, no "health" number. A single number invites
  trading real defects for the metric.
- Do not audit outside the workspace: `../aiws-old` and other repositories
  are read-only references, not audit targets.

## Method

1. **Facts.** Read the outside-in set above. Write down the assumed load and
   the entry points you will follow. Note the repo size and how much of it you
   expect to reach, so the final `Not checked:` is honest.
2. **Cost-ranked depth.** In this order, read the paths that carry each:
   user input and parsing, authentication and authorization, money and
   billing, data writes and migrations, state shared across processes,
   unbounded growth, then hot-path performance. Skip a rank when the repo has
   none of it, and say so.
3. **Trace, do not skim.** For each path you enter, follow the data end to
   end: where it comes in, what is stored, what goes out. A file read in
   isolation hides the bug that lives between two files.
4. **Rank.** Group by `Must fix` / `Should fix` / `Nice to have` using the
   severity rules in `ws-quality-review`. Number across groups.
5. **Close honestly.** `Not checked:` names the directories you did not read
   and the commands you did not run. `None` is a claim you must defend.

## Output

```text
What this repo does: <two or three sentences>
Assumed load: <who runs it, how many at once>
Scope read: <entry points and directories actually read>

1. **<finding title>** (`<file>:<line>`)
   <the four parts ws-quality-review defines, in that order>

Verdict: <healthy | fix N first>
Residual: <N findings left unlisted, if any>
Not checked: <directories not read, commands not run, or None>
```

Nothing found is the hardest verdict to earn: `What this repo does:`, then
`Healthy. Nothing to fix.`, then the cost-ranked ranks you actually read with the
paths and line ranges for each, plus the load you assumed. A healthy verdict with
no path evidence is not a verdict, it is an unread repo. `Not checked: None` is
only allowed when every rank was read; otherwise name what you skipped.

## Hand-off

- A finding the user wants fixed becomes a change: `ws-intake` then `ws-plan`.
- A finding that needs a root cause first: `ws-analyze`.
- Missing access to a path or a command: record it under `Not checked:` and
  finish the audit; do not guess what it contains.
