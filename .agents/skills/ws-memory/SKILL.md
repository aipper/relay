---
name: ws-memory
description: Read and maintain the workspace memory bank (.aiws/memory-bank). Use at session start to load durable context, before designing a change, and at change close to record decisions.
---

# ws-memory

The memory bank is an optional **non-canonical** derived layer: Markdown entries
that survive across sessions. It never gates readiness, never replaces
`.aiws/core`, and conflicts resolve by the truth priority order
(REQUIREMENTS > AI_PROJECT > AI_WORKSPACE > `.aiws/core` > derived layers).

## Read before work

**First turn: read the hot layer.** `.aiws/memory-bank/DIGEST.md` is the reviewed
`accepted` layer inside a fixed budget — one line per entry, small enough to read
whole. Read it before anything else, and in your first message quote its counts
line (`accepted=... candidates=... corpus=.../...`) so a reader can tell the hot
layer was read rather than remembered.

```bash
sed -n '1,4p' .aiws/memory-bank/DIGEST.md     # counts line + first entries
aiws memory digest --check                    # non-zero when it drifted
```

- No bank, no `DIGEST.md`, or `accepted=0`: say so in one line and carry on. The
  bank is optional and non-canonical; a missing hot layer is never a blocker.
- Stale or inconsistent (its counts disagree with the bank): report the numbers
  and the repair (`aiws memory digest --write`). Never "fix" it by editing.
- Never copy its text into a second file: it is a projection, and the copy would
  be a second truth.

**Then search for depth.** The hot layer is budgeted to one line per entry, so it
is a pointer, not the bank. At session start, or before designing anything that
touches an area you have not seen this session, browse the full bank:

```bash
aiws memory search --kind rule          # durable rules of this workspace
aiws memory search --kind decision      # prior decisions
aiws memory search <keyword> [<more>]   # all keywords must match (AND)
```

Then read the hits that matter:

```bash
aiws memory read rule/evidence.md
```

`aiws memory read` returns the entry with `content_sha256` and `updated`; use
those when a decision must be pinned in evidence. A `NOT_FOUND` answer means
"no bank or no match yet" — it is not an error to fix.

## Layout and kinds

| Path | Kind |
|---|---|
| `architecture.md`, `progress.md` (root files only) | `architecture`, `progress` |
| `project/<name>.md` | `project` |
| `rule/<name>.md` | `rule` |
| `change/<name>.md` | `change` |
| `decision/<topic>/<file>.md` | `decision` |
| anything else | `other` |

## Write at change close

`aiws memory record` is the single bounded write entry. It writes only
`.aiws/memory-bank/**`, never `.aiws/core/**`, and it proves its binding from the
workspace instead of trusting a flag:

- HEAD must be on `change/<id>` and that change must exist in Core as `active`;
- if the change is goal-linked, the goal's `scope.write_paths` must cover
  `.aiws/memory-bank`.

Anything else is `BLOCKED` and nothing is written.

```bash
# on change/<id>, canonical change active, writing from a file
aiws memory record --kind rule --slug evidence-discipline \
  --title "<short title>" --summary "<one sentence>" \
  --body-file .aiws/tmp/body.md

aiws memory record --kind decision --topic release --slug <slug> ...
aiws memory record --patch decision/release/<file>.md --title ... --summary ... --body-file ...
aiws memory record --discard rule/obsolete.md
```

## Refresh the hot layer

`.aiws/memory-bank/DIGEST.md` is the budgeted hot layer of the reviewed layer
(`status: accepted` only). It is a projection, not a second truth: it never gates
by itself, and hand-editing it is a gate violation.

Nothing injects it for you — no daemon, no extension, no provider hook. Reading it
on the first turn is a **procedure the session performs** (`ws-preflight`,
`ws-memory`), not something the runtime delivers. That is why the first-turn read
is stated as a step with a quotable output instead of a wish.

