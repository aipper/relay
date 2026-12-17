---
name: e2e-playwright
description: Set up, write, and speed up Playwright end-to-end tests, including storageState reuse and flake control. Use when adding E2E coverage, when E2E runs are too slow, or when a test is flaky.
---

# e2e-playwright

Practical Playwright practice for this workspace. Unit and integration tests
belong to the normal test suite; this skill covers browser-level journeys.

## When to use

- a critical user journey needs real-browser coverage
- an E2E suite exists but is slow, flaky, or unmaintained
- authentication or multi-step state must be reused across tests

Prefer the smallest test that can fail: a unit or contract test is better when
it can catch the same regression.

## Setup

- Playwright lives with the project's dev dependencies; E2E specs are a
  separate directory from unit tests.
- Configure projects for the browsers actually supported; do not run all
  browsers by default in local loops.
- Trace on first retry, screenshot on failure, video only when needed.
- Keep base URL and credentials in environment configuration, never in specs.

## Authentication and state

- Perform the login once in a setup project, save `storageState`, and reuse it
  in dependent projects.
- Prefer API-based login (`request` context) over driving the login UI for
  every spec.
- State files are artifacts: keep them out of version control.

## Speed

- Reuse `storageState`, avoid re-login per test.
- Group balanced work across workers; do not parallelize tests that share
  mutable backend state.
- Replace "wait for the page to settle" sleeps with locator-based waits.
- Run the narrow spec while developing; the whole suite in the gate.

## Flake control

- No arbitrary sleeps. Wait for the user-visible condition, not for time.
- Scope locators to a semantic root (`getByRole`, `getByLabel`); avoid deep
  CSS chains and index-based selectors.
- A flaky test is a bug: reproduce it, record the trace, and fix the cause.
  Quarantining without a tracked task is not a fix.
- Deterministic data: each run creates and cleans its own fixtures.

## Reporting

Record for each E2E addition:

```text
Journey:   <name>
Spec:      <path>
Stability: <passes observed / runs>
Runtime:   <seconds, serial and parallel>
Gate:      <command -> exit code>
```

## Completion

- The journey is covered by a spec that fails when the behavior breaks, runs
  deterministically, and is wired into the repository's gate chain.
