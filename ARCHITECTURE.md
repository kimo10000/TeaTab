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
| Explicit release check or due opt-in startup check | [Update checker](src/updates.rs) | A single worker validates a stable version, asset size and optional digest. Normal windows can open the release page. |
| Signed update requested | [Installer worker](src/installer.rs) | Download to a new file, verify size, SHA-256, trusted signer and setup version. Keep a read-only handle through launch. |
| Clean shutdown | [Application](src/app.rs) and [setup](scripts/setup/TeaTab.iss) | Check consent and the session checkpoint. Setup waits for other windows, backs up the old application and probes the installed version. |

Only [fixed HTTPS endpoints](src/https.rs) are available to the list and release workers. They return results through channels. Page traffic uses WebView2. [Security and storage](SECURITY.md) describes profile boundaries, trust decisions and data left on disk.

## Packaging and verification

[Install.ps1](scripts/Install.ps1) checks the release executable for companion runtime dependencies, verifies Microsoft's bootstrapper and builds one [per-user setup EXE](scripts/setup/TeaTab.iss). On hosted Windows runners, [the installer test](scripts/TestInstall.ps1) launches the installed copy with disposable data. The [action map](TESTING.md) and [benchmark protocol](BENCHMARKS.md) describe acceptance criteria and measurement limits.

[Signed upgrade tests](scripts/TestSignedUpdate.ps1) use a separate checkout and temporary certificates on a disposable Windows runner. Only the old test client has a substituted metadata and file transport. The replacement comes from the regular source. No signing key, test certificate or updater override is bundled in development downloads.

## Native task manager

[The modeless window](src/app/monitor.rs) consumes the same two-second [snapshot](src/memory.rs) as the toolbar. It requests one initial sample on opening. Only an open manager retains CPU counters. [CPU aggregation](src/metrics.rs) checks every PID and creation time. Missing samples break the interval. A tab selection posts its stable identity to the host queue and uses normal activation. Closing the dialog releases its state. Private titles and addresses never enter the row labels.

[Manual commands](src/app/management.rs) capture the displayed revision, tab identity, controller and lifecycle. Check them before acting and recheck every queued entry. A suspension gets ten seconds for confirmation. Only the current inspection ticket can release the page. Stop cancels outstanding work and wakes a previously warm page. Ordinary LRU selection pauses during the command. A restoration uses normal activation.

[Renderer estimates](src/app/renderers.rs) match the WebView2 process list to the measured PID and creation time. Discard delayed responses, changed frame membership and ambiguous IDs. A renderer with a single known main frame can supply private resident bytes. Subframe ownership and shared processes remain unassigned. The browser keeps interaction timestamps only in memory and samples input age during continuous foreground ownership of the active tab.
