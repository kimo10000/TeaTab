# TeaTab architecture

## From address entry to a page

The Win32 window, native edit field and Direct2D toolbar can start without WebView2. [The application loop](src/app.rs) owns the tabs and handles events on the UI thread. Window and COM callbacks queue work, so closing a page does not require re-entering a browser callback. [Menu commands](src/menu.rs) come from the active native popup.

[Navigation](src/navigation.rs) normalizes input and rejects unsupported schemes and embedded credentials. The first requested page starts a WebView2 environment for the profile. [The engine](src/engine.rs) opens controllers as needed. Tab identity, controller generation and navigation identifiers let the loop discard stale callbacks. When saved lists exist, the first page waits for the local list worker. An online refresh can finish later.

## How a tab leaves memory

1. A waiting tab has no controller. Selecting it requests the page.
2. Every two seconds, [memory sampling](src/memory.rs) and [tab policy](src/lifecycle.rs) identify an eligible hidden page. A successful suspension must be confirmed by the runtime.
3. At the deadline, [activity guards](src/activity.rs) and [document inspection](src/recovery.rs) can veto unloading. The host checks the original controller and inspection ticket before it closes a controller.
4. Selecting an unloaded tab creates a controller and issues a fresh GET. Same-session recovery tries to restore scroll position. A separate opt-in [profile journal](src/profile.rs) holds eligible URLs for cross-launch recovery.

The [retention trial](src/retention.rs) scores user selections in memory. It neither opens pages nor chooses live eviction candidates.

## Host network activity

| Trigger | Path | Result |
|---|---|---|
| Web page subrequest | [Activity guard](src/activity.rs), [request adapter](src/filtering.rs), [matcher](src/blocking.rs) | The guard sees the original request. A confirmed local response increments the count. |
| Subscription, import or refresh | [Subscription worker](src/subscriptions.rs) and [list store](src/lists.rs) | Validate and compile before a locked revision check and file replacement. Local imports make no subscription request. |
| Document completion | [Element hiding](src/cosmetic.rs) | Opt-in matching selectors apply in the top frame using a fixed style. |
| User requests a version check | [Update checker](src/updates.rs) | A worker validates metadata. The UI offers to open a locally constructed GitHub page. No installer launches. |

Only [fixed HTTPS endpoints](src/https.rs) are available to the list and release workers. They return results through channels. Page traffic uses WebView2. [Security and storage](SECURITY.md) describes profile boundaries, trust decisions and data left on disk.

## Packaging and verification

[Install.ps1](scripts/Install.ps1) checks the release executable for companion runtime dependencies, verifies Microsoft's bootstrapper and builds one [per-user setup EXE](scripts/setup/TeaTab.iss). On hosted Windows runners, [the installer test](scripts/TestInstall.ps1) launches the installed copy with disposable data. The [action map](TESTING.md) and [benchmark protocol](BENCHMARKS.md) describe acceptance criteria and measurement limits.
