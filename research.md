# TeaTab research and decisions

## 2027-01-02 · Milestone 7

- Publish the tested installer after merging. Without a publisher certificate, retain manual upgrades. Verify both directions against the published v0.3.0 binary.

- The [five-browser comparison](https://github.com/kimo10000/TeaTab/actions/runs/53221135737) had stable CPU counters for only 143 of 200 intervals. Match PID and creation time across the entire tree. Withhold partial totals.
- Reuse kernel and user times already read for the toolbar. Collect individual CPU samples only while the manager is open. WebView2 can share renderers across tabs, so display process-tree totals.
- A modeless dialog posts tab identity and row revision to the owner. Reject stale commands so a Resume cannot become a Restore. Process bulk requests serially to allow cancellation.
- Match [associated frames](https://learn.microsoft.com/en-us/microsoft-edge/webview2/reference/win32/icorewebview2processextendedinfo) against stable controllers and process identities. Require one main frame. Sample only foreground input timing. Whole-tree changes after unloading include unrelated work.

## 2027-01-02 · Milestone 6

- Without a publisher certificate, release v0.3.0 unsigned. Verify the tag, asset digest and public download.

- [GitHub release assets](https://docs.github.com/en/rest/releases/assets) include a digest. It detects a mismatched file. Require [Windows trust](https://learn.microsoft.com/en-us/windows/win32/api/wintrust/nf-wintrust-winverifytrust) and the running app’s exact signing certificate for publisher continuity.
- Sign the app, [setup and uninstaller](https://jrsoftware.org/ishelp/topic_setup_signtool.htm) together. A changed certificate needs a manual upgrade. Preserve existing desktop shortcuts.
- Compare fresh and reopened profiles. A fresh directory still shares operating system caches.

## 2027-01-01 · Milestone 5

- Publish v0.2.0 as a separate release. Preserve v0.1.0 for rollback and verify both installer hashes during compatibility tests.
- Save cosmetic and update choices under the existing writer lock in a separate file. The v0.1.0 settings parser rejects extra keys.
- Compare two background slots on the same selections. Count each hit before learning. Use the last 128 transitions and break ties by recency. Measuring both policies without prefetch avoids extra requests and interference with live protections.
- Fetch [EasyList and EasyPrivacy](https://easylist.to/) through Windows HTTPS only on request or opted-in refresh. Compile off the UI thread. Wait for saved rules before the first page, then refresh in the background. Limit page changes to matching class and ID selectors in a fixed style.

## Milestones 3 and 4

- Verify the single EXE and the signed [Evergreen bootstrapper](https://learn.microsoft.com/en-us/microsoft-edge/webview2/concepts/distribution). Use a static C runtime. Keep [WebView2 passwords](https://learn.microsoft.com/en-us/microsoft-edge/webview2/reference/win32/icorewebview2settings4) and private storage separate. Save profile writes under a lock and sync before renaming.
- Apply [adblock-rust](https://crates.io/crates/adblock/0.14.0) after activity classification. Restrict responses to eligible subresources. Keep unload vetoes intact.

## Milestones 1 and 2

- Compare [whole process trees](BENCHMARKS.md) and visible viewports. Check PID reuse and separate commit, resident memory and lazy tabs.
- Track navigation IDs and committed addresses independently. Preserve drafts and defer background startup URLs.
- Confirm [suspension](https://learn.microsoft.com/en-us/microsoft-edge/webview2/reference/win32/icorewebview2_3) before closing. Check identity, interaction, controls including shadow DOM and storage. Retain title, URL and scroll coordinates. Never replay POST. Use one candidate per tick, a 60-second retry, 10% hysteresis and two minutes of post-restore protection.
