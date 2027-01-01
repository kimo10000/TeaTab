# TeaTab research and decisions

## 2027-01-01 · Milestone 6

- Check the [latest public release](https://docs.github.com/en/rest/releases/releases#get-the-latest-release) on demand using the same bounded HTTPS transport as subscriptions. Build the page address from a validated numeric version. Keep unsigned executables outside automatic installation.
- Preserve desktop choices through [setup tasks](https://jrsoftware.org/ishelp/topic_taskssection.htm). Alternate benchmark order to reduce order effects. A fresh profile still shares the operating system cache.

## 2027-01-01 · Milestone 5

- Publish v0.2.0 as a separate release. Preserve v0.1.0 for rollback and verify both installer hashes during compatibility tests.
- Save cosmetic and update choices under the existing writer lock in a separate file. The v0.1.0 settings parser rejects extra keys.
- Compare two background slots on the same selections. Count each hit before learning. Use the last 128 transitions and break ties by recency. Measuring both policies without prefetch avoids extra requests and interference with live protections.
- Fetch [EasyList and EasyPrivacy](https://easylist.to/) through Windows HTTPS only on request or opted-in refresh. Compile off the UI thread. Wait for saved rules before the first page, then refresh in the background. Limit page changes to matching class and ID selectors in a fixed style.

## 2027-01-01 · Milestone 4

- Match the first public tag to Cargo version 0.1.0. Only the authorized main merge can publish the tested setup EXE. Verify the anonymous download against the installer digest.
- Share a lazy [adblock-rust](https://crates.io/crates/adblock/0.14.0) engine across controllers. Drop it when disabled.
- Observe the original request for unloading first, then evaluate filters within the same [WebResourceRequested](https://learn.microsoft.com/en-us/microsoft-edge/webview2/how-to/webresourcerequested) handler. Check source kind, method and top-level address before issuing a local response. Preserve unload vetoes, SmartScreen and the host boundary.
- Measure two matched pairs in opposite order with the same installed executable. Both modes retain request hooks. See [benchmarks](BENCHMARKS.md) for scope.

## 2027-01-01 · Milestone 3

- Keep bookmark edits explicit. Recheck the committed address after the menu closes. Escape page titles and menu mnemonics. Use bounded, versioned files with a [writer lock](https://doc.rust-lang.org/std/fs/struct.File.html#method.try_lock), sync and [rename](https://doc.rust-lang.org/std/fs/fn.rename.html) to preserve previous data on failure.
- Separate [private controllers](https://learn.microsoft.com/en-us/microsoft-edge/webview2/reference/win32/icorewebview2controlleroptions) and temporary folders isolate windows. Use [WebView2 passwords](https://learn.microsoft.com/en-us/microsoft-edge/webview2/reference/win32/icorewebview2settings4) so no credential enters application storage. Require matching secure origins for a grant.
- Store bounded local history and settings separately. A single writer marks the opt-in session dirty before navigation. Recover manually after a crash to prevent reload loops.
- A [signed Evergreen bootstrapper](https://learn.microsoft.com/en-us/microsoft-edge/webview2/concepts/distribution) inside a per-user installer and a statically linked C runtime allow a single download while keeping the engine up to date.

## Milestones 1 and 2

- Compare [whole process trees](BENCHMARKS.md) and visible viewports. Check PID reuse and separate commit, resident memory and lazy tabs.
- Track navigation IDs and committed addresses independently. Preserve drafts and defer background startup URLs.
- Confirm [suspension](https://learn.microsoft.com/en-us/microsoft-edge/webview2/reference/win32/icorewebview2_3) before closing. Check identity, interaction, controls including shadow DOM and storage. Retain title, URL and scroll coordinates. Never replay POST. Use one candidate per tick, a 60-second retry, 10% hysteresis and two minutes of post-restore protection.
