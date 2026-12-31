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
