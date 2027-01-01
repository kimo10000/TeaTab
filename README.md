<p align="center"><img src="assets/teatab-wordmark.webp" width="320" alt="TeaTab"></p>

# TeaTab for Windows

TeaTab is a Rust browser prototype for Windows 10 and 11 x64. The tab strip and toolbar use Win32, Direct2D and DirectWrite. A new tab opens without starting a web engine. The first site starts Microsoft Edge WebView2 Evergreen. All tabs in the window share its environment.

**Milestone 3 preview.** Save bookmarks across restarts. Background pages can wait to load, sleep in place or release their WebView. This unsigned build has no crash recovery or private windows. Closing the last tab exits TeaTab and can lose unsaved work.

## Run

Install the [Evergreen runtime](https://developer.microsoft.com/microsoft-edge/webview2/) if Windows does not already have it. On a clean PC the MSVC build can also require the [Visual C++ x64 runtime](https://aka.ms/vs/17/release/vc_redist.x64.exe).

Open the [Windows workflow](https://github.com/kimo10000/TeaTab/actions/workflows/windows.yml), select a successful run on `milestone-3`, download `TeaTab-Windows-x64`, extract it and start `TeaTab.exe`. Keep Windows reputation checks enabled.

| Task | Shortcut |
|---|---|
| Focus address bar | Ctrl+L, Alt+D or F6 |
| Enter a website or Google search | Enter in the address bar |
| Cancel an address edit | Esc |
| Queue an address or search in a background tab | Ctrl+Shift+Enter in the address bar |
| Save the current page or remove its bookmark | Ctrl+D |
| Open the bookmark menu | Star in the address bar or Ctrl+Shift+O |
| Open performance controls | Click the RAM reading or press Ctrl+Shift+M |
| Protect the active tab from suspension and unloading, or remove protection | Ctrl+Shift+K |
| Open or close tab | Ctrl+T or Ctrl+W |
| Select next or previous tab | Ctrl+Tab or Ctrl+Shift+Tab |
| Select tab 1 through 8 or the last tab | Ctrl+1 through Ctrl+8 or Ctrl+9 |
| Back or forward | Alt+Left or Alt+Right |
| Reload | Ctrl+R or F5 |

Click the plus to open a tab. Click its close button or middle-click the tab to close it. The top-right readout covers the TeaTab process and its descendants. See [measurement definitions](BENCHMARKS.md).

## Bookmarks

Open a page and press **Ctrl+D**. A filled star marks a saved address. Click the star to open a bookmark in a new tab. The latest bookmark appears first. **Remove this bookmark** removes the current page. **Delete a bookmark** lets you remove any saved link without visiting it.

Bookmarks belong to the current profile. Starting TeaTab does not visit them. The preview stores up to 512 links or 2 MiB in a local, unencrypted file. It saves the page title and full HTTP or HTTPS address, including query parameters and fragments. Avoid saving temporary sign-in or sharing links containing secrets. See [bookmark storage](SECURITY.md#bookmarks).

## Managing memory

Click the **RAM reading** to see the current target and change modes, budget, warm tab count or timers. The toolbar shows the actual process tree reading. **Keep this tab awake** follows one tab across navigations. **Keep this site awake** applies to the exact hostname on HTTP and HTTPS, across ports. It wakes suspended copies and covers future visits in this window. Subdomains need their own rules. It leaves waiting and unloaded tabs alone until selection. Either protection draws an underline.

Balanced and Eco choose an automatic RAM target. TeaTab takes the smaller of one eighth of physical RAM and one quarter of currently available RAM, bounds it to 256–4096 MiB and rounds down in 64 MiB steps. For example, with 16 GiB of RAM and 3 GiB available, the target is 768 MiB. The menu also offers 512, 1024, 2048 and 4096 MiB, or Off. The limit is soft. An active or protected page can exceed it.

Changing a single limit switches to **Custom**. Switching back to Custom recalls your last combination in this window. A preset replaces all four settings. Timers use the original time hidden. Switching to Performance cancels pending unloads and leaves already sleeping tabs asleep. Shortening a timeout can make an old tab eligible on the next check. Settings and site rules reset on exit.

## Background tabs

When you launch TeaTab with several HTTP or HTTPS URLs, only the last one loads. Select a waiting tab to start its first request. A hollow circle marks a waiting tab, two bars mark a suspended one and an underline marks a protected tab. Selecting a suspended tab resumes the same page. A down arrow over a line marks an unloaded tab. Selecting it opens a fresh copy of the page.

| Launch option | Effect |
|---|---|
| `--mode=balanced` (default) | Keep six eligible pages warm. Suspend excess pages after five minutes. Check for unloading after 30 minutes hidden. |
| `--mode=eco` | Keep one warm. Suspend excess pages after 30 seconds. Check for unloading after five minutes hidden. |
| `--mode=performance` | Disable the warm limit, RAM budget and automatic unloading unless overridden. |
| `--mode=custom` | Start with Balanced settings and apply any overrides. Overrides work with every mode. |
| `--protect-site=example.org` | Keep this exact host awake. Repeat for other hosts. Supply a hostname without a scheme, path or port. |
| `--warm-tabs=2` | Override the warm count. Zero is valid. |
| `--idle-seconds=60` | Override the minimum time hidden. The minimum is one second. |
| `--budget-mib=1024` | Set a positive whole number of MiB, including custom values. Use `auto` for automatic sizing or `off` to disable the RAM trigger. |
| `--unload-seconds=600` | Check after ten minutes hidden, even below the warm count. Set to `0` to disable unloading. |
| `--load-all` | Request every startup URL immediately. |

Every two seconds TeaTab considers the least recently used eligible warm tab for suspension. Above the RAM target it can suspend even below the warm limit, after the idle delay. The RAM trigger disengages at 90% of the target. A missing resident measurement disables that trigger. Automatic sizing also requires current system readings. Count and age rules still apply.

### When a tab unloads

The timeout starts when a tab moves into the background. At the deadline, a warm tab must first suspend successfully, even if its normal suspension delay is longer. On a later timer tick TeaTab checks the oldest eligible suspended tab. It keeps the tab if a check fails. The RAM budget alone cannot bypass the deadline or the checks.

Only a successfully loaded, single-document HTTP or HTTPS page with no back or forward history can unload. TeaTab skips pages with signs of interaction, forms, media, frames, tab storage, capture, downloads or dynamic network requests. A busy site may stay in memory indefinitely. Use **Ctrl+Shift+K** before leaving important pages. The underline confirms protection. Suspension alone can pause timers and network work, and custom applications can hold state the browser cannot detect.

TeaTab retains the title, address and page scroll coordinates in memory. Selecting an unloaded tab makes a new GET request. TeaTab attempts to restore the top-level scroll position after a successful return to the same address. A redirect follows the new page without applying the old scroll. A failed request keeps the address available for **Reload**. A restored tab has at least two minutes of protection from another unload.

The site can change, require a login or be unavailable offline. Nested scrolling, form data, JavaScript state, document changes, media position and per-tab storage cannot be recreated. Closing an unloaded tab sends no request. Nothing is restored across application restarts.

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
