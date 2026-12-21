# verify-before-complete — opencode-serve-sdk

- Date: 2026-09-20
- Gate: `aiws verify-bc` → `ok: all gates passed (tier=strict)`（warn：无 verification.jsonl，legacy evidence 视为通过）
- spec-review: `.aiws/changes/opencode-serve-sdk/review/spec-review.md` — CONDITIONAL，B1/W1/W2 已修，W3（W1/W3 deferred 为已知 warning）、W4（emit 证伪关闭）。
- quality-review: `.aiws/changes/opencode-serve-sdk/review/quality-review.md` — PASS WITH WARNINGS，无 Critical；W2/W4 已修（25 passed）。
- Verify: `cargo test -p relay-hostd` 25 passed / `cargo build -p relay-server -p relay-hostd` 成功 / `fmt --check` clean / `clippy` 无新增警告。
- Action: → commit → finish
