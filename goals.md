# TeaTab goals

## 2027-01-01 · Milestone 3

Build everyday browser essentials on the existing Win32 and WebView2 shell. The [delivery sequence](SPEC.md) sets the scope. Keep idle tabs cheap and user data local.

### Scope for owner review

- Organize bookmarks in folders. Merge and export validated TeaTab backups. Preserve unrelated records, including across concurrent edits.
- Make recent history removable and pausable. Observe downloads in the native menu and keep runtime protection intact. Use exact, temporary permission grants.
- Keep private data isolated. Allow users to enable WebView2 password prompts and remove saved credentials. Persist normal profile settings and performance choices.
- Restore eligible session addresses lazily after a clean exit when enabled. After an interruption, wait for an explicit recovery choice.
- Include the requested single-file Windows installer here. Test a per-user install, repeat install, installed browser and removal without deleting user data. Keep every prior workflow check.

Ad filtering, predictive retention, the application updater, signing and publication remain outside this milestone.

## 2027-01-01 · Milestone 2 accepted

[Pull request 2](https://github.com/kimo10000/TeaTab/pull/2) added lazy tabs, LRU suspension, guarded unloading, same-session restoration, soft budgets and four memory modes. The [Windows run](https://github.com/kimo10000/TeaTab/actions/runs/53061930686) verified the controls and compared five public sites with accelerated test delays. Keep protection, cooldowns and runtime confirmation intact.

## 2026-12-31 · Milestone 1 accepted

[Pull request 1](https://github.com/kimo10000/TeaTab/pull/1) established the native shell, shared profile environment, navigation, full process-tree measurements and the [Windows baseline](https://github.com/kimo10000/TeaTab/actions/runs/52973259451).
