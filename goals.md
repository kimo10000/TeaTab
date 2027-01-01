# TeaTab goals

## 2027-01-01 · Milestone 5

- Compare a bounded transition model with least recently used (LRU) retention on actual tab selections. Count warm returns for identical capacities. Exercise traces where either method wins. Keep the experiment optional, local and separate from live eviction until representative evidence favors a change.
- Continue filtering work from Milestone 4. Support EasyList, EasyPrivacy, a local list, opt-in updates and simple cosmetic filtering. Protect saved choices against failed updates. Keep private sessions independent.
- Test the installed browser, including startup filtering, recovery and private isolation. Measure process memory and page loads with full lists. Broader compatibility and realistic switch traces remain open.
- Publish the reviewed merge as v0.2.0 using the one-EXE install path. Keep the application updater and code signing in Milestone 6.

## 2027-01-01 · Milestone 4 accepted

[Pull request 4](https://github.com/kimo10000/TeaTab/pull/4) introduced 18 bundled rules, an exact-host allowlist, a window count and installed-browser measurements. [Release v0.1.0](https://github.com/kimo10000/TeaTab/releases/tag/v0.1.0) targets the reviewed merge. The [Windows workflow](https://github.com/kimo10000/TeaTab/actions/runs/53130836797) publishes a single setup EXE and checks the download against the tested binary.

## 2027-01-01 · Milestone 3 accepted

[Pull request 3](https://github.com/kimo10000/TeaTab/pull/3) added bookmarks, history, downloads, settings, site permissions, password prompts, private windows and opt-in session and crash recovery. The [Windows run](https://github.com/kimo10000/TeaTab/actions/runs/53070764409) installed and reinstalled the single setup EXE, exercised the installed browser and checked profile preservation on removal.

## 2027-01-01 · Milestone 2 accepted

[Pull request 2](https://github.com/kimo10000/TeaTab/pull/2) added lazy tabs, LRU suspension, guarded unloading, same-session restoration, soft budgets and four memory modes. The [Windows run](https://github.com/kimo10000/TeaTab/actions/runs/53061930686) verified the controls and compared five public sites with accelerated test delays. Keep protection, cooldowns and runtime confirmation intact.

## 2026-12-31 · Milestone 1 accepted

[Pull request 1](https://github.com/kimo10000/TeaTab/pull/1) established the native shell, shared profile environment, navigation, full process-tree measurements and the [Windows baseline](https://github.com/kimo10000/TeaTab/actions/runs/52973259451).
