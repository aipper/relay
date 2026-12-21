# quality-review.md — pwa-same-origin-default (Req WEB-065)

Scope: `web/src/lib/stores/utils.ts` (`inferDefaultApiBaseUrl`) + `web/src/lib/stores/utils.test.ts` (5 new tests).
Evidence referenced: `.aiws/changes/pwa-same-origin-default/evidence/verify.md` (test:unit 105 passed, build success).
Method: diff review only — no code edits, no test/build runs (per task constraints).

## Verdict: PASS — no blocking issues, no fix items required

## Findings (high → low)

### [HIGH] Behavior change is exactly the requirement, no regression for existing users — OK
- Old logic: reconstruct `proto://host:8787` unless page was already on `:8787` (then `origin`).
- New logic: always `window.location.origin`; SSR/no-window fallback `http://127.0.0.1:8787` preserved.
- Users on `:8787`: identical output (`origin`) — no change.
- Users on other ports (e.g. `:28080` reverse-proxy/docker mapping): now same-origin instead of forced `:8787` — this IS the WEB-065 fix.
- Custom-server users preserved: `relay-store.svelte.ts` constructor still restores `relay.baseUrl` / `relay.useCustomServer` from localStorage (lines 183–186), and `connect()` still prefers `customBaseUrl` when set (line 455). `inferDefaultApiBaseUrl` itself never touches localStorage (locked by test). No action needed.

### [MEDIUM] SSR guard correct — OK
- `typeof window === "undefined" || !window.location?.origin` covers: SSR (no window), window without location (test stubs), empty-string origin (falsy → fallback). Optional chaining matches existing codebase style. No action needed.

### [MEDIUM] ws/wss derivation follows origin correctly — OK
- `toWsBase` untouched: `http:`→`ws:`, `https:`→`wss:`, strips one trailing `/`. `location.origin` never has a trailing slash and always carries the page scheme, so `https` page → `wss` (no mixed-content warning), `http` page → `ws`. Both paths covered by tests. No action needed.

### [MEDIUM] Test coverage adequate for the changed function — OK
- 5 tests cover: arbitrary port (`:28080`), `:8787` same-origin, `https` origin + `wss` derivation, `http`→`ws` derivation, no localStorage read/write. Each maps to an acceptance-relevant behavior. No action needed.

### [LOW] `file://` / opaque origin yields `"null"` string (truthy, bypasses guard) — accepted, optional hardening
- `new URL("file:///x").origin === "null"` (string). If the PWA were ever opened via `file://`, the function would return `"null"` as base URL. In practice the PWA is always served over http(s) (dev server, docker, reverse proxy), so this path is unreachable in supported deployments. Optional (non-blocking): `if (!origin || origin === "null") return fallback`. Leaving as-is is acceptable for the finish gate.

### [LOW] SSR/empty-origin fallback branch has no dedicated test — accepted
- The fallback line is trivial and preserves pre-existing behavior; the 5 tests lock all new behavior. An extra test for the fallback would be nice-to-have but is not required to gate. No action needed.

### [LOW] No AI-slop — OK
- New function is 3 lines, no wrapper/adapter/factory, no fake or restated comments, no over-defensive checks beyond the one falsy guard (justified: SSR + stubbed window). Test names in Chinese match the file's existing style; `afterEach(vi.unstubAllGlobals)` is correct hygiene. No action needed.

## Scope check: no unrelated code touched — OK
- `git diff HEAD --stat`: only `utils.ts` (7 lines changed), `utils.test.ts` (+40), and `.aiws/requirements/requirements-issues.csv` (+1 WEB-065 row, legitimate change-process metadata).
- Prompt-filter code in the same file (`isPromptLike`, `stripPromptOnlyLines`, `collapseDuplicatePromptLines`, `mergeOutputFrames`, etc.) has zero diff hunks — untouched, confirmed.
- `toWsBase`, `fetchWithTimeout`, and all other exports untouched.

## Fix items
None. No code changes requested by this review.
