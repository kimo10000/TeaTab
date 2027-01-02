# TeaTab engineering lessons

## 2026-12-31 · [[research|Milestone 1]]

- A Windows build passed all six unit tests and exited before showing its first tab. Retain a native launch test and capture startup errors in CI.
- A small display hid the bottom of the window and clipped the tenth title. Use the work area, check compact layouts and inspect actual captured windows.
- Removing the username check originally left the credential test green because the password also caused rejection. Keep separate username-only and password cases.
- Exited processes cannot provide a final CPU sample. Compare PID and process-start identities at both ends of the interval before averaging.
- Avoid per-tab memory claims. A small host does not account for the rendering processes. Keep the host, WebView2 and whole tree visible in reports.
- Reusing Cargo's target directory for a mutated crate allowed the last mutant test binary to run in a clean checkout. Keep both the source and the target directory inside the temporary mutation workspace. Rerun the ordinary tests afterwards.
- A correct window title hid a stale address after Back. Exercise history with the edit control focused and check both fields. Transfer focus only after an accepted command so an unavailable shortcut preserves the draft.
- Hidden documents reported dimensions larger than the actual client area. Capture size on activation as well as load and resize, then check it against the window.
- In [PR run 52974702836](https://github.com/kimo10000/TeaTab/actions/runs/52974702836), a build tool predated its apparent Edge parent by 234 seconds. Check creation order on every parent link before including a process in memory or exit checks. Replaying all six captured samples isolated the unrelated process.
- Holding the protection shortcut can send repeated key-down events in both the native field and the page. Check the previous key state in both paths.
- Removing a background tab leaves the foreground title unchanged. Require a close confirmation alongside the absence of a document request.
- A simulated PID replacement between enumeration and inspection passed the parent age check. Reject the sample if a process started after the snapshot began or enumeration ended unexpectedly.

## 2026-12-31 · [[research|Tab recovery]]

- The same tab can own multiple controllers with overlapping navigation IDs. Give each controller a fresh identity and reject old tickets after selection, closure or timeout.
- A page can replace its URL without adding a history entry. Verify source changes separately and keep such pages in memory.
- A closed shadow root is invisible to the ordinary DOM property. Count matching controls through the engine and exercise a closed shadow editor in the desktop fixture.
- A response can finish with HTTP 503. Verify the document status before applying a saved scroll position. Keep a retry address after failure.
- The first recovery run also logged an unrelated COM error for an injected HTTP 503. Keep a failed document restore distinct from a failed controller operation.

## 2027-01-01 · [[research|Memory policy]]

- A failed wake left an old suspension ticket valid. The regression test reproduced a late callback putting a protected tab back to sleep. Revoke the ticket on every wake attempt and retry when the runtime cannot confirm it.
- The balanced default now has a RAM trigger. Explicitly turn it off to test the warm count in isolation.
- A matching address alone passed a simulated public return with no runtime confirmation. Require title and lifecycle evidence. Reject measurements with missing counters or no WebView2 descendant.

## 2027-01-01 · [[research|Bookmarks]]

- A two-profile test reused the same temporary directory because it used only the process and thread IDs. Give each test profile a unique suffix.
- A stale empty star and a newly saved record in a second window made Ctrl+D delete the record. Determine the intent from the displayed state, then apply that explicit operation to the latest collection under the lock.

## 2027-01-01 · [[research|Profile storage and recovery]]

- A child frame could replace the top-level request method. The regression test failed after a second document request. Keep the first method per navigation and test both a GET with an iframe and a POST followed by a same-address GET.
- A source change could preserve a superseded session URL. Invalidate it on change and wait for verified evidence before saving a replacement.
- Keep the previous session intact until the settings change commits. A stale preference write must leave pending recovery available.
- A failed navigation can leave the same source in place. Retire the prior session entry on the matching completion and only reinstate it from verified GET evidence. Ignore late completions.
- Use the browser’s product version in setup. Read it from the executable to keep both Windows version labels aligned.

## 2027-01-01 · [[research|Network filtering]]

- A rule match can still fail to install a response. The failed-response test verifies that only a successful interception increments the count.
- The on and off cases retain the same request observers. Record the result as a net change for this workload. A separate baseline is needed to isolate the observer cost.
- The first installed filter check timed out and profile deletion reported a sharing violation, hiding the test failure. Print loopback counts on failure and remove a profile only after the harness confirms clean exit.
- A fresh controller can lack a usable source during startup. Allow only its first pending GET as a fallback. Retire that evidence on another document, redirect or completion while retaining separate session verification.
- With separate resource filters the hosted runtime executed all three scripts but logged no script callbacks. Subscribe once to all contexts and classify after the activity check. Keep the network and execution assertions independent.

## 2027-01-01 · [[research|List recovery and retention]]

- A long comment-only response passed a line-count check. Verify source metadata and count parseable rules before replacing a working subscription.
- A large synthetic list crowded out an imported selector. Prioritize custom rules and reserve capacity for site-specific selectors.
- Replaying two small tab sequences produced opposite winners. Keep a loss case in the suite and preserve live LRU until a representative comparison supports a change.
- The first installed list test timed out before the worker started. Pass the native full path to Windows file dialogs and check for a new worker event before waiting for compilation.
- Adding fields to `blocking.toml` made the stable reader reject valid site exceptions. Test the old schema after edits in each version and preserve it during option changes.
- Two installed tests wrote `retention.log`. Give prediction its own output and verify both traces after the unload tests finish.

## 2027-01-01 · [[research|Milestone 6]]

- The release parser tests rejected a valid-looking tag paired with a different installer's URL. Validate the complete release record and construct the page URL locally.
- The startup export fixture rejected a missing round. Check coverage before reporting averages for fresh and reopened profiles.

## 2027-01-01 · [[research|Milestone 5 release checks]]

- A private test passed while its trace still contained a pending cleanup event. A lock lasting 3.4 seconds exceeded the old retry budget. Check root removal on clean exit and fail the installed test if cleanup stays pending.
- The blank redirect timed out in the pull request run. The title alone could not prove that the preceding page had loaded or that the redirect was requested. Check both server events and the final address independently.

## 2027-01-01 · [[research|Signed updates and browser comparisons]]

- Dropping the result receiver left a worker holding the installer file. Signal cancellation at the write boundary and let the worker release the lock before allowing another download.
- Setup signs a copy of the application. Compare the installed bytes with the packaged copy. The original compiler output lacks the signature.
- A successful runtime probe can precede a later setup failure. Keep the backup until setup reports completion.
- A benchmark interval can lose a process or lack a GPU counter. Preserve the unavailable value and report interval coverage.
- The Windows runner rejected a valid signed setup after verifying its hash and certificate. Inno pads its version strings to fixed widths. Accept trailing ASCII spaces only and continue rejecting extra characters, embedded NULs and a different version.
- A forced runtime failure did not confirm restoration from a file callback. Verify the installed application after the copy phase, restore immediately on failure and check both the exit code and the restored hash.
- The first reopened Brave trial failed the page count check. Prime all reopened profiles with a blank launch, select new-tab startup and retain the strict one-request and one-completion checks. Record the separate counts if a trial fails.
- The next Brave trial counted one document but did not exit after a single window close. Avoid requesting a second window on launch. Close each distinct window owned by the test process and still require every tracked process to exit.
- Brave exited correctly in the reopened one-page case but stopped on a five-page close. Its multi-tab confirmation defaults to enabled. Turn that prompt off in the disposable benchmark profile and continue to require a clean process tree.

## 2027-01-02 · Release preparation

- Changing the package to a stable version would give the signing rehearsal two identical version numbers. Set the version of the TeaTab package only in the disposable copy. Verify both manifest files with LF and CRLF line endings.
- The runtime fault test restores the previous executable only during signed updater installs. Describe the ordinary installer’s preflight check separately in release notes.

## 2027-01-02 · Task manager

- A simulated process replacement with the same PID would produce a false CPU delta. Test the creation time as well as the PID. A changed process set breaks that interval.
- Keep drafts attached to the original tab, controller and address. A replacement in the same row must never receive the previous tab’s draft.
- A regression test kept an estimate after the controller set shrank from two owners to one. Require the entire owner set to match at sample and reply. A surviving renderer alone cannot establish exclusive ownership.
- The live manager exited with Windows error 0xC0000005 while reading renderer frames. Keep the WebView2 frame collection alive until its iterator is dropped. Check the browser exit status and a numeric reading on a loaded page before the longer installer tests.
