# TeaTab security and privacy

This milestone is a development build. No independent security review or code signing has taken place.

## Trust boundary

The address field is a native Win32 edit control. TeaTab creates WebView2 controllers for pages only. For every controller it disables web messages and host objects before navigation. TeaTab exposes no JavaScript bridge, host objects, startup scripts or custom user agent. Page titles are untrusted. Check the address before entering any information.

The app accepts HTTP and HTTPS addresses and rejects URL credentials. It prefers HTTPS when a scheme is omitted outside loopback. Unqualified search text goes to Google when submitted. There are no remote search suggestions. Page requests for external protocols are canceled. User-initiated web links requesting another window can open in a new tab, without a shared opener. Some login popups depend on opener communication and can fail.

Permission requests are denied while the permission UI is pending. WebView2 handles normal network and certificate validation. TeaTab adds no certificate exceptions, disables no sandbox feature and supplies no browser launch flags. The app makes no attempt to write Windows default-browser associations.

Microsoft lists Google Authentication as unsupported in embedded WebView2 windows. A visible login screen does not confirm a usable session. TeaTab does not impersonate another browser or import cookies to work around provider restrictions. The [manual checks](TESTING.md) distinguish public playback, account access and protected video.

## Data and network activity

WebView2 stores cookies, cache and other browsing data in `%LOCALAPPDATA%\TeaTab\Profile`. A session can persist after closing the window. The app disables built-in password saving and general autofill. It has no private mode yet. The benchmark sets `TEATAB_PROFILE_DIR` to a different temporary directory for every case. Avoid running a second instance with the same profile when measuring.

TeaTab has no analytics service. Site requests, web searches, runtime updates and Microsoft security services still communicate with their providers.

TeaTab requests SmartScreen reputation checks through `ICoreWebView2Settings8` and reads the setting back before navigating. Windows settings and administrator policy can affect the effective protection. The app does not change those settings. Microsoft documents local reputation lists and HTTPS checks that can send a URL, site information, a device identifier and approximate location. Download checks can send the filename, file hash, download URL and a device identifier. These details come from Microsoft’s documentation. No network trace has been collected.

- [WebView2 security guidance](https://learn.microsoft.com/en-us/microsoft-edge/webview2/concepts/security)
- [WebView2 reputation checks and Windows settings](https://learn.microsoft.com/en-us/microsoft-edge/webview2/reference/win32/icorewebview2settings8)
- [Microsoft privacy documentation for SmartScreen](https://learn.microsoft.com/en-us/legal/microsoft-edge/privacy#smartscreen)
- [WebView2 differences and Google authentication](https://learn.microsoft.com/en-us/microsoft-edge/webview2/concepts/browser-features#google-authentication)

## Unloading and recovery

Every controller observes selected WebView2 request methods and resource types. It leaves the requests unchanged. A POST, a fetch or XHR request, a download, a frame, a permission request, audio activity or a screen capture request rules out automatic unloading for that controller. Missing monitoring APIs also rule it out. No request content, tokens or form data enter the recovery record.

For a potential unload TeaTab calls the local WebView2 DevTools Protocol API. DOM search counts risky controls, including controls inside closed shadow trees. An isolated script checks document readiness, interaction and state indicators. It returns only two bounded scroll coordinates on success. TeaTab never opens a debugging port, requests matching nodes or installs persistent scripts. Only validated integers enter the scroll command. Session diagnostics record numeric tab IDs and transitions.

A fresh controller navigates to the saved HTTP or HTTPS address using the same profile. This requires a new GET, which can have side effects on sites that misuse GET. Protection and `--unload-seconds=0` are available for sensitive workflows. No application-level session file is written.


## Local policy and benchmark data

Host exceptions are exact normalized hostnames held in the current window. They affect suspension and unloading only. They never enable camera, microphone, capture or other web permissions. A mode switch can enable unloading at any time, so request guards start with the first navigation even in Performance mode.

Automatic sizing reads local physical memory counters. Diagnostics can include memory values and policy settings. They omit site rules, URLs and page titles. The optional public benchmark opens a fixed set of HTTPS pages in fresh temporary profiles. The websites receive ordinary browser requests. The driver checks titles in memory and retains numeric IDs and status events. It never captures public-page screenshots or depends on accounts.

## Bookmarks

The star menu and Ctrl+D save a page title and the committed web address, including query and fragment, in `%LOCALAPPDATA%\TeaTab\Profile\bookmarks.tsv` by default. An explicit test profile uses its own file. The file is plain UTF-8. Anyone able to read this profile can read saved links. Avoid bookmarking secret-bearing URLs. Removing a bookmark changes the list only. WebView2 manages cookies, cache and browsing data separately.

TeaTab checks the file version, size, duplicate URLs and allowed schemes before editing or navigating. It rejects URLs with embedded credentials. The host shows the origin separately from the title and escapes menu shortcuts. Unsupported data is left intact. Close other instances and back up the file before investigating a read error. Updates use a local writer lock and a temporary file in the profile. Bookmark diagnostics contain event names and numeric tab IDs.
