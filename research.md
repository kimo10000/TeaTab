# TeaTab research and decisions

## 2026-12-31

- A recycled parent PID added an unrelated build tool to Edge. Validate creation order on every link before sampling or checking exit. The original 927-row baseline had no such links.

- The [Gunwale reference](https://github.com/Hansolox80/gunwale) uses Wry and an embedded web interface. A Linux launch of v1.0.0-beta.8 opened a window but network lookups failed. The Windows shell is independent because its toolbar and website trust boundary need different designs.
- [Windows preflight](https://github.com/kimo10000/TeaTab/actions/runs/52934761509) found x64 MSVC, Edge 159 and WebView2 158 on the hosted Windows runner. Use the version of windows-rs required by webview2-com 0.39.1 to avoid duplicate COM types.
- [First launch](https://github.com/kimo10000/TeaTab/actions/runs/52935411095) failed despite a passing release build. Explicitly converting the icon to premultiplied BGRA, improving shutdown and adding diagnostics preceded a passing native launch. The original run did not isolate a single cause. Keep executable launch checks.
- [Initial complete run](https://github.com/kimo10000/TeaTab/actions/runs/52935829857) exercised native controls and identical loopback documents. Use [the measurement protocol](BENCHMARKS.md). Empty TeaTab has no engine and Edge has a blank document. Keep that comparison separate.
- Google authentication can be refused in embedded views. A rendered login form cannot demonstrate success. Keep account and subscription checks manual and credentials outside CI.
- [Milestone 1](https://github.com/kimo10000/TeaTab/actions/runs/52973259451) averaged 6.98, 61.06 and 172.93 MiB at 0, 1 and 10 pages. Edge averaged 174.10, 163.88 and 273.59 MiB. Most of the difference came from baseline overhead.
- Independent review reproduced all 17 means from 919 raw rows. Edge lost 23 process observations in ten intervals. Exclude intervals with changed membership from CPU means, count those exclusions and retain all RAM samples. Align window bounds and record actual page dimensions in future runs.
- [Run 52937531166](https://github.com/kimo10000/TeaTab/actions/runs/52937531166) reported 984×561 and 1020×720 for the same ten-page TeaTab window. Replaying the fixture showed that a hidden page could overwrite the size. Report on visibility changes too and validate dimensions against the native window.
- [WebView2 navigation events](https://learn.microsoft.com/en-us/microsoft-edge/webview2/concepts/navigation-events) can omit NavigationStarting on fragment changes. Use navigation IDs for live loading state and the engine's source for committed addresses. Store the requested URL directly only while waiting for the first view.
- [Run 52972566883](https://github.com/kimo10000/TeaTab/actions/runs/52972566883) changed pages on Back but kept the previous address while the edit control had focus. Explicit navigation commands now end that edit so the native field follows the page.

## Milestone 2

- Preserve the last active startup URL. Defer other requests to selection. Keep an explicit fully loaded comparison to avoid overstating memory savings.
- [WebView2 suspension](https://learn.microsoft.com/en-us/microsoft-edge/webview2/reference/win32/icorewebview2_3) is best effort and requires a hidden view. Check the callback and runtime status. Use request IDs for late results. Resume conservatively when status is uncertain.
- Use the existing two-second memory tick, one LRU candidate per tick, a 60-second retry delay and 10% budget hysteresis. The initial thresholds are tunable defaults. Never substitute commit for private resident memory.
