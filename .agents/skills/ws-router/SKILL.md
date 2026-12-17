---
name: ws-router
description: Route an AIWS session to the right workflow skill. Use at session start, when the next step is unclear, or when work spans intake, planning, implementation, review, and landing.
---

# ws-router

Stage router for the AIWS Core workflow. Read the workspace truth first, then
pick exactly one stage and hand off to its skill.

## Read first

- `AGENTS.md`, `AI_PROJECT.md`, `AI_WORKSPACE.md`, `REQUIREMENTS.md`
- `aiws status` for the canonical Core summary
- `aiws validate` when anything looks inconsistent

If `.agents/skills/` is missing or stale, project the bundled skills first:

```bash
aiws init            # first install; idempotent
aiws update          # refresh + prune skills this version no longer ships
aiws init --dry-run  # inspect without writing
```

## Stage table

| Stage | Trigger | Skill |
|---|---|---|
| Preflight | new session, environment unknown | `ws-preflight` |
| Analyze | unclear problem, need context or root cause | `ws-analyze` |
| Intake | new request, requirements not frozen | `ws-intake` |
| Requirements | `REQUIREMENTS.md` change or review | `ws-requirements` |
| Plan | freeze approach, write scope, acceptance | `ws-plan` |
| Implement | code, config, test changes | `ws-dev` (small scope: `ws-dev-lite`) |
| Delegate (opt-in) | explicit write worker for parallel isolated work | `ws-delegate` |
| Review | audit before merge | `ws-review`, then `ws-spec-review` / `ws-quality-review` |
| Land | merge, push, close the change | `ws-finish` |
| Hand off | session ends mid-flight | `ws-handoff` |
| Goal loop | drive an active goal candidate queue | `ws-goal` |
| UI work | frontend design or redesign | `ws-frontend-design` |
| E2E work | Playwright end-to-end tests | `e2e-playwright` |

## Command cheat-sheet

```bash
aiws status                  # workspace + canonical counts
aiws validate [path]         # canonical integrity + gates
aiws init | update [path]    # project bundled skills into .agents/skills
aiws change list|show|create|advance
aiws task list|show|create|advance
aiws run create|dispatch|observe|dispose|adopt
aiws verify run|show         aiws review run|show       aiws decision run|show
aiws readiness               aiws reconcile run
aiws plan init|status|continue|close|pause|resume
aiws goal show|list|driver-prompt|create|link|advance|candidate-add|candidate-advance
aiws context spec-show|manifest-show
aiws memory search|read|provenance
```

Legacy 0.0.96 command names were removed from this CLI and fail closed with
`LEGACY_UNSUPPORTED` (exit 8). If a remembered command is not in the
cheat-sheet above, treat it as unavailable and use the Core equivalent.

## Routing rules

1. Truth docs missing or `aiws validate` failing: stop in `ws-preflight`.
2. No frozen requirement: `ws-intake` before any planning.
3. Every implementation must be bound to a `change/<change-id>` branch and a
   canonical Change/Task; there is no untracked work path.
4. Shared files and public exports are edited serially, never in parallel.
5. Only the coordinator writes Change/Task parent state; workers never do.
6. The main session owns implementation and integration. Subagents are read-only by default (analysis, research, review); only an explicit opt-in write worker may edit source, and only with a declared scope.

## Stop conditions

- Missing context, capability, evidence, or structured result: return
  `NEEDS_CONTEXT`, `BLOCKED`, `CORRUPT`, or `CONFLICT` instead of guessing.
- Never invent success. Terminal results must be re-verifiable by the parent.
