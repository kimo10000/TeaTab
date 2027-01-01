# TeaTab research and decisions

## 2026-12-31

- A recycled parent PID added an unrelated build tool to Edge. Validate creation order on every link before sampling or checking exit. The original 927-row baseline had no such links.
- [Windows preflight](https://github.com/kimo10000/TeaTab/actions/runs/52934761509) found x64 MSVC, Edge 159 and WebView2 158 on the hosted Windows runner. Use the version of windows-rs required by webview2-com 0.39.1 to avoid duplicate COM types.
- Google authentication can be refused in embedded views. A rendered login form cannot demonstrate success. Keep account and subscription checks manual and credentials outside CI.
- [Milestone 1](https://github.com/kimo10000/TeaTab/actions/runs/52973259451) averaged 6.98, 61.06 and 172.93 MiB at 0, 1 and 10 pages. Edge averaged 174.10, 163.88 and 273.59 MiB. Most of the difference came from baseline overhead.
- Independent review reproduced all 17 means from 919 raw rows. Edge lost 23 process observations in ten intervals. Exclude intervals with changed membership from CPU means, count those exclusions and retain all RAM samples. Align window bounds and record actual page dimensions in future runs.
- [Run 52937531166](https://github.com/kimo10000/TeaTab/actions/runs/52937531166) reported 984×561 and 1020×720 for the same ten-page TeaTab window. Replaying the fixture showed that a hidden page could overwrite the size. Report on visibility changes too and validate dimensions against the native window.
- [WebView2 navigation events](https://learn.microsoft.com/en-us/microsoft-edge/webview2/concepts/navigation-events) can omit NavigationStarting on fragment changes. Use navigation IDs for live loading state and the engine's source for committed addresses. Store the requested URL directly only while waiting for the first view.
- [Run 52972566883](https://github.com/kimo10000/TeaTab/actions/runs/52972566883) changed pages on Back but kept the previous address while the edit control had focus. Explicit navigation commands now end that edit so the native field follows the page.

## 2027-01-01 · Milestone 2

- Preserve the last active startup URL. Defer other requests to selection. Keep an explicit fully loaded comparison to avoid overstating memory savings.
- [WebView2 suspension](https://learn.microsoft.com/en-us/microsoft-edge/webview2/reference/win32/icorewebview2_3) is best effort and requires a hidden view. Check the callback and runtime status. Use request IDs for late results. Resume conservatively when status is uncertain.
- Use the existing two-second memory tick, one LRU candidate per tick, a 60-second retry delay and 10% budget hysteresis. Never substitute commit for private resident memory.
- Use [controller Close](https://learn.microsoft.com/en-us/microsoft-edge/webview2/reference/win32/icorewebview2controller#close) only after suspension, activity and identity checks. Set 30-minute balanced and five-minute eco deadlines with a two-minute cooldown. A budget alone cannot discard a page.
- A [shadow-aware DOM search](https://chromium.googlesource.com/chromium/src/+/refs/heads/main/third_party/blink/renderer/core/inspector/inspector_dom_agent.cc) checks hidden controls. Isolated evaluation checks user activation, session storage and layout. Keep only the URL, title and scroll coordinates. Do not replay POST, history or scripts.
- Use [Windows physical memory readings](https://learn.microsoft.com/en-us/windows/win32/api/sysinfoapi/ns-sysinfoapi-memorystatusex) for automatic targets. The 64 MiB steps reduce sensitivity to small fluctuations. Keep LRU and explicit timeouts independent of missing data.
- [Windows controls run](https://github.com/kimo10000/TeaTab/actions/runs/53022056871) confirmed a 1984 MiB target, a 512 MiB override and protected-site resume. See [measurements](BENCHMARKS.md) for public comparisons and exclusions.
