# TeaTab goals

## 2027-01-02 · Milestone 7

- Complete the native task manager in [section 7](SPEC.md). Use Shift+Esc or Tools for two-second process totals, protection, lifecycle and foreground interaction times. Opening the window must leave waiting pages untouched and private titles hidden.
- Let users suspend, resume, protect, restore and unload individual tabs or unload eligible background tabs in sequence. Require the same checks as automatic unload. Preserve the live LRU policy.
- Show an estimate only for a uniquely owned main renderer. Distinguish private working set, total working sets and committed memory. Measure the net private RAM change around a successful manual unload.
- Release v0.4.0 through the reviewed merge. Keep v0.3.0 available and verify that upgrading and rolling back preserve the profile.

## 2027-01-02 · Milestone 6 accepted

[Pull request 6](https://github.com/kimo10000/TeaTab/pull/6) added update checks, optional desktop shortcuts and signed upgrade support. [v0.3.0](https://github.com/kimo10000/TeaTab/releases/tag/v0.3.0) remains unsigned with manual upgrades. The [comparison](https://github.com/kimo10000/TeaTab/actions/runs/53221135737) covered 98 local trials.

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
