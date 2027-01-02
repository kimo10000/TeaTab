# TeaTab principles

Decisions adopted 2026-12-31. 

1. Protect users and their data first. When goals compete, favor site compatibility, responsiveness, memory and features in that order. A soft budget can request suspension. Only a confirmed suspended page with a verified read-only navigation may unload. On uncertainty, retain it. Never persist private page contents.
2. Keep the Win32 toolbar independent of page content. Use Direct2D, a native edit control and direct WebView2 bindings. Keep the browser sandbox, certificate checks, SmartScreen and runtime user agent intact. No webpage bridge, injected globals or manual default-handler changes.
3. Keep each tab's identity independent of its index. Queue UI events on the owning COM apartment. Give every controller a new generation. Expire inspection tickets and ignore late results to protect restored pages. This protects neighboring tabs during asynchronous startup.
4. The first navigation starts WebView2. Reuse one environment per profile. Timed readings cover the whole process tree. Distinguish resident private pages from commit. Unavailable data must never look like a saving.
5. Reproduce a bug before fixing it. Exercise ordinary and fault paths on Windows. Keep format, lint, unit, mutation and browser checks mandatory. Review the running UI and the measured cost of performance-sensitive changes.
6. Apply policy per window. Save explicit normal-profile preferences. A site exception grants no web permissions. Check the current host before acting. Allow mode changes without losing the original request checks. Take one fresh measurement after a menu closes instead of processing accumulated ticks.
7. Bookmark only a committed web address the user chooses. Preserve unrelated links across concurrent edits and refuse to overwrite an unreadable collection. Keep saved titles and URLs out of diagnostics. A bookmark list must make no network requests.
8. Check InPrivate mode before navigating. Keep private activity outside regular stores. Require explicit permission for origin grants, password saving and session recovery. Never read a saved password. A crash must wait for the user before reconnecting.
9. Ship one setup file. Verify the Microsoft bootstrapper before embedding it, check the runtime before use and keep user data during uninstall.
10. Leave navigation, form submissions and unclassified requests to WebView2. Apply network filters only to eligible subresources. Keep the activity guard independent. Count a block only after the runtime accepts the response.
11. Work on branches. A single maintainer lands reviewed changes through the pull request after the checks pass. Stop for owner review after each milestone. Do not push changes directly to main.
12. Compare policies at equal capacity before changing tab eviction. Keep learning local, optional and transient. Never train on private windows. Fetch third-party lists only with consent. Validate a complete replacement before changing working rules. Never execute downloaded commands.
13. Require consent for app updates. For automatic installation, verify the stable version, digest, Windows trust and same signing certificate. Apply only on clean exit. Private windows never update.

14. Reuse process samples. Require matching process identities across CPU intervals. Never attribute shared process memory to a single tab.
