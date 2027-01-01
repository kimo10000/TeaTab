# The disposable profile and server live across browser launches in each test.
function Select-Tool($Driver,[string]$Keys,[switch]$Capture) {
    [TeaFixture]::OpenTools($Driver.Browser.MainWindowHandle)
    Wait-Condition {$Driver.InMenu} 'TeaTab menu' 5
    foreach ($key in $Keys.ToCharArray()) {
        Wait-Condition {$Driver.InMenu} 'next native menu' 5
        $Driver.MenuKey($key)
        Start-Sleep -Milliseconds 320
    }
    if ($Capture -and $CaptureWindow) {Save-Window $Driver.Browser "$dir/TeaTab-tools.png"}
    Wait-Condition {!$Driver.InMenu} "tools selection $Keys" 6
}

function Invoke-EverydayCheck {
    $server = [TeaFixture]::new()
    $origin = "http://127.0.0.1:$($server.Port)"
    $shared = Join-Path ([IO.Path]::GetTempPath()) ("TeaTab-daily-" + [guid]::NewGuid().ToString('N'))
    $visits = "$shared/history.toml"
    $settings = "$shared/settings.toml"
    $session = "$shared/session.toml"
    $complete = $false
    try {
        Invoke-TestWindow 'daily-first' @("$origin/page/1","$origin/page/2") {
            param($driver,$proc,$window)
            Wait-Title $proc 2
            Wait-Condition {(Test-Path $visits) -and [io.file]::ReadAllText($visits).Contains('/page/2')} 'committed history'
            if ((Test-Path $session) -or $server.Visits('/page/1')) {throw 'Unexpected session data or eager request'}
            Select-Tool $driver 'sr'
            Wait-Condition {(Test-Path $session) -and [io.file]::ReadAllText($session).Contains('clean = false')} 'running session'
            Select-Tool $driver 'sp'
            Wait-Condition {$driver.Trace.Contains('password prompts enabled')} 'effective WebView2 password preference'
            Select-MemoryOption $driver 'e'
            if ($CaptureWindow) {
                [TeaFixture]::OpenTools($window)
                Wait-Condition {$driver.InMenu} 'settings screenshot'
                Start-Sleep -Milliseconds 350
                Save-Window $proc "$dir/TeaTab-tools.png"
                $driver.MenuKey('h')
                Start-Sleep -Milliseconds 400
                $driver.MenuKey('s')
            } else { Select-Tool $driver 'hs' }
            Wait-Condition {[io.file]::ReadAllText($settings).Contains('history = false')} 'pausing history'
        } -SharedProfile $shared
        if (![io.file]::ReadAllText($session).Contains('clean = true')) {throw 'Clean shutdown was not saved'}

        Invoke-TestWindow 'daily-restart' @() {
            param($driver,$proc,$window)
            Wait-Title $proc 2
            Wait-Condition {$driver.Trace.Contains('document ready')} 'restored page'
            if ($server.Visits('/page/1') -or $server.Visits('/page/2') -ne 2 -or
                !$driver.Trace.Contains('Mode Eco ') -or !$driver.Trace.Contains('password prompts enabled')) {
                throw 'Startup did not restore exactly one tab and its profile settings'
            }
            [TeaFixture]::Tab($window,0,2,$false,1)
            Wait-Title $proc 1
            Wait-Condition {$driver.Trace.Contains('Tab 1 document ready')} 'materialized deferred tab'
            if ($server.Visits('/page/1') -ne 1 -or [io.file]::ReadAllText($visits).Contains('/page/1')) {throw 'Deferred request or history pause failed'}
            Select-Tool $driver 'sp'
            Wait-Condition {$driver.Trace.Contains('password prompts disabled')} 'disabling new password saves'
            Select-Tool $driver 'h1'
            Wait-Title $proc 2
            Wait-Condition {$driver.Trace.Contains('Tab 3 document ready')} 'opening history in another tab'
            Select-Tool $driver 'hd1'
            if ([io.file]::ReadAllText($visits).Contains('/page/2')) {throw 'Deletion failed'}
            Select-Tool $driver 'sh'
            [TeaFixture]::Navigate($window,"$origin/seed")
            Wait-Title $proc 90
            Wait-Condition {[io.file]::ReadAllText($visits).Contains('/seed')} 'history recording resumed'
            Select-Tool $driver 'hc'
            Wait-Condition {$driver.Dialog($window,'TeaTab',0,'',6)} 'history confirmation'
            Wait-Condition {$driver.Trace.Contains('history cleared')} 'confirmed clearing'
            if ([io.file]::ReadAllText($visits).Contains('/seed')) {throw 'Visit still present'}
            Select-Tool $driver 'sd'
            Wait-Condition {$driver.Dialog($window,'TeaTab',0,'',6)} 'runtime history confirmation'
            Wait-Condition {$driver.Trace.Contains('runtime history cleared')} 'WebView2 history deletion'
            Select-Tool $driver 'se'
            Wait-Condition {$driver.Dialog($window,'TeaTab',0,'',6)} 'empty password store confirmation'
            Wait-Condition {$driver.Trace.Contains('saved passwords cleared')} 'WebView2 password deletion callback'
        } -SharedProfile $shared
        Write-Host 'Lazy startup, saved settings, password preference readback and both history stores passed'

        $before = (Get-FileHash $session,$settings,$visits).Hash -join ','
        foreach ($round in 1,2) {
            Invoke-TestWindow "daily-private-$round" @('--private',"$origin/isolation") {
                param($driver,$proc,$window)
                Wait-Condition {$proc.Refresh();$proc.MainWindowTitle -eq 'Fixture 91 — TeaTab Private'} 'private profile did not inherit regular or prior private storage'
                if (!$driver.Trace.Contains('private verified')) {throw 'Runtime did not confirm private mode'}
                if ($CaptureWindow -and $round -eq 1) { Save-Window $proc "$dir/TeaTab-private.png" }
                Select-MemoryOption $driver 'b'
            } -SharedProfile $shared
            if (((Get-FileHash $session,$settings,$visits).Hash -join ',') -ne $before) {throw 'Private window modified the normal profile'}
        }
        Write-Host 'WebView2 isolation confirmed across two private windows and the regular window'

        # Kill only this disposable process tree after an actual committed navigation.
        $crash = [TeaWindow]::new($TeaTab,$shared,@())
        try {
            Wait-Title $crash.Browser 90
            Wait-Condition {$crash.Trace.Contains('document ready')} 'active tab before interruption'
            [TeaFixture]::Navigate($crash.Browser.MainWindowHandle,"$origin/page/7")
            Wait-Title $crash.Browser 7
            Wait-Condition {[io.file]::ReadAllText($session).Contains('/page/7')} 'latest crash checkpoint'
            $crash.Browser.Kill($true)
            if (!$crash.Browser.WaitForExit(10000)) {throw 'Test process failed to stop'}
        } finally {$crash.Dispose()}
        Invoke-TestWindow 'daily-recovery' @() {
            param($driver,$proc,$window)
            Wait-Condition {$proc.Refresh();$proc.MainWindowTitle -eq 'New tab — TeaTab'} 'safe crash launch'
            Start-Sleep -Milliseconds 500
            if ($server.Visits('/page/7') -ne 1) {throw 'Crashed page reopened automatically'}
            if ($CaptureWindow) { Save-Window $proc "$dir/TeaTab-recover.png" }
            Select-Tool $driver 'r'
            Wait-Title $proc 7
            if ($server.Visits('/page/7') -ne 2 -or $server.Visits('/page/1') -ne 1) {throw 'Unexpected recovery request count'}
            Select-Tool $driver 'sr'
            if (Test-Path $session) {throw 'Opt-out did not remove snapshot'}
        } -SharedProfile $shared
        Write-Host 'Forced exit recovery waited for consent, restored one page, then erased the snapshot'

        Invoke-TestWindow 'daily-links' @("$origin/page/5") {
            param($driver,$proc,$window)
            Wait-Title $proc 5
            Wait-Condition {$driver.Trace.Contains('document ready')} 'bookmark folder page'
            Select-BookmarkCommand $driver 'b'
            Select-BookmarkCommand $driver 'mn'
            Wait-Condition {$driver.Dialog($window,'Move bookmark to a folder',101,'Study',1)} 'new bookmark folder'
            Wait-Condition {$driver.Trace.Contains('bookmark moved')} 'bookmark folder stored'
            if (![io.file]::ReadAllText("$shared/bookmarks.tsv").Contains("Fixture 5" + [char]9 + 'Study')) {throw 'Bookmark did not move'}
            $copy = Join-Path $shared 'bookmark backup.tsv'
            Select-BookmarkCommand $driver 'e'
            Wait-Condition {$driver.Dialog($window,'Export bookmarks to a new file',-1,$copy,1)} 'bookmark export picker' 8
            Wait-Condition {$driver.Trace.Contains('bookmarks exported') -and (Test-Path $copy)} 'bookmark backup'
            Select-BookmarkCommand $driver 'r'
            Wait-Condition {$driver.Trace.Contains('bookmark removed')} 'remove before import'
            Select-BookmarkCommand $driver 'i'
            Wait-Condition {$driver.Dialog($window,'Merge TeaTab bookmarks',-1,$copy,1)} 'bookmark import picker' 8
            Wait-Condition {$driver.Trace.Contains('bookmarks imported')} 'restore bookmark backup'
            if ((Get-FileHash $copy).Hash -ne (Get-FileHash "$shared/bookmarks.tsv").Hash) {throw 'Bookmark round trip changed data'}
            Select-BookmarkCommand $driver 'mu'
            Wait-Condition {([regex]::Matches($driver.Trace,'bookmark moved')).Count -eq 2} 'return to unfiled'
        } -SharedProfile $shared

        Invoke-TestWindow 'daily-access' @("$origin/page/4") {
            param($driver,$proc,$window)
            Wait-Title $proc 4
            Wait-Condition {$driver.Trace.Contains('document ready')} 'permission test page'
            Select-Tool $driver 'al'
            Wait-Condition {$driver.Trace.Contains('permission changed')} 'site access toggle'
            [TeaFixture]::Navigate($window,"$origin/permission")
            Wait-Title $proc 92
            Wait-Condition {$driver.Trace.Contains('permission allowed')} 'origin-specific grant'
            Select-Tool $driver 'av'
            Wait-Condition {$driver.Trace.Contains('permissions reset')} 'revoke window grants'
            [TeaFixture]::Navigate($window,"http://localhost:$($server.Port)/permission")
            Wait-Condition {$driver.Trace.Contains('permission denied')} 'default deny on second origin'
        } -SharedProfile $shared
        Write-Host 'Native folder management and per-origin permission callbacks passed'

        $file = Join-Path $env:USERPROFILE "Downloads/$($server.DownloadName)"
        if (Test-Path $file) {throw 'Download fixture collision'}
        Invoke-TestWindow 'daily-download' @("$origin/page/8") {
            param($driver,$proc,$window)
            Wait-Title $proc 8
            Wait-Condition {$driver.Trace.Contains('document ready')} 'download source'
            [TeaFixture]::Navigate($window,"$origin/download")
            Wait-Condition {$driver.Trace.Contains('download started')} 'real download operation'
            Wait-Condition {(Test-Path $file) -and [io.file]::ReadAllText($file) -ceq 'TeaTab'} 'WebView2 saved the expected attachment'
            Select-Tool $driver 'dc'
            Wait-Condition {$driver.Trace.Contains('finished downloads cleared')} 'clearing completed entries'
            if (!(Test-Path $file)) {throw 'Clearing transfers removed a file'}
            [TeaFixture]::Navigate($window,"$origin/slow-download")
            Wait-Condition {([regex]::Matches($driver.Trace,'download started')).Count -eq 2} 'slow transfer'
            Select-Tool $driver 'd1p'
            Wait-Condition {$driver.Trace.Contains('download pause requested')} 'pause transfer' 4
            Select-Tool $driver 'd1r'
            Wait-Condition {$driver.Trace.Contains('download resume requested')} 'resume paused transfer' 4
            Select-Tool $driver 'd1c'
            Wait-Condition {$driver.Trace.Contains('download cancellation requested') -and $server.SlowTransferDone} 'stop active transfer' 8
            if (Test-Path (Join-Path $env:USERPROFILE "Downloads/slow-$($server.DownloadName)")) {throw 'Canceled file completed'}
        } -SharedProfile $shared
        Remove-Item -LiteralPath $file
        Write-Host 'Real transfer, known bytes, list clearing, pause, resume and cancellation passed'
        $complete = $true
    } finally {
        $server.Dispose()
        if ($complete) {Remove-Item -LiteralPath $shared -Recurse -Force}
    }
}
