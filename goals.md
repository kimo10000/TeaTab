# TeaTab goals

## 2026-12-31 · Milestone 2

Begin with lazy startup, visible tab state, least recently used background suspension, explicit resume and an optional process-tree RAM budget. Keep controls local to each session.

### Acceptance for this increment

- With ten startup URLs, load only the selected document. Activating a waiting tab loads that URL exactly once. Closing a waiting tab sends no request.
- Never suspend the selected page. Skip loading, protected and audible views. If an activity check fails, leave the page alone. Treat Windows runtime confirmation as the source of truth.
- Resume in place. Keep the active document intact across late completions, failed requests and index changes. Confirm the page becomes visible without a second document request.
- Keep fully loaded benchmarks separate. Retain the complete Milestone 1 Windows workflow and add live lifecycle checks.
- Exercise count limits, cooldowns, unavailable memory and soft budget thresholds. Keep the actual memory reading visible.

### Remaining work

Automatic budget sizing, deeper activity protection, safe unloading, recovery and broader measurements remain open. A future unload can lose forms, media position, page scripts and navigation history. Do not implement automatic destruction until the protections and recovery limits have been verified. No Milestone 3 features or release publication.

## 2026-12-31 · Milestone 1 (accepted)

Build an everyday Windows 10/11 x64 browser with low overhead when many tabs are open. The first decision is whether a native shell with a shared Evergreen WebView2 environment is a viable base. The [full spec](SPEC.md) records later work.

### Acceptance

- Launch the branded native window without a page renderer. Enter a URL or search, navigate, reload, switch and close ten tabs and verify the process tree exits.
- Show memory in the window. Compare TeaTab and Edge using 0, 1 and 10 content pages, isolated profiles and repeated measurements. Preserve raw CPU and private working set readings, separated by process group.
- Pass formatting, strict Clippy, tests and release build on Windows. Drive the executable, inspect screenshots, verify handling of failures and review the results.
- Document SmartScreen behavior, login limitations and [account-dependent checks](TESTING.md). Never claim a sign-in or protected playback result without completing that step.
- Owner review completed. The [Windows verification run](https://github.com/kimo10000/TeaTab/actions/runs/52973259451) passed.

### Outside Milestone 1

Tab eviction, budgets, history and bookmark UI, password saving, permissions UI, ad filtering, prediction, packaging and updates follow in later milestones. Percentage targets remain hypotheses until representative workloads support them.
