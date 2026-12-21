# Quality Review — pwa-prompt-filter-v2 (behavior/regression only)

Scope: `web/src/lib/stores/utils.ts` (`isPromptLike` +1 rule) + 4 unit tests in `clean-terminal.test.ts`.
Branch: `change/pwa-prompt-filter-v2`. PROB-001 follow-up; v1 (`dc306d8`) missed mid-line prompt shapes.
This is behavior/regression review ONLY — no spec/gate findings (spec review covers those).
Tests were NOT rerun per task constraints; test evidence below is reported, not verified.

Change under review:
```ts
// v2 中段形态（PROB-001）：真 starship 空闲行把 relay-run-<uuid> 放行中，须凭 uuid +（行内字形 ❯/➜/› 任一处或日期时间）才算 prompt；裸子串仍不算（F-1 锁）。
if (/relay-run-[0-9a-f-]{8,}/.test(t) && (/[❯➜›]/.test(t) || /\d{4}-\d{2}-\d{2} \d{2}:\d{2}/.test(t))) return true;
```

## Findings

- [Warning/QUALITY] FP-1 — generic datetime clause can swallow legit log lines. Any normal line containing `relay-run-<hex-ish 8+>` AND `YYYY-MM-DD HH:MM` (e.g. `run relay-run-6f2b… started at 2026-09-20 11:28`, audit/log echoes) is now classified prompt and stripped from the event view by `stripPromptOnlyLines`. Glyph-anywhere sub-clause is low-risk (❯/➜/› rarely appear in normal output); the datetime sub-clause is the FP vector. Partial mitigation exists: `reduce.ts` keeps the `isImportantRunOutput` whole-frame guard from v1 (`if (cleaned.trim() === "" && !isImportantRunOutput(m)) continue`), so a fully-stripped error frame still survives — but a *mixed* frame loses just the FP line silently while the frame itself survives. No test covers that mixed-frame case (see Gaps).
- [Info/QUALITY] FP-2 — F-1 lock holds for the new rule. Bare `relay-run-<uuid>` without glyph/datetime still returns false (new test `uuid 但无字形/日期时间仍非 prompt` locks it, plus `裸 #/%/$ 行非 prompt` re-locks the v1 narrowing). The `[0-9a-f-]{8,}` quantifier is tighter than v1's `\S+` line-start rule and correctly rejects short non-uuid suffixes (e.g. `relay-run-host` contains non-hex chars). Reported evidence: 100 tests pass incl. F-1 lock test (reported, not rerun).
- [Warning/QUALITY] FN-1 — residual false negatives for prompt shapes with neither glyph nor `YYYY-MM-DD HH:MM`. Starship configs without datetime, locale/alternate date formats (`2026/09/20`, time-only, ISO-T), or an info line whose ❯ lives on the *next* line (two-line prompt: info line leaks, ❯ line still caught by the line-tail rule) will still leak into the event view. This is inherent to the chosen conjunction (uuid AND (glyph OR datetime)) and acceptable as a precision-first tradeoff, but it means v2 fixes the observed PROB-001 shape, not the general class.
- [Info/QUALITY] Test shape matches the real-world report. The `真 starship 空闲行` test uses a mid-line uuid + datetime line with no ❯, exercising exactly the datetime sub-clause; the `行中 relay-run- + 行内字形` test covers glyph-anywhere including mid-line (`❯ bar`), which the line-tail anchor could not reach. Comment honestly notes the U+E0B6 powerline glyph is omitted as pure-text equivalent. Minor note: `isPromptLike` trims but does not strip ANSI — real starship lines carry ANSI/powerline escapes; substring regexes still match through them, so no functional gap, but no test feeds an ANSI-wrapped real capture either.
- [Info/REGRESSION] Terminal path source-untouched, shared-predicate widening only. No edits to `applyTerminalEdits` / `stripPromptOnlyLines` call sites or `reduce.ts`; terminal view still retains prompts. Indirect effect only: `collapseDuplicatePromptLines` counts trailing `isPromptLike` lines, so a wider predicate can collapse trailing runs slightly more aggressively — but it keeps the last 2 lines and never strips, so worst case is cosmetic folding, not data loss. Existing terminal-behavior tests unaffected in the diff; reported 100 pass (reported, not rerun).

## Gaps

1. No mixed-frame FP test: a frame with one legit `uuid + datetime` log line plus real output — asserting the legit line's fate (currently stripped) — would pin down FP-1's accepted data-loss boundary.
2. No important-frame guard test for the new rule: a frame that is *only* a `uuid + datetime` line containing an error keyword (e.g. `relay-run-… 2026-09-20 11:28 connection closed`) surviving via `isImportantRunOutput` — would prove the whole-frame guard covers v2-stripped frames.
3. No alternate-datetime FN test pinning the known limitation (e.g. `2026/09/20` + uuid stays unfiltered) — would document FN-1 as accepted rather than accidental.

## Next

- Accept v2 as-is if FP-1's log-line collision is deemed rarer than the PROB-001 spam it fixes; optionally add Gap 1+2 as lock tests in a follow-up to make the tradeoff explicit.
- If FP reports arrive (legit timestamped session lines disappearing from event view), tighten the datetime clause (e.g. require starship-adjacent context or powerline/ANSI markers) rather than broadening it.
- If new prompt shapes leak (FN-1), extend with observed-shape tests first (same pattern as v2: failing-shape test + F-1 lock intact), keeping the uuid-conjunction precision bar.

Verdict: no Critical quality/regression blockers found in the diff; two Warnings (FP-1 generic-datetime swallow, FN-1 residual shapes) are accepted-tradeoff class, documented above with test gaps for follow-up.
