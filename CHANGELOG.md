# TeaTab release history

## Unreleased · Milestone 6

- Check stable releases in a normal window. Signed installations can opt into verified updates on exit or cancel an individual download.
- Verify SHA-256, Windows trust, the exact signing certificate, product version and original filename before launching setup. Back up the executable and check the replacement during upgrades.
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
