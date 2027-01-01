# TeaTab research and decisions

## 2027-01-01 · Milestone 4

- Match the first public tag to Cargo version 0.1.0. Only the authorized main merge can publish the tested setup EXE. Verify the anonymous download against the installer digest.
- Share a lazy [adblock-rust](https://crates.io/crates/adblock/0.14.0) engine across the window's controllers. Compile bundled network rules only on eligible traffic. Drop the engine when disabled. This avoids subscriptions and background work in the first build.
- Observe the original request for unloading first, then evaluate filters within the same [WebResourceRequested](https://learn.microsoft.com/en-us/microsoft-edge/webview2/how-to/webresourcerequested) handler. Check source kind, method and top-level address before issuing a local response. Preserve unload vetoes, SmartScreen and the host boundary.
- Measure two matched pairs in opposite order with the same installed executable. Both modes retain request hooks. See [benchmarks](BENCHMARKS.md) for scope.

## 2027-01-01 · Milestone 3

- Keep bookmark edits explicit. Recheck the committed address after the menu closes. Escape page titles and menu mnemonics. Use bounded, versioned files with a [writer lock](https://doc.rust-lang.org/std/fs/struct.File.html#method.try_lock), sync and [rename](https://doc.rust-lang.org/std/fs/fn.rename.html) to preserve previous data on failure.
- Separate [private controllers](https://learn.microsoft.com/en-us/microsoft-edge/webview2/reference/win32/icorewebview2controlleroptions) and temporary folders isolate windows. Use [WebView2 passwords](https://learn.microsoft.com/en-us/microsoft-edge/webview2/reference/win32/icorewebview2settings4) so no credential enters application storage. Require matching secure origins for a grant.
- Store bounded local history and settings separately. A single writer marks the opt-in session dirty before navigation. Recover manually after a crash to prevent reload loops.
- A [signed Evergreen bootstrapper](https://learn.microsoft.com/en-us/microsoft-edge/webview2/concepts/distribution) inside a per-user installer and a statically linked C runtime allow a single download while keeping the engine up to date.

## 2026-12-31 · Milestone 1

- [Windows baseline](https://github.com/kimo10000/TeaTab/actions/runs/52973259451) averaged 6.98, 61.06 and 172.93 MiB at 0, 1 and 10 pages. See [benchmarks](BENCHMARKS.md) for definitions. Check PID creation order, exclude incomplete CPU intervals and validate visible viewports.
- [Navigation events](https://learn.microsoft.com/en-us/microsoft-edge/webview2/concepts/navigation-events) can omit starts on fragment changes. Use navigation IDs for loading and the engine's source for committed addresses. Keep drafts when navigation fails.

## 2027-01-01 · Milestone 2

- Preserve the last active startup URL. Defer other requests to selection. Keep an explicit fully loaded comparison to avoid overstating memory savings.
- [WebView2 suspension](https://learn.microsoft.com/en-us/microsoft-edge/webview2/reference/win32/icorewebview2_3) is best effort and requires a hidden view. Check the callback and runtime status. Use request IDs for late results. Resume conservatively when status is uncertain.
- Use the existing two-second memory tick, one LRU candidate per tick, a 60-second retry delay and 10% budget hysteresis. Never substitute commit for private resident memory.
- Use [controller Close](https://learn.microsoft.com/en-us/microsoft-edge/webview2/reference/win32/icorewebview2controller#close) only after suspension, activity and identity checks. Set 30-minute balanced and five-minute eco deadlines with a two-minute cooldown. A budget alone cannot discard a page.
- A [shadow-aware DOM search](https://chromium.googlesource.com/chromium/src/+/refs/heads/main/third_party/blink/renderer/core/inspector/inspector_dom_agent.cc) checks hidden controls. Isolated evaluation checks user activation, session storage and layout. Keep only the URL, title and scroll coordinates. Do not replay POST, history or scripts.
- Use [Windows physical memory readings](https://learn.microsoft.com/en-us/windows/win32/api/sysinfoapi/ns-sysinfoapi-memorystatusex) for automatic targets. The 64 MiB steps reduce sensitivity to small fluctuations. Keep LRU and explicit timeouts independent of missing data.
- See [measurements](BENCHMARKS.md) for completed controls and public comparisons.
