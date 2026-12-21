## unit
 Test Files  5 passed (5)
      Tests  100 passed (100)
   Start at  11:43:55
   Duration  392ms (transform 74%, import 11%, tests 11%, worker 4%)

## build
✓ built in 2.57s
precache  5 entries (423.92 KiB)
## probe (ground-truth classification, run 11:4x before cleanup)
real prompt "6f2b3d74-…  inux 2026-09-20 11:28 relay-run-6f2b… inux 2026-09-20 11:28 " => true
log ref "connecting to relay-run-6f2b3d74 host" => false
stripPromptOnlyLines(real + "\nhello world") => "hello world"
