# TeaTab security and privacy

The v0.2.0 release and the Milestone 6 development build are unsigned. TeaTab has not undergone a formal security audit.

## Trust boundary

The address field is a native Win32 edit control. TeaTab creates WebView2 controllers for pages only. For every controller it disables web messages and host objects before navigation. TeaTab exposes no JavaScript bridge, host objects, startup scripts or custom user agent. Page titles are untrusted. Check the address before entering any information.

The app accepts HTTP and HTTPS addresses and rejects URL credentials. It prefers HTTPS when a scheme is omitted outside loopback. Unqualified search text goes to Google when submitted. There are no remote search suggestions. Page requests for external protocols are canceled. User-initiated web links requesting another window can open in a new tab, without a shared opener. Some login popups depend on opener communication and can fail.

The host denies site requests by default. **Site access** can grant location, camera, microphone, notifications or clipboard reading for one exact HTTPS or loopback origin in the current window. The host checks the top-level origin and the requesting origin at request time. Cross-origin frames and unlisted kinds receive no grant. The [WebView2 permission handler](https://learn.microsoft.com/en-us/microsoft-edge/webview2/reference/win32/icorewebview2permissionrequestedeventargs3) disables persistence. Revocation governs later requests. Close pages that are already using hardware.

WebView2 handles normal network and certificate validation. TeaTab adds no certificate exceptions, disables no sandbox feature and supplies no browser launch flags. The app makes no attempt to write Windows default-browser associations.

Microsoft lists Google Authentication as unsupported in embedded WebView2 windows. A visible login screen does not confirm a usable session. TeaTab does not impersonate another browser or import cookies to work around provider restrictions. The [manual checks](TESTING.md) distinguish public playback, account access and protected video.

## Data and network activity

WebView2 stores cookies, cache and other browsing data in `%LOCALAPPDATA%\TeaTab\Profile`. A session can persist after closing the window. General autofill is off. [Password saving](https://learn.microsoft.com/en-us/microsoft-edge/webview2/reference/win32/icorewebview2settings4) is opt-in. WebView2 handles the prompt, storage and autofill. TeaTab never reads the credentials. Disabling new saves leaves prior credentials usable. Deletion invokes the [profile data API](https://learn.microsoft.com/en-us/microsoft-edge/webview2/reference/win32/icorewebview2profile2) with the password data kind. WebView2 or site policy can limit availability. The benchmark sets `TEATAB_PROFILE_DIR` to a different temporary directory for every case. Avoid running a second instance with the same profile when measuring.

The normal profile also contains local, unencrypted TeaTab files. Anyone who can read this directory can read them. Sensitive links may include tokens.

| File | Contents and deletion |
|---|---|
| `blocking.toml` | Filtering switch and up to 512 exact host exceptions, shared with v0.1.0. Counts stay in memory. |
| `filter-options.toml` | Opt-in element hiding and list updates. The earlier v0.1.0 release ignores this separate file. |
| `filter-lists.json` | Copied custom rules, optional subscriptions, update times and revision. Remove lists in the menu. Recovery preserves the damaged cache in a separate `filter-lists-*.bak` file. |
| `settings.toml` | Memory policy, exact protected hostnames and privacy choices. No passwords. |
| `history.toml` | Up to 256 unique recent titles and URLs, newest first. Pause, remove individual links or clear the list in History. Manage engine history separately in Settings. |
| `session.toml` | Opt-in restart and crash recovery. Full eligible URLs, selected position and clean-exit marker. Turning recovery off removes the snapshot. |
| `bookmarks.tsv` | Explicitly saved links, titles and optional folder names. Exports are separate user-owned files. |

Files are bounded and validated before use. A profile lock grants session ownership to one normal window. A crash can leave temporary files on disk. Deleting history leaves cookies, bookmarks, recovery records, downloads, active tabs and the current navigation stack intact.

Private windows use a separate temporary data directory and [InPrivate controllers](https://learn.microsoft.com/en-us/microsoft-edge/webview2/reference/win32/icorewebview2controlleroptions). The app checks the runtime's private flag before any page navigation. After a normal close TeaTab checks for removal of the temporary profile, allowing up to ten seconds of retry delays. A crash or locked file can leave remnants. Downloads, operating system records and network activity are outside this boundary.

TeaTab observes WebView2 download operations. It leaves file selection, security checks and file opening to the runtime and user. The window list can drop finished items without deleting downloaded files. The installer verifies the Microsoft bootstrapper signature at build time, probes the runtime before copying the app, and uses [Evergreen setup](https://learn.microsoft.com/en-us/microsoft-edge/webview2/concepts/distribution) if needed. Uninstall keeps the profile.

TeaTab has no analytics service. Site requests, web searches, runtime updates and Microsoft security services still communicate with their providers.

TeaTab requests SmartScreen reputation checks through `ICoreWebView2Settings8` and reads the setting back before navigating. Windows settings and administrator policy can affect the effective protection. The app does not change those settings. Microsoft documents local reputation lists and HTTPS checks that can send a URL, site information, a device identifier and approximate location. Download checks can send the filename, file hash, download URL and a device identifier. These details come from Microsoft’s documentation. No network trace has been collected.

- [WebView2 security guidance](https://learn.microsoft.com/en-us/microsoft-edge/webview2/concepts/security)
- [WebView2 reputation checks and Windows settings](https://learn.microsoft.com/en-us/microsoft-edge/webview2/reference/win32/icorewebview2settings8)
- [Microsoft privacy documentation for SmartScreen](https://learn.microsoft.com/en-us/legal/microsoft-edge/privacy#smartscreen)
- [WebView2 differences and Google authentication](https://learn.microsoft.com/en-us/microsoft-edge/webview2/concepts/browser-features#google-authentication)

## Manual update checks in Milestone 6

Only **Check for updates** in a normal window contacts the public release API at `api.github.com/repos/kimo10000/TeaTab/releases/latest`. The publisher sees the connection, repository path and application user agent. The check sends no browsing data, credentials, cookies or profile identifier. It follows no redirects. It reads up to 256 KiB of metadata in a worker and stores only the resulting version or failure in memory.

TeaTab requires a numeric stable tag, the matching repository page and one uploaded setup asset with its expected filename, size range and repository address. It constructs the versioned GitHub page from the tag. Opening that page requires user action and uses normal WebView2 browsing. Release metadata alone cannot authenticate a downloaded binary. TeaTab does not download, launch or install updates through this check.

## Network filtering

For document-initiated requests, TeaTab compares the resource with the top-level address using adblock-rust. Only third-party HTTP or HTTPS GET and HEAD requests for scripts, images, styles, fonts, media, XHR and fetch are eligible. A matching request receives a local empty 403 response with caching disabled. Navigations, workers, form submissions and uncertain classifications pass through. A missing hook leaves the page usable and shows a warning in the menu. An unreadable settings file disables filtering without replacing the file.

The starter rules are bundled. Normal windows reject stale edits. Private windows stay independent of saved lists and never update them. Filter exceptions grant no permissions and do not affect unloading.

Selecting a subscription or requesting an update contacts easylist.to over HTTPS using WinHTTP. The publisher sees the connection and the requested list. TeaTab supplies no visited URLs, cookies or credentials, and blocks redirects. Each download is limited to 8 MiB. Automatic refresh is opt-in and checks for four-day-old lists while enabled. The local import limit is 2 MiB. The cache holds up to 32 MiB of JSON. The first navigation waits for the local cache, never an online refresh. Unreadable list data leaves starter rules in effect. Reset requires confirmation.

Element hiding is optional. Only simple class and ID selectors are eligible, up to 384 generic and 512 total. A fixed isolated script inserts a style for matches in the top document after load. Pages can observe or remove the style. List scripts and arbitrary CSS are never installed. Imported lists can still break pages or hide useful content.

The opt-in retention comparison keeps up to 128 pairs of numeric tab IDs in memory and reports aggregate counts. It forgets closed tabs. Disabling the trial or closing the window erases it. Private windows have no trial.

## Unloading and recovery

The unload guard observes original WebView2 request methods and resource types independently of any filtering decision. A POST, a fetch or XHR request, a download, a frame, a permission request, audio activity or a screen capture request rules out automatic unloading for that controller. Missing monitoring APIs also rule it out. The automatic unload guard keeps a transient document address for GET verification. Recovery never serializes request bodies, headers or form fields. URLs can themselves contain tokens.

For a potential unload TeaTab calls the local WebView2 DevTools Protocol API. DOM search counts risky controls, including controls inside closed shadow trees. An isolated script checks document readiness, interaction and state indicators. It returns only two bounded scroll coordinates on success. TeaTab never opens a debugging port, requests matching nodes or installs persistent scripts. Only validated integers enter the scroll command. Session diagnostics record numeric tab IDs and transitions.

A fresh controller navigates to the saved HTTP or HTTPS address using the same profile. This requires a new GET, which can have side effects on sites that misuse GET. Protection and `--unload-seconds=0` are available for sensitive workflows. The separate startup snapshot is off by default. An unclean shutdown requires explicit recovery so repeated crashes cannot cause an automatic reload loop.


## Local policy and benchmark data

Keep-awake exceptions are exact normalized hostnames saved after menu edits in a normal window. They affect suspension and unloading only. They never enable camera, microphone, capture or other web permissions. A mode switch can enable unloading at any time, so request guards start with the first navigation even in Performance mode.

Automatic sizing reads local physical memory counters. Host diagnostics include memory values, policy settings and fixed event names. Profile actions omit site rules, URLs and page titles. The optional public benchmark opens a fixed set of HTTPS pages in fresh temporary profiles. The websites receive ordinary browser requests. The driver checks titles in memory and retains numeric IDs and status events. It never captures public-page screenshots or depends on accounts.

## Bookmarks

In normal windows the star menu and Ctrl+D save a page title and the committed web address, including query and fragment, in `%LOCALAPPDATA%\TeaTab\Profile\bookmarks.tsv` by default. An explicit test profile uses its own file. The file is plain UTF-8. Anyone able to read this profile can read saved links. Avoid bookmarking secret-bearing URLs. Removing a bookmark changes the list only. WebView2 manages cookies, cache and browsing data separately.

TeaTab checks the file version, size, duplicate URLs and allowed schemes before editing or navigating. It rejects URLs with embedded credentials. The host shows the origin separately from the title and escapes menu shortcuts. Unsupported data is left intact. Close other instances and back up the file before investigating a read error. Updates use a local writer lock and a temporary file in the profile. Bookmark diagnostics contain event names and numeric tab IDs.
