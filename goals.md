# TeaTab goals

## 2027-01-01 · Milestone 6

- Keep installation to one EXE. Make the desktop shortcut optional, remember that choice and preserve profiles during upgrades and removal.
- Keep manual release checks for every normal window. Signed installations can opt into daily checks and installation on clean exit. Restore the previous application if the replacement fails its runtime probe.
- Exercise real Authenticode and installer checks on ephemeral Windows runners with a disposable identity. Production requires the publisher’s trusted certificate. Keep test signatures and private keys out of published artifacts.
- Exercise upgrade compatibility with both published versions and compare the installed browsers with matched local workloads. Retain raw measurements, report missing cases and separate lazy tabs from loaded pages.
- Publish the reviewed merge as v0.3.0 with one unsigned setup EXE. Keep automatic installation restricted to trusted signed builds.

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
