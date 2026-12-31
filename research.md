# TeaTab research and decisions

## 2026-12-31

- The [Gunwale reference](https://github.com/Hansolox80/gunwale) uses Wry and an embedded web interface. A Linux launch of v1.0.0-beta.8 opened a window but network lookups failed. The Windows shell is independent because its toolbar and website trust boundary need different designs.
- [Windows preflight](https://github.com/kimo10000/TeaTab/actions/runs/52934761509) found x64 MSVC, Edge 159 and WebView2 158 on the hosted Windows runner. Use the version of windows-rs required by webview2-com 0.39.1 to avoid duplicate COM types.
- [First launch](https://github.com/kimo10000/TeaTab/actions/runs/52935411095) failed despite a passing release build. Explicitly converting the icon to premultiplied BGRA, improving shutdown and adding diagnostics preceded a passing native launch. The original run did not isolate a single cause. Keep executable launch checks.
- [Initial complete run](https://github.com/kimo10000/TeaTab/actions/runs/52935829857) exercised native controls and identical loopback documents. Use [the measurement protocol](BENCHMARKS.md). Empty TeaTab has no engine and Edge has a blank document. Keep that comparison separate.
- Google authentication can be refused in embedded views. A rendered login form cannot demonstrate success. Keep account and subscription checks manual and credentials outside CI.
- Run 52935829857 reported 7.12, 60.56 and 172.84 MiB private working set for TeaTab at 0, 1 and 10 local pages. Edge recorded 178.05, 156.71 and 268.43 MiB. The 1-to-10 increases were 112.28 and 111.72 MiB respectively. The difference is mainly baseline overhead. This does not establish a per-page advantage.
- Independent review reproduced all 17 means from 919 raw rows. Edge lost 23 process observations in ten intervals. Exclude intervals with changed membership from CPU means, count those exclusions and retain all RAM samples. Align window bounds and record actual page dimensions in future runs.
