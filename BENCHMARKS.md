# Windows baseline

Build TeaTab in release mode. On a Windows desktop with Edge, WebView2 Evergreen and PowerShell 7.2 or later, run the following from the project root.

```powershell
pwsh -File .\scripts\Measure.ps1
```

The script uses a new temporary profile per browser and case, never an existing Edge user profile. Leave the test browser in the foreground. It checks normal exit before deleting each test profile. The optional `-CaptureWindow` flag saves visible TeaTab client-area screenshots for visual review. Use that option on an unobstructed test desktop only.

## Cases

| Pages | TeaTab | Edge |
|---|---|---|
| 0 | A native empty tab, no WebView | One blank document at `about:blank` |
| 1 | Local page 1 | Local page 1 |
| 10 | Local pages 1–10 | Local pages 1–10 |

Each case has its own loopback server on an ephemeral port. It supplies the same small HTML and CSS, with unique titles. Every document signals the server on load. The test waits for all expected signals. No browser switches disable SmartScreen, isolation, GPU support or sandboxing.

The first round runs TeaTab then Edge. The second reverses the order. Each browser settles for ten seconds after loading. An opening sample establishes a CPU baseline. Five further observations are taken at least 1.1 seconds apart. Use `-Rounds`, `-Samples` and `-SettleSeconds` to extend the run.

After measuring, the ten-page TeaTab case uses native tab controls, checks every window title, navigates through the address bar, tests Back, Forward and Reload, then closes each tab individually. A failure interrupts the run. Inspect the raw samples and logs from interrupted runs before drawing conclusions.

## Measurements

The script follows creating process IDs from the launched PID in Windows raw performance data. A child must have started at or after its parent. Windows can reuse a PID while an older child still records that number. It records the executable, WebView2 descendants and other children separately. Edge's renderers appear under other children. The total already includes every group.

- **Private working set** counts private pages resident in RAM at the sample time. It excludes shared pages. It differs from private committed memory and GPU memory.
- **CPU** is the change in cumulative process CPU time divided by the elapsed counter time and the machine's logical processor count, expressed as a percentage. A new process needs two observations with the same PID and creation counter. The raw file leaves its first CPU value blank. Check the CPU interval count for process churn.
- **Toolbar** uses the Windows process snapshot API and extended memory counters every two seconds. Systems without the newer private working set counter display private commit with a different label. An inaccessible process can temporarily make the reading unavailable.

## Saved files

Every run creates a timestamped subfolder of `measurements`. The Windows workflow saves this folder as the `TeaTab-measurements` artifact.

| File | Contents |
|---|---|
| `environment.json` | OS, processor count, browser versions, settings and TeaTab executable hash |
| `processes.csv` | PID-level counters, timestamps and interval CPU values |
| `totals.csv` | Per-sample totals and process groups |
| `means.csv` | Means across the measured samples and rounds |

This workload measures a settled browser on small local documents. It cannot predict behavior on video, authenticated sites or heavy JavaScript applications. The zero-page baseline compares different startup designs. Runner load, GPU availability, browser builds and background services can all change results.

## Interpreting CPU and viewport results

After the first run, the measurement script began counting both process arrivals and departures. CPU totals are blank if the PID and creation-counter set changes between samples. CPU means cover stable intervals only. Each mean includes its coverage count. Short-lived processes between samples can still be missed, and stable intervals may favor quieter periods. Never infer a CPU ranking from these small runs.

The script places both outer windows in the same desktop work area. Each visible page reports its dimensions in CSS pixels on load, activation and resize. Hidden documents stay silent. The script saves those readings in `viewports.csv` and checks TeaTab's viewport against the client area below the toolbar. Native toolbars can take different amounts of space. Zero-content windows have no fixture viewport. Navigation and network fault checks run after measurement.

## Milestone 2 workload

Both fully loaded TeaTab cases use `--load-all --mode=performance`. All original load signals, CPU intervals, memory checks and tab actions remain required.

The separate `TeaTab-Lazy` rows represent **one loaded page and nine waiting URLs**. The workload uses the same fresh profiles, settling time and process-tree counters. The test verifies zero background document requests before selection. Compare this case only with workloads that explicitly defer documents.

After sampling, the test selects the ninth tab, waits for a short test-only idle threshold and returns to the tenth. It requires the WebView2 suspension and resume confirmations, a new visibility signal and exactly one document request per selected page. The first round uses a zero warm limit and a one-second idle threshold. With `-ExerciseBudget`, even rounds use the same idle time with no count limit and an intentionally unreachable 1 MiB target. This requires a complete private working set reading. CI uses both triggers. These settings do not describe normal use. The measurement precedes suspension and cannot establish savings from suspension.

