<p align="center"><img src="assets/teatab-wordmark.webp" width="320" alt="TeaTab"></p>

# TeaTab for Windows

TeaTab is a Rust browser prototype for Windows 10 and 11 x64. The tab strip and toolbar use Win32, Direct2D and DirectWrite. A new tab opens without starting a web engine. The first site starts Microsoft Edge WebView2 Evergreen. All tabs in the window share its environment.

**Milestone 1** covers navigation and measurement. This build is unsigned. It has no session recovery, private windows or tab unloading. Closing the last tab exits TeaTab. It can lose unsaved work.

## Run

Install the [Evergreen runtime](https://developer.microsoft.com/microsoft-edge/webview2/) if Windows does not already have it. On a clean PC the MSVC build can also require the [Visual C++ x64 runtime](https://aka.ms/vs/17/release/vc_redist.x64.exe).

Open the [Windows workflow](https://github.com/kimo10000/TeaTab/actions/workflows/windows.yml), select a successful run on `milestone-1`, download `TeaTab-Windows-x64`, extract it and start `TeaTab.exe`. Keep Windows reputation checks enabled.

| Task | Shortcut |
|---|---|
| Focus address bar | Ctrl+L, Alt+D or F6 |
| Enter a website or Google search | Enter in the address bar |
| Cancel an address edit | Esc |
| Open or close tab | Ctrl+T or Ctrl+W |
| Select next or previous tab | Ctrl+Tab or Ctrl+Shift+Tab |
| Select tab 1 through 8 or the last tab | Ctrl+1 through Ctrl+8 or Ctrl+9 |
| Back or forward | Alt+Left or Alt+Right |
| Reload | Ctrl+R or F5 |

Click the plus to open a tab. Click its close button or middle-click the tab to close it. The top-right readout covers the TeaTab process and its descendants. See [measurement definitions](BENCHMARKS.md).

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
