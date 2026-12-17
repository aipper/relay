---
name: ws-goal
description: Drive an active goal's candidate queue with the foreground driver prompt, respecting authorization and stop conditions. Use when a goal is active and its candidates need to be executed one by one.
---

# ws-goal

A goal is a declarative rollup over candidates. Execution is serial and
foreground: no daemon, no hidden process, no parallel scheduling.

## Read the goal

```bash
aiws goal list
aiws goal show <goal-id>
aiws goal link-show <goal-id> <change-id>
```

`goal show` returns the candidate queue and a `next_action`. Read it before
choosing work; do not invent a candidate.

## Render the driver prompt

```bash
aiws goal driver-prompt <goal-id> [--authorization <path>]
```

The rendered prompt carries: goal scope, candidate queue, next action, the
continuation obligation, the standing authorization envelope (when provided),
mandatory stop conditions, and evidence obligations. Execute exactly what it
says.

## Candidate lifecycle

```bash
aiws goal candidate-add --goal <goal-id> --candidate <cid> --title "<title>" --source <ref>
aiws goal candidate-advance --goal <goal-id> --candidate <cid> --to <queued|open|completed|superseded> --expected-revision <n>
```

- `queued`: backlog, not yet started.
- `open`: the candidate being executed now.
- `completed`: verified and landed.
- `superseded`: no longer needed; say why in the evidence.

## Continuation obligation

Finishing the current candidate is **not** a stop point. Immediately re-run
`aiws goal show` and continue with the next candidate. Do not end the run
because you are waiting for user input, unless a mandatory stop condition or
the session boundary below applies.

## Session boundary

One candidate change per session is the default: the session boundary is an
explicit end reason for the continuation obligation above. Finish the current
candidate — landed, or explicitly stopped with the exact end reason — pin the
next session's task, then end the session. Never end at the boundary with a
candidate half-landed.

Pin the next session's task on a real change before ending:

```bash
aiws change create <next-change-id> --title "<title>"
aiws goal link --goal <goal-id> --change <next-change-id>
# record that the candidate is being worked on (queued -> open)
aiws goal candidate-advance --goal <goal-id> --candidate <candidate-id> --to open --expected-revision <n>
# then write .aiws/changes/<next-change-id>/handoff-evidence.md with
# `Mode: session-boundary` and a `## Resume` section: first action, entry
# command, pointers to that change's proposal.md / tasks.md.
```

The next candidate now exists as a draft change, so `next_action.kind` is
`open_candidate` and the `resume` block points straight at its pinned plan
instead of leaving the next session to reconstruct it.

`npm run check:handoff` now enforces the boundary too (R2a: an unfinished linked
change must carry a `Mode: session-boundary` or `Mode: mid-flight` handoff with a
`## Resume`; R2b: queued/open candidates must not remain once every linked change
is completed). Advancing a landed candidate to `completed` is part of the landing
step, not an afterthought — an unadvanced candidate keeps `next_action` at
`open_queued_candidate` and the goal can never reach `goal_complete`.

Before ending a session mid-flight (heavy context, long pause, switching
candidates) refresh `.aiws/changes/<change-id>/handoff-evidence.md` instead: set
`Mode: mid-flight` and add a `## Resume` section with the exact next command, the
in-flight task, and the uncommitted paths.

A fresh session starts with `aiws goal driver-prompt <goal-id>`. Read the
`resume` block before doing anything else: it names the change, the handoff path,
its mode and sha256, and the resume command.

- handoff `present: false`, or a mode that contradicts the candidate's real
  state (`closeout` while in flight, a `session-boundary` plan while the
  candidate is already open): stop and report the gap — do not reconstruct state
  from guesswork.
- a session with in-flight work must not end without a mid-flight handoff: the
  continuation obligation applies to the goal, not to your context window.

## Mandatory stop conditions

- a candidate needs an authorization the envelope does not grant
  (merge, push, publish, destructive operations)
- the next action is `goal_complete` or `no_candidates`
- a hard blocker: `BLOCKED`, `CORRUPT`, `CONFLICT`, or missing context that
  only the user can supply
- the authorization envelope expires or is absent

## Evidence obligations

Each candidate produces: a change with `proposal.md`, `tasks.md`, `evidence/`,
`review/`, `handoff-evidence.md`; green gates (`build`, `lint`, `test`,
`boundary`, `guardrails`, `skills-drift`, `git diff --check`, `aiws validate`);
and a serial discipline: dispatch -> commit -> merge -> push -> observe CI ->
re-verify -> advance.

## Scope

- The goal `--scope` is a declarative rollup boundary
  (`read:<paths>;write:<paths>;artifact:<root>`); per-run worker scope is
  declared separately with `--scope-read` / `--scope-write` and enforced by
  the changed-path audit.
- Never widen a scope to make a result fit; report the mismatch instead.
