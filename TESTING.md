# Manual checks on Windows 10 and 11

Use the same PC and network for TeaTab and Edge. Record the Windows version, runtime version, TeaTab revision, visible outcome and any provider error code. Use a test account where available. Keep passwords, cookies, one-time codes, session URLs and account details out of logs, screenshots and issue reports.

## Basic checks without accounts

1. Start the executable with no arguments. Confirm the cup icon, a single new tab, a focused address box and a memory reading. No WebView2 processes should belong to this instance yet.
2. Enter `example.org`, then a second site. Check the address after redirects, Back, Forward, Reload, Ctrl+L and Esc. Enter a search containing spaces and non-Latin text.
3. Open nine more tabs with Ctrl+T, load a different page in each, cycle in both directions and close a middle tab. Check selection, address, focus and title after each action.
4. Resize, minimize, restore and move across displays at different scaling settings. Verify that the toolbar stays visible and the page is clipped below it.
5. Close the last tab. Verify in Task Manager that TeaTab and its child processes disappear. Leave WebView2 processes belonging to other applications alone.
6. In a fresh window, open one page. Press Ctrl+L and type a draft. Press Alt+Left and Alt+Right with no history. The draft should remain. After visiting a second page, focus the address field and use Alt+Left. Check that the first URL and page appear together.

## Google sign-in

