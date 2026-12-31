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
