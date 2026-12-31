<p align="center"><img src="assets/teatab-wordmark.webp" width="320" alt="TeaTab"></p>

# TeaTab for Windows

TeaTab is a Rust browser prototype for Windows 10 and 11 x64. The tab strip and toolbar use Win32, Direct2D and DirectWrite. A new tab opens without starting a web engine. The first site starts Microsoft Edge WebView2 Evergreen. All tabs in the window share its environment.

**Milestone 2 development build.** Background pages can wait to load or sleep in place. This unsigned build has no session recovery, private windows or tab unloading. Closing the last tab exits TeaTab and can lose unsaved work.

## Run

Install the [Evergreen runtime](https://developer.microsoft.com/microsoft-edge/webview2/) if Windows does not already have it. On a clean PC the MSVC build can also require the [Visual C++ x64 runtime](https://aka.ms/vs/17/release/vc_redist.x64.exe).

Open the [Windows workflow](https://github.com/kimo10000/TeaTab/actions/workflows/windows.yml), select a successful run on `milestone-2`, download `TeaTab-Windows-x64`, extract it and start `TeaTab.exe`. Keep Windows reputation checks enabled.

| Task | Shortcut |
|---|---|
| Focus address bar | Ctrl+L, Alt+D or F6 |
| Enter a website or Google search | Enter in the address bar |
| Cancel an address edit | Esc |
| Queue an address or search in a background tab | Ctrl+Shift+Enter in the address bar |
| Toggle protection from suspension for the active tab | Ctrl+Shift+K |
| Open or close tab | Ctrl+T or Ctrl+W |
| Select next or previous tab | Ctrl+Tab or Ctrl+Shift+Tab |
| Select tab 1 through 8 or the last tab | Ctrl+1 through Ctrl+8 or Ctrl+9 |
| Back or forward | Alt+Left or Alt+Right |
| Reload | Ctrl+R or F5 |

Click the plus to open a tab. Click its close button or middle-click the tab to close it. The top-right readout covers the TeaTab process and its descendants. See [measurement definitions](BENCHMARKS.md).

## Background tabs

When you launch TeaTab with several HTTP or HTTPS URLs, only the last one loads. Select a waiting tab to start its first request. A hollow circle marks a waiting tab, two bars mark a suspended one and an underline marks a protected tab. Selecting a suspended tab resumes the same page.

| Launch option | Effect |
|---|---|
| `--mode=balanced` (default) | Keep six eligible background pages warm. Consider older pages after five minutes. |
| `--mode=eco` | Keep one warm. Consider older pages after 30 seconds. |
| `--mode=performance` | Disable count-based suspension unless a custom limit is supplied. |
| `--warm-tabs=2` | Override the warm count. Zero is valid. |
| `--idle-seconds=60` | Override the minimum time hidden. The minimum is one second. |
| `--budget-mib=1024` | Set a soft private working set target for the process tree. This can trigger suspension below the warm count. |
| `--load-all` | Request every startup URL immediately. |

Settings apply to this launch. A two-second timer considers one least recently used background page at a time. A budget stops triggering new requests once usage falls to 90% of the target. If only commit is available, the budget is inactive. The toolbar always shows the actual reading when available.

TeaTab skips loading, protected and audible pages. It cannot reliably identify silent video, uploads, live calls or unsaved edits. Protect important tabs before leaving them. A sleeping page can pause timers and network activity. TeaTab keeps the WebView and never discards the page to reach a target.

## Build from source

Use a Windows x64 desktop with Rust stable MSVC, Visual Studio C++ Build Tools and a Windows SDK. Cargo builds the native icon resource with the SDK resource compiler.

```powershell
rustup component add rustfmt clippy
cargo fmt --check
cargo clippy --locked --all-targets -- -D warnings
cargo test --locked
cargo build --locked --release
.\target\release\TeaTab.exe https://www.rust-lang.org/
```

For the reproducible comparison, run `pwsh -File .\scripts\Measure.ps1` after building. See the [Windows test checklist](TESTING.md), [privacy and security notes](SECURITY.md) and [long-term spec](SPEC.md).