```bash
aiws memory digest              # print the projection; touches nothing
aiws memory digest --check      # compare it with the file; non-zero on drift
aiws memory digest --write      # regenerate it (same binding proof as record)
```

`--write` writes exactly that one file and requires the same attribution as
`memory record`. Budgets are constants, not flags: the accepted corpus must fit
`MEMORY_ACCEPTED_CORPUS_MAX_CHARS` (an over-budget corpus is `budget_exceeded`,
never a silent truncation), the file must fit `MEMORY_DIGEST_MAX_CHARS` with
honest `dropped` counts, and each entry contributes a bounded body. Entries
without `status:` are counted as `unversioned` and never projected; candidates
are counted and excluded unless you ask for them in a read-only view.

Refresh the hot layer in the same breath as promoting an entry to `accepted`:
`npm run check:memory` re-derives it independently and fails closed when it is
missing, stale, or hand-edited, and the repair is always `aiws memory digest
--write`.

What `record` guarantees:

- entries are written as `status: candidate`; promotion to `accepted` is a human
  edit under git review, and `check:memory` goes red while a candidate's owning
  change is already `completed`;
- the write is atomic and identical content is a no-op duplicate (`action:
  duplicate`, no second entry);
- a different entry at the same reference is `CONFLICT` — read it and use
  `--patch`;
- `--patch` / `--discard` are guarded by the `sha256` recorded in the entry; a
  body changed outside the command is `CONFLICT`, so re-read with
  `aiws memory read` and retry;
- secret-like content is refused as `SECRET_DETECTED` and nothing is written;
- allowed kinds are `decision` (needs `--topic`), `project`, `rule`, `change`.
  `architecture.md` / `progress.md` are curated singletons: edit them by hand and
  run `check:memory` afterwards.
- `--run <id>` / `--session <id>` are optional provenance, supplied explicitly.

Hand editing remains the review path (promote a candidate, refresh
`progress.md`). Do not hand-edit the body of an entry recorded by the command:
that breaks the recorded `sha256` and `check:memory` fails. Re-record or
`--patch` instead.

## Hard boundaries on the write side

- `--body-file` must resolve inside the workspace root. An absolute path or a `../`
  escape is refused as `PATH_TRAVERSAL`, and nothing is written. Reading a body from
  outside the repo is not what the command is for.
- `--run` and `--session` must match `[A-Za-z0-9][A-Za-z0-9._:-]{0,127}`. A value
  carrying a newline would inject its own frontmatter fields (`status: accepted`,
  `sha256: ...`) into the entry, which is how a candidate silently becomes accepted.
- An entry must not repeat a frontmatter field. The parser is last-wins, so a
  duplicate is how a forged `status:` survives a re-read; `check:memory` fails red.
- `--patch` and `--discard` only reach entries whose `change:` equals the change bound
  to the current branch: the write entry is scoped to the change that produced the
  note. Touching another change's entry returns `CONFLICT`. Entries with no `change:`
  field (hand-written history) stay manually maintainable.

## Entry format

```markdown
---
title: <short title>
summary: <one sentence, <= 300 characters>
kind: rule
status: candidate
change: <change-id>
created: YYYY-MM-DD
updated: YYYY-MM-DD
sha256: <sha256 of the trimmed body>
---

## <Section>

- <fact, with the source change id or artifact path>
```

Entries that predate `record` may omit `status`/`change`/`sha256`; the checker
keeps accepting them, and a `--patch` adds the sha on the next write.

## Rules

- Facts only. No plans, no optimism, no "should work".
- Never store secrets, tokens, credentials or private keys.
- Never cite a removed legacy command or artifact as current behavior; a line
  that mentions one must say so explicitly.
- Do not duplicate canonical state; link to `.aiws/core` records instead.
- Do not record a changelog or a task list — one entry per durable decision,
  rule or project fact.
- When the bank disagrees with canonical state, canonical wins — fix the entry.

## Verify

```bash
npm run check:memory
```