1. Visit [Google Accounts](https://accounts.google.com/) in Edge to confirm the test account works. Sign out.
2. In TeaTab verify the Google domain and HTTPS, then try the normal sign-in flow. A login page alone does not prove success. Confirm the account page opens and survives a reload.
3. Separately test a trusted site's **Sign in with Google** flow. Check whether it returns to that site with an authenticated session. Sign out afterwards.
4. If Google rejects embedded browsers, record that result and stop. Microsoft [documents this restriction](https://learn.microsoft.com/en-us/microsoft-edge/webview2/concepts/browser-features#google-authentication). Do not change the user agent or copy cookies.

## YouTube

1. Open [YouTube](https://www.youtube.com/) signed out. Play a public video for one minute. Check audio, seeking, captions and a resolution change.
2. Switch tabs and return. Verify that playback and controls remain usable. Test fullscreen entry and exit and note whether the toolbar remains visible.
3. If sign-in succeeds, repeat with an account-only playlist. Keep the signed-in result separate from public playback.

## Subscription video

1. In Edge, play a protected title on a service you already subscribe to. Choose a full episode or film, since a free trailer may use different protection.
2. Open the service's official HTTPS site in TeaTab. Sign in and play the same title for at least a minute. Check audio, seeking, subtitles, fullscreen and switching tabs.
3. Record which step failed if playback is refused. Successful login does not demonstrate protected playback. Keep DRM and browser restrictions intact. Sign out in both browsers.

## Automated action map

| Flow | Observable check |
|---|---|
| Launch and exit | A native title, one host at zero pages, no surviving test processes |
| First navigation | After measuring the empty window, enter a loopback address without a scheme. Verify the fully qualified URL, page title and load signal |
| New tab and edit | Click plus, enter the next local URL and verify its title |
| Origin change | A document replaces itself with about:blank and the native edit field updates |
| Dropped connection | Close the server socket before a response, recover in that tab and return to the existing one |
| Ten live tabs | Each page sends a load beacon. Selecting tabs triggers title and visibility checks |
| Exploration | Twelve repeatable random neighbor switches using seed 631 |
| Navigation | Focus the address bar before Back and Forward. Verify the visible title and address together, then check for a new load signal on Reload |
| Same-page link | Enter a fragment on the current page and verify that the toolbar can still reload it |
| Viewport | Require visible page dimensions on both browsers. Compare TeaTab's content area against the native client bounds in every populated case |
| Close | Native close targets remove each tab in order and the app exits |

The loopback server supplies test documents. They run in the installed engines. No rendering, navigation or memory counter is simulated. Re-run the full Windows workflow before landing changes. The mutation check edits disposable copies of selected conditions and requires the corresponding tests to fail by assertion.

## Milestone 2 lifecycle

| Action | Expected result |
|---|---|
| Launch ten URLs in the deferred workload | Page 10 loads. No other document requests occur before selection. |
| Select tab 9, wait and return to 10 | Tab 10 shows pause bars. WebView2 confirms suspension and resume. The original page becomes visible without another navigation. |
| Close a loaded neighbor and a waiting tab | The active page stays selected and the waiting address never loads. |
| Repeat the original fully loaded comparison | Ten separate load signals precede measurement. Every original navigation and shutdown check still runs. |

The Windows workflow tests both triggers. Round one allows no warm tabs. Round two disables the count limit and sets a 1 MiB soft budget. In both cases the foreground page must survive.

### Further checks on Windows 10 and 11

1. Start with `--warm-tabs=0 --idle-seconds=3 --unload-seconds=0`. Type a second URL and press Ctrl+Shift+Enter. Check the hollow circle and unchanged foreground page. Select the new tab and wait for pause bars on the first.
2. Press Ctrl+Shift+K once and hold the keys. Verify one underline, switch away and confirm protection persists. Toggle it off. Check that an audibly playing page stays awake.
3. Try `--mode=performance`, `--mode=eco` and a custom soft target. Verify that pressure alone cannot bypass the unloading deadline or protection.
4. On a page with a text field, verify the draft survives suspension. Check silent video, live calls and uploads separately. Do not rely on automatic protection for those activities.

## Automatic unloading and restoration

The Windows workflow starts two separate nine-page sessions with identical local content. Both use a 12-second idle threshold and zero warm pages. One disables unloading and the other checks eligibility after 12 seconds. The regular suspension, navigation and memory workloads still run.

| Action | Observable result |
|---|---|
| Leave tab 8 selected | Eight other views suspend. With unloading enabled, only 1, 5 and 9 close their controllers. |
| Leave a draft, muted video, POST, replaced history entry and closed shadow editor | Tabs 2, 3, 4, 6 and 7 stay in memory. The draft survives. No upload repeats. |
| Close unloaded tab 1 and select the last tab | No request for tab 1. Tab 9 makes exactly one new request and reports a scroll position of 735 CSS pixels. |
| Return HTTP 503 while recreating tab 5 | The address remains. Restore service and click Reload. The third request succeeds. |
| Disable unloading | The same eight tabs suspend. None closes its controller automatically. |

A four-tab run disables the count trigger. A two-second age threshold must release the plain document while fetch and session storage keep two other pages intact. The restored document must suspend again without unloading a second time during cooldown.

On a Windows 10 or 11 desktop also check resizing and scaling between unload and restore, offline recovery, Ctrl+Shift+K, real calls, media, uploads, streaming responses, authenticated pages and tabs that change during the eligibility check. A local fixture cannot establish behavior on other websites.

## Live memory controls and public pages

| Action | Evidence required |
|---|---|
| Launch three tabs on two local hostnames, one protected, with a 1 MiB budget | Only the other hidden host suspends. The foreground tab remains visible. |
| Remove the site rule from the RAM menu, then restore it | The matching neighbor suspends, then wakes without another document request. |
| Choose Balanced, 512 MiB, Eco, Performance and Custom | Windows supplies an automatic target. The fixed target is 536870912 bytes. Performance turns it off. Custom recalls it. |
| Choose zero warm pages with a one-second idle time, then Performance | The hidden tab sleeps but stays loaded past the previous 15-second deadline. |
| Return to Custom, then select the unloaded tab | The original hidden time counts. One new request restores it. Set five minutes for suspension and disable unloading through the native menu. |
| Leave the menu open across timer messages | Unit coverage requires one pending measurement. A failed wake invalidates the old ticket before retry. |
| Run the optional public comparison | Check HTTP 200, exact address and an expected title marker before sampling. Require a runtime resume or restore for each sleeping or unloaded tab on return. Reject incomplete pairs. |

On a physical Windows desktop, open the controls with Ctrl+Shift+M. Check keyboard selection, Esc, narrow windows, multiple DPI settings and long hostnames. Confirm a site rule survives switching tabs, leaves a waiting tab unloaded and stops applying after navigation to another host. Confirm a separately protected tab remains protected. Restart to check persisted mode and site choices. Verify per-tab protection expires.

## Milestone 3 · Bookmarks

The Windows check uses its own loopback server and disposable profile. Three successive launches exercise the real menu, file operations and WebView2 navigation.

| Action | Required evidence |
|---|---|
| Load a page without saving | No bookmark file exists. |
| Save a fragment link and a second page from the star menu | Two entries appear with the expected titles and the newer link first. |
| Restart in the same profile without URLs | The blank tab appears. No additional document request occurs. |
| Open the older entry | One navigation opens a second tab. The committed URL retains its fragment. |
| Remove the active entry, then delete the other one from the submenu | No page reloads. Only the format header remains. Closing the new tab reveals the original blank tab. |
| Replace the test list with an incomplete file and restart | Navigation remains functional. Opening bookmarks reports an error and preserves the damaged file. |

Unit tests cover profile isolation, duplicate saves, conflicting changes across windows, failed replacement, invalid URL schemes, malformed records, oversized input and untrusted title handling. Mutation checks exercise address validation, removal and stale state.

On Windows 10 and 11, check Ctrl+D with page focus and with a draft in the address field. Hold the keys and confirm only one toggle. Open Ctrl+Shift+O, dismiss with Esc and check keyboard navigation at multiple DPI settings. Reopen a bookmarked unloaded page from the menu and confirm the existing unloaded tab is preserved.

## Milestone 3 desktop checks

The Windows workflow builds the setup executable, stages it alone in a fresh directory, installs twice and verifies the installed application hash. Its disposable profiles use only loopback test content. It uninstalls after the measurements and checks profile preservation.

| Action | Required observation |
|---|---|
| Open two URLs, enable restoration and password prompts, choose Eco and pause history | Only the selected page loads. WebView2 reports prompts enabled. The running record becomes clean on exit. |
| Restart, switch tabs, disable prompts, open and delete a recent visit | The other tab loads on selection, a paused visit stays absent and the old entry opens in another tab. |
| Resume recording, clear the list, clear engine history and the empty test password store | TeaTab removes its entries. Each WebView2 deletion reports completion. No credentials are entered. |
| Visit a storage marker in two private windows | Neither inherits regular or prior private site storage. Runtime isolation is true. Regular host files keep identical hashes. |
| Terminate the disposable test process tree after a navigation and relaunch | A new tab waits for recovery. Recovery loads only the selected address. Disabling removes the snapshot. |
| Save, move to a named folder and return to unfiled | The saved record moves. Export, remove and import through the native pickers recreate the same bytes. Unfiled links retain the old format. |
| Grant location, request it, revoke and request from another origin | WebView2 receives allow then deny. No location is captured. |
| Download a generated text file and clear the list | Saved bytes match and the file survives clearing. A separate slow transfer can be paused, resumed and canceled before completion. |

Manual checks include physical Windows 10 and 11, keyboard focus at different DPI settings, site-specific credential prompts using a disposable account, policy-restricted machines and a clean machine missing WebView2. Check setup offline on an installed runtime and interrupted setup on a missing runtime. Keep normal profiles out of fault tests.

## Milestone 4 network filtering

The Windows workflow drives the installed TeaTab build. Only the sites are synthetic. The loopback server uses two distinct hosts and checks requests separately from script execution.

| Action | Required observation |
|---|---|
| Navigate to the test page on 127.0.0.1 | A matching script on localhost fails without reaching the server. The same path on the page host and an unrelated third-party script both load and execute. |
| Open Ad filtering, select Allow on, then reload | The counter shows one. The menu change causes no navigation. On explicit reload the previously blocked script executes. |
| Restart using the same profile | The exception still applies. |
| Launch a private window with the same test profile configured | The exception stays outside the private session. Switching filtering off and reloading permits the script. The regular preferences file remains byte-identical. |
| Disable filtering before navigating in a fresh normal window | All scripts execute and no block is recorded. Two pairs in reverse order capture load time and private working sets. |

Manual checks cover real sites, revoking an exception, hostnames longer than 80 characters, a second window changing the saved choices, and reloading after re-enabling filtering. Confirm that site permissions and keep-awake rules remain unchanged.

## GitHub release

Only the reviewed Milestone 7 pull request merged into main from the v0.3.0 base can publish v0.4.0 after the Windows tests pass. Both browser and setup product versions must match the release. Verify the tag points to the merge and the uploaded asset digest matches the tested hash. The separate publishing job fetches the setup artifact from that run, verifies its hash, and checks that exactly one executable was uploaded. It then follows the public README download link without authentication and checks the downloaded bytes. An existing tag for another commit stops publication.

## Milestone 5 trials and lists

| Action in the installed app | Required observation |
|---|---|
| Enable the comparison on tab 4. Visit 1, 2, 3, 4, 1. Turn it off. Start again from tab 1 and visit 2, 3, 4, 1, 3. | Five switches each. Prediction wins 1–0, then LRU wins 1–0. No extra server request, suspension or unload. Both trials erase. |
| Import a local list and turn on element hiding. Try replacing it with HTML. | The third-party script never reaches the server. The matching banner disappears. Failed replacement leaves the saved bytes intact. |
| Open the same URL in private and then as a normal startup URL. | Private uses the starter rules and leaves the normal cache untouched. The first normal page uses the saved rules. |
| Turn filtering off and on, wait for loading, then reload. Remove the list and reload. | Filtering returns, then the removed rule stops blocking. The original import file survives. |
| Import rules and enable element hiding. Reopen the same test profile with v0.1.0 and then the development build. | Branch pushes check both release hashes and use a disposable profile. The stable browser adds and removes a real site exception. The development build retains its copied list and element hiding. A separate unit test checks both new options against the stable schema. |
| Damage a test cache, launch with a URL and confirm reset. | The page opens using starter rules. A byte-identical backup survives reset. |
| Subscribe to each official list, enable updates, age both timestamps in a disposable profile, restart and update manually. | Both sources refresh, the revision advances once per update and both can be removed. This live test runs on pushes to milestone-5. |

For manual coverage, test signed-out news, shopping and video sites. Check essential controls, exceptions, consent dialogs and layout with filters on and off. Do not collect personal browsing traces.

## Milestone 6 setup and updates

| Action | Expected result |
|---|---|
| Install without the desktop shortcut, reinstall with remembered options, then enable it and finally opt out again. | The Start menu shortcut exists throughout. Enabling the option creates the missing shortcut. A later opt-out preserves the existing link. Uninstall removes both while keeping profile data. |
| With automatic checks off, open a blank tab and wait. Choose TeaTab updates → Check for updates. | No automatic request. Exactly one check starts and a native dialog displays installed and latest stable versions. |
| Decline the page prompt and reopen the submenu. | The blank window has no WebView child process. The latest stable version remains visible. |
| Open the versioned release page explicitly. | The native address contains the canonical repository and validated version. The document finishes loading. No executable launches. |
| Simulate a dropped connection, timeouts, a truncated response, a foreign link or an ambiguous asset set in the unit tests. | The check clears stale data, reports failure and allows a retry. Private or overlapping checks never start a worker. |
| Open a private window. | No update menu or request. |
| Enable automatic updates on a signed installation. Cancel the staged file. | One check starts. The staged file cannot be replaced while verified. Cancellation removes it. An immediate restart does not check again. |
| Age the last check, open a private window, then a normal window. | Only the normal window checks. The verified new version installs after the browser exits. The profile is preserved. |
| Supply a mismatched hash, different trusted signer or wrong signed version. | The installed executable stays unchanged. The staged file is removed. |
| Fail the signed updater’s post-copy runtime probe. | Setup fails, restores the previous executable and allows it to launch again. |
| Change between v0.2.0 and development in a Unicode path. | Existing bookmarks reopen and prior history survives each upgrade, downgrade and uninstall. |

The public check and cross-version startup benchmark run on pushes to milestone-6, milestone-7 and main. The application has no test override for a different update server. Test desktop shortcuts only on a clean disposable desktop. Manual checks still include Windows 10, missing Evergreen, a real offline proxy and high-DPI setup screens.

### Release regression checks

Require a completed second test page and the redirect request before checking the native blank address. Every private test window must confirm that its temporary profile root is absent after shutdown. A Windows test holds a file open for 3.4 seconds and checks that cleanup succeeds once the handle closes. A separate simulated permanent lock checks the wait bound.

### Runner coverage

The Windows job tests the normal installer and the real public GitHub metadata and asset endpoints. The manual upgrade test verifies the published v0.2.0 and v0.3.0 installers and browser hashes, upgrades and returns to each version, and checks profile preservation. The updater must reject unsigned automatic installation. The signed upgrade job exercises Windows trust and setup with two temporary test signers and a local release fixture. Neither the certificates nor the alternate transport reach the normal build. The compatibility job exercises a separate Windows Server image. Desktop Windows and hosted Windows Server test results must remain distinct.

## Milestone 7 task manager

The [Windows test](scripts/TaskManager.ps1) uses disposable profiles. On milestone-7 it runs first against a debug build and again against the installed release build. The early check writes its own measurements under a separate task-manager directory. It uses the native menu and inspects only controls owned by the test browser. Unit tests cover shortcut modifiers, key repeat, bad samples, title sanitization and stale drafts.

| User action | Expected result |
|---|---|
| Open Task manager on a new tab and wait for a second reading. | The browser still has one process. CPU becomes numeric and total working set, private working set and private commit are separate. |
| Close the dialog with an unfinished address. | The draft remains available if the original page stayed current. |
| Inspect protected waiting tabs with an active page. | Rows show the correct protection and lifecycle. Background documents receive no requests. |
| Select a waiting tab and choose Go to tab. | Exactly that tab loads. The previous page becomes warm. |
| Select a protected candidate, remove protection and suspend it. | Suspend and Unload are disabled during protection. A confirmed suspension enables Resume. |
| Resume that page in the background. | It becomes warm with no new navigation. The current document remains active. |
| Open the manager after selecting a tab. | Its input age is visible. A never-visited waiting tab has no view. A solitary renderer on a supported runtime has a marked estimate. |
| Unload a scrolled page, then unload eligible tabs with a draft open. | The safe pages release. A refused draft returns to warm. Only a completed release starts a new RAM comparison. |
| Restore the first unloaded page. Return to the form. | The page reloads exactly once at the original position. The unchanged form still contains the draft. |
| Start a batch and immediately press Stop. On a desktop, also test protecting a queued tab. | Remaining pages stay loaded on Stop. A protected candidate stays awake. Late confirmations cannot override these choices. |
| Open the manager in a private window, then exit the browser. | Private titles are masked and the temporary profile and dialog close with their owner. |
| On a desktop, use Shift+Esc with the address or page focused. Press Esc, then try a double-click. | A single manager opens, Esc returns focus and double-click switches to the chosen live tab. |

Review the actual screenshot and task-manager.csv alongside CPU interval coverage. The desktop keyboard and mouse checks supplement the scripted menu and command tests.
