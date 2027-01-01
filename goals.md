# TeaTab goals

## 2027-01-01 · Milestone 3

Build everyday browser essentials on the existing Win32 and WebView2 shell. The [delivery sequence](SPEC.md) sets the scope. Keep idle tabs cheap and user data local.

### Opening increment · Bookmarks

- Save or remove a committed HTTP or HTTPS page with the star menu or Ctrl+D. Open the menu with Ctrl+Shift+O. Keep the current tab when opening a link. Support removing a saved entry without navigating.
- Store only explicitly selected bookmarks. Deduplicate canonical URLs, preserve titles and fragments and isolate profiles. Make no speculative requests. Keep the empty window free of page renderers.
- Handle damaged data and failed updates without losing the old collection. Verify restart, new-tab selection, removal, unsafe addresses, conflicting writer intent and menu title handling.
- Run all previous Windows checks alongside the new native bookmark tests. Keep smoke, format, lint, unit, mutation and full navigation checks mandatory.

### Later Milestone 3 work

1. Extend bookmark organization and implement history with deletion controls. Plan profile isolation before recording browsing activity.
2. Add download management, private windows and permission controls.
3. Implement opt-in session and crash recovery with lazy restoration. Keep private data out of recovery files.
4. Add password saving and persistent settings. Review the data boundaries and test failure paths before milestone review.

Ad filtering, predictive retention, installation, signing and publication remain outside this milestone.

## 2027-01-01 · Milestone 2 accepted

[Pull request 2](https://github.com/kimo10000/TeaTab/pull/2) added lazy tabs, LRU suspension, guarded unloading, same-session restoration, soft budgets and four memory modes. The [Windows run](https://github.com/kimo10000/TeaTab/actions/runs/53061930686) verified the controls and compared five public sites with accelerated test delays. Keep protection, cooldowns and runtime confirmation intact.

## 2026-12-31 · Milestone 1 accepted

[Pull request 1](https://github.com/kimo10000/TeaTab/pull/1) established the native shell, shared profile environment, navigation, full process-tree measurements and the [Windows baseline](https://github.com/kimo10000/TeaTab/actions/runs/52973259451).