## Unloading comparison

The workflow measures two separate nine-document sessions before the original cases. It uses fresh profiles and the same pages, zero warm tabs and 12 seconds of idle time. The `unload` session allows eligible WebViews to close after that threshold. The `suspend` session disables unloading. Both keep tab 8 selected during the measurement.

`unload.csv` records three whole-tree snapshots per phase and session. Sum `PrivateWSBytes` across all processes for each case, phase and sample, divide by 1,048,576, then average the three totals. The loaded phase begins after all nine documents signal readiness. The settled phase follows 31 seconds of additional idle time. Both phases precede restoration. Check `unload.log` and `suspend.log` to verify controller transitions. The separate test pages contain synthetic data and deliberately include pages ineligible for unloading.

This short, fixed-order comparison cannot establish typical savings. Controller closure need not terminate a shared renderer. Small differences can be caused by process churn, cache state and runtime scheduling.

### First Windows recovery check

[Run 53018113855](https://github.com/kimo10000/TeaTab/actions/runs/53018113855) exercised the original nine local pages on Windows build 26100 with WebView2 158.0.4370.61. The private working set means below include the host and every observed descendant. The subsequent change made the activity guard stricter and replaced fetch-based readiness signals with image requests.

| Nine tabs | Initially loaded | After settling |
|---|---:|---:|
| Eight suspended | 176.03 MiB | 140.11 MiB |
| Three unloaded and five suspended | 169.53 MiB | 121.96 MiB |

The two starting values differed by 6.50 MiB. The 18.15 MiB difference after settling cannot be attributed solely to unloading. The active tab stayed open in both cases. The restored page reported 735 CSS pixels, and an injected HTTP 503 recovered after a user-initiated retry.

## Automatic policy and public websites

[Windows run 53022056871](https://github.com/kimo10000/TeaTab/actions/runs/53022056871) exercised the native menu on Windows build 26100. Balanced chose 1984 MiB. The 512 MiB preset replaced it, Performance turned the budget off and Custom recalled 512 MiB. The separate nine-page comparison measured 140.79 MiB when suspended and 118.45 MiB with three views unloaded. The [preceding run](https://github.com/kimo10000/TeaTab/actions/runs/53019650701) measured 129.44 and 128.33 MiB. Different starting footprints and variable results preclude a general savings claim.

Run the signed-out network workload with the following command. The standard local run omits it. Pushes to the Milestone 2 branch include it after all deterministic checks.

```powershell
pwsh -File .\scripts\Measure.ps1 -ExerciseBudget -PublicSites
```

The preflight opens the five fixed HTTPS addresses in [PublicSites.ps1](scripts/PublicSites.ps1) in order. They cover W3C accessibility guidance, HTTP semantics, the Rust book, SQLite and Wikipedia. A page qualifies with HTTP 200, an exact native address and a matching title marker. The preflight CSV records the one-based source indices. Every subsequent session uses the same ordered subset and a new profile. Fewer than two reachable pages preclude comparison.

Both variants start fully loaded. The warm baseline uses Performance. The managed case starts with Eco, an automatic budget and shortened test delays of 15 seconds for suspension and 25 seconds for unloading. The last page stays selected. After 38 seconds, three process-tree snapshots precede the return to each page. The second round reverses the order. This comparison exercises the combined policy. It cannot isolate savings from automatic sizing alone.

- `public-processes.csv` records private working set bytes for each observed process. Sum per sample and average the three sums for each variant and round.
- `public.csv` includes readiness, address and return checks. The suspension count includes tabs subsequently unloaded. A managed case needs at least one suspension.
- `public-returns.csv` records elapsed milliseconds from clicking a tab to observing its address, title and applicable runtime confirmation. Polling adds up to about 100 ms per observation. This is not a paint latency measurement.
- `public-pairs.csv` reports warm minus managed MiB only for complete rounds. Negative values mean the managed session used more memory.

A server change, rate limit, redirect or network fault can invalidate a comparison. Report coverage alongside differences. These readings do not establish account access, media performance or results on other hardware.

### Accepted Milestone 2 comparison

[Windows run 53061930686](https://github.com/kimo10000/TeaTab/actions/runs/53061930686) confirmed all five signed-out pages before each comparison. Each managed case suspended four views and released the W3C view. Returning restored that document and resumed the other three. The fifth stayed selected during measurement.

| Round | Warm, MiB | Managed, MiB | Difference, MiB |
|---|---:|---:|---:|
| 1 | 247.68 | 179.05 | 68.63 |
| 2 | 247.47 | 181.59 | 65.88 |

The unrounded samples averaged 247.57 and 180.32 MiB respectively. These figures apply to the accelerated five-page workload on the hosted desktop. The Milestone 3 bookmark checks use an isolated profile and run separately from all measured sessions.

## Milestone 4 starter rules

The installed browser loads one local page in four fresh windows. The first pair runs with filtering enabled then disabled. The second reverses the order. Each load requests a matching third-party script, its same-host counterpart and an unrelated third-party script. The server checks arrivals and page-reported execution before accepting samples.

Use *filter-cost.csv* with *environment.json*. Read one navigation loadEventEnd value in microseconds per round and variant. The value repeats on process rows. After three seconds, take three private working set samples 1.1 seconds apart. Sum bytes per sample for the entire tree, including WebView2, then average the totals in MiB. The Host column identifies TeaTab alone.

Both variants register the same request hooks. This measures the net effect of enabling the starter engine and omitting one script. Interception overhead, memory for full subscriptions and general browsing speed require separate measurements.

[Windows run 53127137572](https://github.com/kimo10000/TeaTab/actions/runs/53127137572) used WebView2 158.0.4370.61 on Windows build 26100. The installed browser blocked one third-party script while the other two scripts ran.

| Starter filtering | Tree MiB | Host MiB | Load ms |
|---|---:|---:|---:|
| On | 62.25 | 8.36 | 887.1 |
| Off | 63.61 | 8.31 | 1043.0 |

These are two loads per setting, with additional diagnostic logging when enabled. The spread between runs exceeds the mean load-time difference. No general speed or memory improvement can be inferred.

## Milestone 5 experiments

`scripts/Retention.ps1` selects four already loaded tabs in a disposable window. Each simulation gets the same foreground tab and two background slots. Score each destination before recording the transition. A hit is a simulated warm return. The two five-switch cases intentionally favor opposite policies. They check scoring and absence of additional page loads. They establish no benefit for real users. Live eviction stays on LRU pending representative comparisons.

`scripts/Lists.ps1` checks the local fixture separately from the publisher test. On a milestone-5 push, the latter samples the starter rules, EasyList and both subscriptions in one window, in that order. For each variant, sum private working sets across each complete process tree, then average three samples. The single navigation timing in microseconds repeats across the process rows for that variant. The first case navigates and the others reload. Cache, order and process lifetime effects prevent inferring a speedup or an isolated per-list cost from these observations.

### Milestone 5 measurements before packaging

The [Windows run for 798dc62](https://github.com/kimo10000/TeaTab/actions/runs/53161713760) used Windows build 26100 with four logical processors and WebView2 158.0.4370.61. These numbers describe a single synthetic page in one window. The three private working set readings per variant include the browser and its descendants.

| Filters | Process tree mean (MiB) | TeaTab host mean (MiB) | One load (ms) |
|---|---:|---:|---:|
| Starter | 62.27 | 8.23 | 997.9 |
| EasyList | 68.77 | 13.80 | 25.0 |
| EasyList and EasyPrivacy | 72.50 | 16.82 | 18.2 |

The first row was a fresh navigation and the others were reloads. Both subscriptions coincided with a 10.23 MiB larger process tree in this run. The load times cannot isolate the effect of filtering. In the two scripted switch sequences each method won once, with one hit versus zero in each case. Live eviction retains LRU.

## Milestone 6 startup comparison

On milestone-6, milestone-7 and main pushes, the hosted runner compares the installed development build and the hash-checked v0.1.0 reference in four alternating rounds. Each pair starts from a new profile and then opens the same profile again after the previous process tree exits. The reference predates both filter subscriptions and update checks. These timings cannot isolate one feature. Operating system and engine caches remain warm.

Window timing starts before the test driver launches the program and ends at the first visible main window with the expected new-tab title. The second timer starts at native address entry. It ends when the loopback page title and document completion have both arrived. Both waits poll at five-millisecond intervals, subject to Windows scheduling and driver overhead. Each page must reach the server exactly once and no app update check may start.

`startup.csv` contains all sixteen observations. `startup.json` and `startup.md` contain four means per metric, in milliseconds. Results require four distinct rounds for each build and profile state. Use `environment.json` for the machine, browser engine and development binary hash.

## Cross-browser comparison

Run on a clean Windows desktop with the browsers installed. The default suite checks the available browsers. The full hosted job also installs a verified Brave build and requires all five browsers.

```powershell
pwsh -File .\scripts\CompareBrowsers.ps1 -SelfTest
pwsh -File .\scripts\CompareBrowsers.ps1 -Full -RequireAll -Rounds 2 -IdleSeconds 30
```

The suite alternates browser order across rounds. Each loaded case has a disposable profile. The reopened one-page case reuses the empty-window profile after a clean exit. Disposable peer preferences select a fresh tab on startup. The harness removes only the empty Chromium session records before the reopened trial and retains the warmed profile and caches. The machine’s OS cache remains warm. The disposable Brave and Firefox profiles turn off multi-tab close prompts so an unattended run can exit cleanly. Empty means the native TeaTab shell or a blank peer tab. The server counts actual page completions for 1, 5, 10 and 20 pages. Extra local workloads exercise continuous JavaScript, muted canvas video frames and idle memory. The video workload measures presentation without file decoding or network traffic. An extended idle run can use `-IdleSeconds 1800`.

TeaTab-only cases measure tab switching, ten open and close cycles, profile restoration and a deliberately low 1 MiB memory target. The 50 and 100 slot cases visit three pages and verify suspension or unloading and return. The other slots stay lazy. Never compare these rows with 50 or 100 fully loaded pages.

Each timestamped directory under `measurements/comparison` contains the OS and browser versions, raw process samples, intervals, trials and summaries in JSON and Markdown. CPU requires a consistent process set and creation times over the interval. The GPU column reports the busiest available engine. Missing counters remain empty. Window timing includes launcher and polling overhead. The comparison omits partial rounds. A web service, authentication flow or physical GPU may behave differently from these local fixtures.

### Milestone 6 measurements before packaging

The [two-round comparison](https://github.com/kimo10000/TeaTab/actions/runs/53221135737) at ebc4733 completed 98 trials on a Windows Server 2025 runner with four logical processors. The table shows mean private working set in MiB for each process tree. All local pages finished loading.

| Browser | 1 page | 5 pages | 10 pages | 20 pages |
|---|---:|---:|---:|---:|
| TeaTab 0.3.0-dev | 61.4 | 115.8 | 182.9 | 316.5 |
| Brave 159.1.101.68 | 92.1 | 140.1 | 195.8 | 311.9 |
| Chrome 159.0.8154.59 | 155.3 | 200.6 | 260.9 | 364.5 |
| Edge 159.0.4402.55 | 180.3 | 228.8 | 288.4 | 422.8 |
| Firefox 162.0 | 481.1 | 520.8 | 537.1 | 559.4 |

The separate 50 and 100 slot trials visited three pages each. Resuming after suspension averaged 27 ms and restoring after unloading averaged 108 ms. The one-page launch after reopening an empty TeaTab window took 7.10 s and 1.61 s. Both results are included. The [installed startup test](https://github.com/kimo10000/TeaTab/actions/runs/53221135618) warmed the engine first and timed navigation separately. Two rounds on small local pages cannot establish typical website performance.

## Task manager overhead

The Milestone 7 installer test records three whole-tree private working set samples at least 1.1 seconds apart in each phase of a single blank window. It checks the closed baseline, visible manager and closed manager in that order. The window must remain a single process throughout. Average PrivateWSBytes per phase and divide by 1,048,576 for MiB. The samples include menus, native controls, allocator and OS cache effects. This short test cannot establish a leak or typical overhead for a browsing session.

For manual unloads the manager measures private working set immediately before the request. After at least one successful release, it uses the first regular sample one to nine seconds after the operation ends. An absent or late reading gives no estimate. An increase is shown as more RAM. Changes smaller than half of 0.1 MiB round to no change. Changes include unrelated activity across the process tree. They cannot be attributed to individual pages or added to renderer estimates.

The [Windows preview test](https://github.com/kimo10000/TeaTab/actions/runs/53333044564) on Server 2025 with WebView2 158.0.4370.61 measured 7.486 MiB for a blank window, 7.699 MiB with Task manager visible and 7.699 MiB after closing it. The [earlier manager](https://github.com/kimo10000/TeaTab/actions/runs/53226867479) measured 7.449, 7.648 and 7.648 MiB respectively. Three samples per phase on separate runners cannot establish a meaningful difference between the builds.

The [five-browser comparison](https://github.com/kimo10000/TeaTab/actions/runs/53333044669) covered 98 local trials with 3,718 process records. CPU was available in 148 of 200 intervals. TeaTab averaged 61.60 MiB for one loaded page and 180.99 MiB for ten. These results describe the local fixtures on the Windows runner.
