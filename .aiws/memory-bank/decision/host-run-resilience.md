---
title: Host Run Resilience
created: '2026-09-21T06:36:36.456Z'
updated: '2026-09-21T06:36:36.457Z'
summary: >-
  host-run-resilience交付: SRV-001 server心跳超RELAYHOSTOFFLINESTALESECS(60s)标stale, 未知/stale run input回410(JSON reason),
  正常204不变; HST-024 scripts/hostd-keepalive.sh+relay-hostd.service+docs/deploy.md, se...
---
host-run-resilience交付: SRV-001 server心跳超RELAY_HOST_OFFLINE_STALE_SECS(60s)标stale, 未知/stale run input回410(JSON reason), 正常204不变; HST-024 scripts/hostd-keepalive.sh+relay-hostd.service+docs/deploy.md, server离线WARN; WEB-076 PWA经postRunInput集中处理410, 死会话横幅+一键新建复用rpc.run.start。验证: cargo test 13过/build成功/Playwright dead-session 4/4+desktop 37过。经验: validator要求proposal Req_ID单值(多ID放Contract_Row); CSV须CRLF; plan每步须含反引号/命令/路径(>=5/8); TestDB:N/A豁免写proposal。
