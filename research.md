# TeaTab research and decisions

## 2027-01-01 · Milestone 3

- Start with explicit bookmarks. The existing navigation guard validates web addresses, the native popup isolates controls from page content and each profile can own its own file. Keep visit recording separate.
- Use a bounded UTF-8 list for the first increment. Avoid another runtime or database dependency for a small, manually edited collection. Read the current list under a [nonblocking writer lock](https://doc.rust-lang.org/std/fs/struct.File.html#method.try_lock), sync a sibling file and [rename it](https://doc.rust-lang.org/std/fs/fn.rename.html) only after success. Keep the format versioned for future migration.
- WebView2 provides the committed URL separately from the editable field. Recheck it after the native menu closes. Treat titles as untrusted text, strip control characters and escape menu mnemonics.

- Separate [private controllers](https://learn.microsoft.com/en-us/microsoft-edge/webview2/reference/win32/icorewebview2controlleroptions) and temporary folders isolate windows. Use [WebView2 passwords](https://learn.microsoft.com/en-us/microsoft-edge/webview2/reference/win32/icorewebview2settings4) so no credential enters application storage. Require matching secure origins for a grant.
- Store bounded local history and settings separately. A single writer marks the opt-in session dirty before navigation. Recover manually after a crash to prevent reload loops.
- A [signed Evergreen bootstrapper](https://learn.microsoft.com/en-us/microsoft-edge/webview2/concepts/distribution) inside a per-user installer and a statically linked C runtime allow a single download while keeping the engine up to date.

## 2026-12-31 · Milestone 1

- [Windows baseline](https://github.com/kimo10000/TeaTab/actions/runs/52973259451) averaged 6.98, 61.06 and 172.93 MiB at 0, 1 and 10 pages. See [benchmarks](BENCHMARKS.md) for definitions. Check PID creation order, exclude incomplete CPU intervals and validate visible viewports.
- [Navigation events](https://learn.microsoft.com/en-us/microsoft-edge/webview2/concepts/navigation-events) can omit starts on fragment changes. Use navigation IDs for loading and the engine's source for committed addresses. Keep drafts when navigation fails.
- A loaded authentication page cannot establish sign-in. Keep credentials outside automation.

## 2027-01-01 · Milestone 2

- Preserve the last active startup URL. Defer other requests to selection. Keep an explicit fully loaded comparison to avoid overstating memory savings.
- [WebView2 suspension](https://learn.microsoft.com/en-us/microsoft-edge/webview2/reference/win32/icorewebview2_3) is best effort and requires a hidden view. Check the callback and runtime status. Use request IDs for late results. Resume conservatively when status is uncertain.
- Use the existing two-second memory tick, one LRU candidate per tick, a 60-second retry delay and 10% budget hysteresis. Never substitute commit for private resident memory.
- Use [controller Close](https://learn.microsoft.com/en-us/microsoft-edge/webview2/reference/win32/icorewebview2controller#close) only after suspension, activity and identity checks. Set 30-minute balanced and five-minute eco deadlines with a two-minute cooldown. A budget alone cannot discard a page.
- A [shadow-aware DOM search](https://chromium.googlesource.com/chromium/src/+/refs/heads/main/third_party/blink/renderer/core/inspector/inspector_dom_agent.cc) checks hidden controls. Isolated evaluation checks user activation, session storage and layout. Keep only the URL, title and scroll coordinates. Do not replay POST, history or scripts.
- Use [Windows physical memory readings](https://learn.microsoft.com/en-us/windows/win32/api/sysinfoapi/ns-sysinfoapi-memorystatusex) for automatic targets. The 64 MiB steps reduce sensitivity to small fluctuations. Keep LRU and explicit timeouts independent of missing data.
- [Windows controls run](https://github.com/kimo10000/TeaTab/actions/runs/53022056871) confirmed a 1984 MiB target, a 512 MiB override and protected-site resume. See [measurements](BENCHMARKS.md) for public comparisons and exclusions.
