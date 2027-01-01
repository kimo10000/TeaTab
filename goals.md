# TeaTab goals

## 2027-01-01 · Milestone 6

- Keep installation to one EXE. Make the desktop shortcut optional, remember that choice and preserve profiles during upgrades and removal.
- Begin app updates with an explicit check in a normal window. Display both versions and ask before opening the official release page. Defer automatic installation until publisher signing and update verification are in place.
- Compare launch and first-page timing across fresh and reopened test profiles. Expand beyond the two TeaTab builds and existing Edge workloads in later rounds.
- Outstanding work includes a signing identity and release process, installer verification and recovery for in-app updates, broader browser benchmarks, compatibility testing and final release review.

## 2027-01-01 · Milestone 5 accepted

[Pull request 5](https://github.com/kimo10000/TeaTab/pull/5) added opt-in list updates, imported filters, limited element hiding and a local retention trial. The [Windows comparison](https://github.com/kimo10000/TeaTab/actions/runs/53161713760) recorded one win per policy. Live eviction remains LRU. Preserve the shared v0.1.0 filter settings format.

## 2027-01-01 · Milestone 4 accepted

[Pull request 4](https://github.com/kimo10000/TeaTab/pull/4) introduced 18 bundled rules, an exact-host allowlist, a window count and installed-browser measurements. [Release v0.1.0](https://github.com/kimo10000/TeaTab/releases/tag/v0.1.0) targets the reviewed merge. The [Windows workflow](https://github.com/kimo10000/TeaTab/actions/runs/53130836797) publishes a single setup EXE and checks the download against the tested binary.

## 2027-01-01 · Milestone 3 accepted

[Pull request 3](https://github.com/kimo10000/TeaTab/pull/3) added bookmarks, history, downloads, settings, site permissions, password prompts, private windows and opt-in session and crash recovery. The [Windows run](https://github.com/kimo10000/TeaTab/actions/runs/53070764409) installed and reinstalled the single setup EXE, exercised the installed browser and checked profile preservation on removal.

## 2027-01-01 · Milestone 2 accepted

[Pull request 2](https://github.com/kimo10000/TeaTab/pull/2) added lazy tabs, LRU suspension, guarded unloading, same-session restoration, soft budgets and four memory modes. The [Windows run](https://github.com/kimo10000/TeaTab/actions/runs/53061930686) verified the controls and compared five public sites with accelerated test delays. Keep protection, cooldowns and runtime confirmation intact.

## 2026-12-31 · Milestone 1 accepted

[Pull request 1](https://github.com/kimo10000/TeaTab/pull/1) established the native shell, shared profile environment, navigation, full process-tree measurements and the [Windows baseline](https://github.com/kimo10000/TeaTab/actions/runs/52973259451).
