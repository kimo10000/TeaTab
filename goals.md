# TeaTab goals

## 2026-12-31 · Milestone 1

Build an everyday Windows 10/11 x64 browser with low overhead when many tabs are open. The first decision is whether a native shell with a shared Evergreen WebView2 environment is a viable base. The [full spec](SPEC.md) records later work.

### Acceptance

- Launch the branded native window without a page renderer. Enter a URL or search, navigate, reload, switch and close ten tabs and verify the process tree exits.
- Show memory in the window. Compare TeaTab and Edge using 0, 1 and 10 content pages, isolated profiles and repeated measurements. Preserve raw CPU and private working set readings, separated by process group.
- Pass formatting, strict Clippy, tests and release build on Windows. Drive the executable, inspect screenshots, verify handling of failures and review the results.
- Document SmartScreen behavior, login limitations and [account-dependent checks](TESTING.md). Never claim a sign-in or protected playback result without completing that step.
- Stop for owner review after this milestone. No release publication, signing or further milestones in this change.

### Out of scope

Tab eviction, budgets, history and bookmark UI, password saving, permissions UI, ad filtering, prediction, packaging and updates follow in later milestones. Percentage targets remain hypotheses until representative workloads support them.
