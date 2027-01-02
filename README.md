<p align="center"><img src="assets/teatab-wordmark.webp" width="320" alt="TeaTab"></p>

# TeaTab for Windows

TeaTab is a Rust browser prototype for Windows 10 and 11 x64. The tab strip and toolbar use Win32, Direct2D and DirectWrite. A new tab opens without starting a web engine. The first site starts Microsoft Edge WebView2 Evergreen. All tabs in the window share its environment.

## Install

[**Download TeaTab-Setup.exe for Windows x64**](https://github.com/kimo10000/TeaTab/releases/latest/download/TeaTab-Setup.exe) · [Release notes and checksum](https://github.com/kimo10000/TeaTab/releases/latest)

Run the downloaded EXE. This single installer adds TeaTab to the Start menu for the current Windows user. The desktop shortcut is optional. It includes the C runtime and WebView2 loader in the application. On a PC missing Evergreen, setup uses Microsoft's signed bootstrapper to fetch the runtime, which needs an internet connection. The installer itself is unsigned. Keep Windows security checks enabled.

Close TeaTab before reinstalling. Removing TeaTab in Windows Settings leaves the browser profile and downloaded files on disk. The [Windows workflow](https://github.com/kimo10000/TeaTab/actions/workflows/windows.yml) also produces a separate application binary for developers with WebView2 already installed.

## Updates in v0.3.0

Setup can add a missing desktop shortcut. Reinstalls remember the selection. Clearing the option leaves an existing shortcut in place.

Open **Alt+F → TeaTab updates → Check for updates** in a normal window. The dialog shows your version and the latest stable release. The public v0.3.0 build supports manual updates. Close TeaTab and run the latest installer from the release page. This also upgrades v0.1.0 and v0.2.0 while keeping your profile.

Signed installations can download a newer verified installer and apply it on exit. Choose **Automatically update on exit** to enable an immediate check and subsequent checks at startup, at most once every 24 hours. The option starts off. **Cancel pending update** drops the current download or staged installer. Clearing the automatic option also cancels its pending installation. Close every TeaTab window for installation to succeed. If the menu reports an incomplete update, check again or use the release page.

Private windows never check for app updates. Filter subscriptions use a separate setting. See [update verification](SECURITY.md#app-updates) and [building a signed release](RELEASING.md).

## Milestone 7 preview

The `milestone-7` branch builds **0.4.0-dev**. The download at the top of this page remains v0.3.0.

Open **Task manager** with **Shift+Esc** or from the three-dot menu. It refreshes every two seconds while you browse. Select a row and press Enter or double-click it to go to that tab. Close the manager with Esc. A waiting tab loads only when selected. Private windows show generic tab labels.

Select a background row to manage it without switching pages.

| Control | What happens |
|---|---|
| Suspend / Resume | Pause a background page or wake it in place. |
| Protect / Unprotect | Toggle protection for this tab. Protection wakes a suspended page. A separate site rule can still keep it awake. |
| Unload / Restore | Check a page before releasing it. Restore switches to the tab, reloads its address and attempts to return to the saved scroll position. |
| Unload eligible tabs / Stop | Check background tabs one at a time. Stop or close the manager to cancel pending work. Completed unloads remain restorable. |

Manual actions skip the idle delay. The [unload safeguards and limitations](#managing-memory) still apply. A refused page that was warm resumes in the background. **Last input** shows approximate time since an observed foreground interaction or deliberate tab selection. **None** means no interaction was observed.

**Total RAM** adds the working sets of TeaTab and its descendants. Shared pages can count more than once. **Private working set** shows private resident RAM. **Private commit** includes committed memory outside RAM. CPU needs two consecutive readings with the same process identities.

**Renderer** shows an estimate (~) for a single main renderer. Shared processes and unknown readings have no byte estimate. **Est. RAM saved** shows how much private RAM the entire process tree used before and after the last successful manual unload or batch. Other activity can make usage rise. See [measurement notes](BENCHMARKS.md#task-manager-overhead).

## Everyday controls

| Task | Shortcut |
|---|---|
| Open TeaTab’s menu | Three dots at the upper right or Alt+F |
| Open history | Ctrl+H |
| Manage downloads | Ctrl+J |
| Review blocked requests or allow a site | Alt+F → Ad filtering |
| Open a private window | Ctrl+Shift+N or launch with `--private` |
| Open profile settings | Ctrl+, |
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

## Ad filtering

TeaTab starts with [18 built-in rules](src/network_rules.txt) for selected third-party ads and trackers. Open **Ad filtering** in the three-dot menu to see how many requests the window blocked. Clear **Block ads and trackers** to turn filtering off across that window. Use **Allow on** to make an exception for the current host. Both changes apply to future requests. Reload a page to fetch anything already blocked.

Normal windows save these choices for future launches. An exception covers the exact hostname across ports and web schemes. It excludes subdomains. Each private window starts with the defaults and forgets changes when closed. Counts reset on exit.

Additional filters and the tab comparison are optional. Upgrading preserves saved site exceptions.

### Additional filters

- Open **Ad filtering → Filter lists** in a normal window. Select **EasyList** or **EasyPrivacy** to download from easylist.to. Select a checked list to remove it. Choose **Update now** or opt into **Update every four days** while TeaTab is running.
- **Import local list** copies a UTF-8 text file up to 2 MiB into this profile. Replace or remove the copy from the same menu. Your original stays untouched. If TeaTab cannot read a damaged cache, **Back up and reset lists** preserves a copy before resetting subscriptions.
- **Hide matching elements** uses a limited set of simple class and ID rules such as `##.promo`. It runs after page load and can miss dynamic content. Only supported third-party requests are filtered. Full rule compatibility is outside this build.
- Reopen the menu to check progress. Wait for loading to finish before reloading, including after turning filtering back on. Failed updates keep prior rules. Private windows use only the starter list.

## Comparing tab retention

Open the **RAM reading → Compare next-tab retention** in a normal window. Switch between existing tabs, then reopen the menu. A hit means a selected tab would still have been warm. Both simulations allow two background tabs. One favors recent use and the other learns which tabs you tend to visit next. Live suspension and unloading keep their existing policy. Turn the comparison off or close the window to erase the trial.

## Bookmarks

Open a page and press **Ctrl+D**. A filled star marks a saved address. Click the star to open a bookmark in a new tab. The latest bookmark appears first. **Remove this bookmark** removes the current page. **Delete a bookmark** lets you remove any saved link without visiting it.

Bookmarks belong to the current profile. Starting TeaTab does not visit them. TeaTab stores up to 512 links or 2 MiB in a local, unencrypted file. It saves the page title and full HTTP or HTTPS address, including query parameters and fragments. Avoid saving temporary sign-in or sharing links containing secrets. See [bookmark storage](SECURITY.md#bookmarks).

In the star menu, select **Move this bookmark** to choose or name a folder. Moving the last item out removes the empty folder. **Export TeaTab bookmarks** writes a new UTF-8 TSV file. Use a new filename. **Import TeaTab bookmarks** merges a TeaTab backup, keeping existing entries for matching addresses.

## History, downloads and privacy

- **History** keeps up to 256 distinct recent pages. Select an entry to open a new tab. Delete one entry, clear the list or switch off recording for future visits. Clearing the list leaves the engine’s history separate. With a page open, Settings can clear that too.
- **Downloads** shows this window’s transfers. Open the menu again to refresh progress. Pending transfers can be paused or canceled. Interrupted transfers can resume when supported by the server and WebView2. Clearing finished items keeps the files. **Open browser downloads** opens the runtime’s own panel for the current page.
- **Private windows** have a purple strip and padlock. Each starts with separate site storage. No TeaTab history, bookmarks, saved passwords, preferences or recovery snapshots are written for private pages. Downloads remain on disk. Closing the private window ends the session.
- **Site access** applies to the displayed HTTPS or loopback origin in this window. Check a permission to allow future requests, then retry the request. Uncheck it or revoke all to deny future requests. Close active capture tabs to stop existing streams.
- **Settings** lets WebView2 offer to save passwords on supported sites. Open a normal page to change this setting. Saving is off initially. Turning it off leaves existing credentials available for autofill. To remove them, select **Delete saved passwords** and confirm.

## Session and crash recovery

Enable **Restore tabs on startup** in Settings. Closing the window saves eligible URLs in tab order. Reopening without command-line URLs loads only the selected page. Selecting another tab starts its request. Closing tabs individually removes them from the saved set.

After an unexpected exit, the next launch waits for **Recover after crash**. The menu can discard that session. Explicit startup URLs also take priority over a saved session. Only the first normal window per profile owns recovery. Turning recovery off deletes its snapshot. Page or engine failures offer Reload while preserving available tab addresses.

A snapshot is a local list of addresses, including queries and fragments. It may contain sensitive links. TeaTab never replays a form submission. Blank tabs, unverified documents, drafts, in-page state and scroll positions are outside cross-launch recovery. See [profile data](SECURITY.md).

## Managing memory

Click the **RAM reading** to see the current target and change modes, budget, warm tab count or timers. The toolbar shows the process tree’s private resident memory in MiB. A trailing C marks the private commit fallback. **Keep this tab awake** follows one tab across navigations. **Keep this site awake** applies to the exact hostname on HTTP and HTTPS, across ports. It wakes suspended copies and covers future visits in this window. Subdomains need their own rules. It leaves waiting and unloaded tabs alone until selection. Either protection draws an underline.

Balanced and Eco choose an automatic RAM target. TeaTab takes the smaller of one eighth of physical RAM and one quarter of currently available RAM, bounds it to 256–4096 MiB and rounds down in 64 MiB steps. For example, with 16 GiB of RAM and 3 GiB available, the target is 768 MiB. The menu also offers 512, 1024, 2048 and 4096 MiB, or Off. The limit is soft. An active or protected page can exceed it.

Changing a single limit switches to **Custom**. Switching back to Custom recalls your last combination in this window. A preset replaces all four settings. Timers use the original time hidden. Switching to Performance cancels pending unloads and leaves already sleeping tabs asleep. Shortening a timeout can make an old tab eligible on the next check. Menu changes to modes, custom limits and site rules persist in the normal profile. Per-tab protection and private-window changes expire on exit. Explicit launch flags take priority for that run.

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

The site can change, require a login or be unavailable offline. Nested scrolling, form data, JavaScript state, document changes, media position and per-tab storage cannot be recreated. Closing an unloaded tab sends no request. The optional startup snapshot restores addresses only.

## Build from source

Use a Windows x64 desktop with Rust stable MSVC, Visual Studio C++ Build Tools and a Windows SDK. Cargo builds the native icon resource with the SDK resource compiler.

```powershell
rustup component add rustfmt clippy
cargo fmt --check
cargo clippy --locked --all-targets -- -D warnings
cargo test --locked
$env:RUSTFLAGS = '-C target-feature=+crt-static'
cargo build --locked --release
.\target\release\TeaTab.exe https://www.rust-lang.org/
```

For a single installer, install Inno Setup 6 and run `pwsh -File .\scripts\Install.ps1` after the static release build. The script downloads the Evergreen bootstrapper, verifies its Microsoft signature and packages `target\setup\TeaTab-Setup.exe`.

Run `pwsh -File .\scripts\Measure.ps1` for browser checks and the Edge baseline. Run `pwsh -File .\scripts\CompareBrowsers.ps1 -Full` for the [cross-browser workloads](BENCHMARKS.md#cross-browser-comparison). See the [Windows test checklist](TESTING.md), [privacy and security notes](SECURITY.md) and [long-term spec](SPEC.md).

See the [release history](CHANGELOG.md) and [architecture guide](ARCHITECTURE.md).
