# TeaTab release history

## [v0.4.0](https://github.com/kimo10000/TeaTab/releases/tag/v0.4.0) · 2027-01-02

- Close TeaTab and run the unsigned Windows installer manually to upgrade. Setup preserves your profile.
- Open the native task manager with Shift+Esc. View private memory, CPU, process count and tab state while browsing. Switch to a tab by selecting its row. Private windows hide page titles.
- Suspend, resume, protect, unload and restore tabs in the manager. Unload eligible background tabs together or stop the queue. Retain unsafe pages and wake previously warm pages on refusal.
- Show the time since the last observed interaction, summed working sets, private memory of a single-owner renderer when available and the measured change after a manual unload.

## [v0.3.0](https://github.com/kimo10000/TeaTab/releases/tag/v0.3.0) · 2027-01-02

- Check for new versions from the TeaTab updates menu. The public installer is unsigned. Close TeaTab and run the new installer manually to upgrade. Private windows skip update checks.
- In signed builds, opt into verified updates on exit or cancel a pending download. The signed updater checks the SHA-256 digest, Windows trust, exact certificate, version and filename. It backs up the executable and restores it if the replacement fails the runtime check.
- Choose whether setup should create a missing desktop shortcut. Reinstalling remembers the choice and preserves existing shortcuts.
- Test the signed upgrade path and compatibility with earlier installations. Compare startup and local browsing across TeaTab, Edge, Chrome, Brave and Firefox. Export the measurements as CSV, JSON and Markdown.

## [v0.2.0](https://github.com/kimo10000/TeaTab/releases/tag/v0.2.0) · 2027-01-01

- Subscribe to EasyList or EasyPrivacy, refresh manually or opt into four-day updates. Import one local text list and optionally hide elements matching supported class and ID selectors.
- Keep the last working rules after failed updates and back up damaged list data before resetting. Private windows keep the starter rules.
- Compare recent-use and next-tab retention locally. Each policy won one controlled trial. Live suspension still uses least recent use.
- Close TeaTab and run the new setup EXE to upgrade. Filter settings shared with v0.1.0 keep their original format.

## [v0.1.0](https://github.com/kimo10000/TeaTab/releases/tag/v0.1.0) · 2027-01-01

- First public Windows x64 installer. Includes native navigation, lazy tabs, memory controls, guarded unloading and restoration.
- Added history, bookmarks, downloads, private windows, site permissions, optional password saving and opt-in crash recovery.
- Shipped starter ad and tracker filtering with 18 rules, a blocked-request count and exact-host exceptions.
