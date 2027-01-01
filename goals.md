# TeaTab goals

## 2027-01-01 · Milestone 4

Integrate network filtering with the existing browser. Follow the [delivery sequence](SPEC.md) and preserve all prior Windows checks.

- First increment. Use adblock-rust with a small bundled rule set for third-party ads and trackers. Show a window count and a switch. Let the user exempt an exact host without granting any other permission. Keep private choices temporary.
- Verify the installed browser against a controlled page. Check server requests, script execution, preference persistence and private isolation. Record the net change in page-load time and resident memory with filtering enabled and disabled.
- Remaining work includes EasyList, EasyPrivacy, custom lists, automatic updates, supported cosmetic filtering, broader site compatibility checks and measurements of full list overhead.
- Publish the reviewed Milestone 4 build as v0.1.0. Link the single tested Windows installer directly from the README and verify the public download.

Predictive retention, the application updater and signing remain outside this milestone.

## 2027-01-01 · Milestone 3 accepted

[Pull request 3](https://github.com/kimo10000/TeaTab/pull/3) added bookmarks, history, downloads, settings, site permissions, password prompts, private windows and opt-in session and crash recovery. The [Windows run](https://github.com/kimo10000/TeaTab/actions/runs/53070764409) installed and reinstalled the single setup EXE, exercised the installed browser and checked profile preservation on removal.

## 2027-01-01 · Milestone 2 accepted

[Pull request 2](https://github.com/kimo10000/TeaTab/pull/2) added lazy tabs, LRU suspension, guarded unloading, same-session restoration, soft budgets and four memory modes. The [Windows run](https://github.com/kimo10000/TeaTab/actions/runs/53061930686) verified the controls and compared five public sites with accelerated test delays. Keep protection, cooldowns and runtime confirmation intact.

## 2026-12-31 · Milestone 1 accepted

[Pull request 1](https://github.com/kimo10000/TeaTab/pull/1) established the native shell, shared profile environment, navigation, full process-tree measurements and the [Windows baseline](https://github.com/kimo10000/TeaTab/actions/runs/52973259451).
