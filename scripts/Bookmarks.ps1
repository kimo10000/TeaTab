# Runs only against a dedicated local test profile. Reopen once without any
# command-line documents to verify that bookmarks themselves do not load URLs.
function Select-BookmarkCommand($Driver,[string]$Keys,[switch]$Capture) {
    [TeaFixture]::OpenBookmarks($Driver.Browser.MainWindowHandle)
    Wait-Condition { $Driver.InMenu } 'bookmark menu' 5
    if ($Capture -and $CaptureWindow) {
        Start-Sleep -Milliseconds 400
        Save-Window $Driver.Browser "$dir\TeaTab-bookmarks.png"
    }
    foreach ($key in $Keys.ToCharArray()) {
        $Driver.MenuKey($key)
        Start-Sleep -Milliseconds 250
    }
    Wait-Condition { !$Driver.InMenu } 'bookmark selection' 5
}

function Invoke-BookmarkCheck {
    $server = [TeaFixture]::new()
    $profileDir = Join-Path ([IO.Path]::GetTempPath()) ("TeaTab-bookmark-" + [guid]::NewGuid().ToString('N'))
    $links = Join-Path $profileDir 'bookmarks.tsv'
    $origin = "http://127.0.0.1:$($server.Port)"
    $complete = $false
    try {
        Invoke-TestWindow 'bookmark-create' @("$origin/page/1#saved") {
            param($driver,$proc,$window)
            Wait-Title $proc 1
            Wait-Condition { $driver.Trace.Contains('Tab 1 document ready') } 'first bookmarkable document'
            if (Test-Path -LiteralPath $links) { throw 'A navigation wrote a bookmark' }
            Select-BookmarkCommand $driver 'b'
            Wait-Condition { $driver.Trace.Contains('Tab 1 bookmark saved') } 'first explicit bookmark'
            [TeaFixture]::Navigate($window,"$origin/page/2")
            Wait-Title $proc 2
            Wait-Condition { ([regex]::Matches($driver.Trace,'Tab 1 document ready')).Count -eq 2 } 'second document'
            Select-BookmarkCommand $driver 'b'
            Wait-Condition { ([regex]::Matches($driver.Trace,'Tab 1 bookmark saved')).Count -eq 2 } 'two explicit bookmarks'
        } -SharedProfile $profileDir
        $entries = [IO.File]::ReadAllLines($links)
        if ($entries.Count -ne 3 -or $entries[1] -cne "$origin/page/2`tFixture 2" -or
            $entries[2] -cne "$origin/page/1#saved`tFixture 1") { throw 'Wrong saved order, title or fragment' }

        Invoke-TestWindow 'bookmark-reopen' @('--mode=performance') {
            param($driver,$proc,$window)
            Wait-Condition { $proc.Refresh(); $proc.MainWindowTitle -eq 'New tab — TeaTab' } 'second launch'
            if ($server.Visits('/page/1') -ne 1 -or $server.Visits('/page/2') -ne 1) {throw 'Speculative bookmark loading'}
            Select-BookmarkCommand $driver '2'
            Wait-Title $proc 1
            Wait-Condition { $driver.Trace.Contains('Tab 2 document ready') } 'saved document in new tab'
            if ([TeaFixture]::Address($window) -cne "$origin/page/1#saved") {throw 'Bookmark target mismatch'}
            Select-BookmarkCommand $driver 'r' -Capture
            Wait-Condition { $driver.Trace.Contains('Tab 2 bookmark removed') } 'remove active bookmark'
            Select-BookmarkCommand $driver 'd1'
            Wait-Condition { ([regex]::Matches($driver.Trace,'Tab 2 bookmark removed')).Count -eq 2 } 'remove other bookmark without visiting'
            if ($server.Visits('/page/1') -ne 2 -or $server.Visits('/page/2') -ne 1) {throw 'Bookmark operation made an extra request'}
            [TeaFixture]::Tab($window,1,2,$true,1)
            Wait-Condition { $proc.Refresh(); $proc.MainWindowTitle -eq 'New tab — TeaTab' } 'original tab preserved'
        } -SharedProfile $profileDir
        if ([IO.File]::ReadAllText($links) -cne "TeaTab bookmarks 1`n") {throw 'Bookmarks were not removed'}

        # A truncated file must leave browsing available and the file intact.
        [IO.File]::WriteAllText($links,'truncated')
        Invoke-TestWindow 'bookmark-invalid' @("$origin/page/3") {
            param($driver,$proc,$window)
            Wait-Title $proc 3
            [TeaFixture]::OpenBookmarks($window)
            Wait-Condition { $driver.Trace.Contains('Tab 1 bookmark unavailable') } 'unreadable bookmark warning'
            Wait-Title $proc 3
        } -SharedProfile $profileDir
        if ([IO.File]::ReadAllText($links) -cne 'truncated') {throw 'Invalid bookmark file was overwritten'}
        $complete = $true
        Write-Host 'Bookmarks persisted across restart, opened once, removed from both menus and preserved damaged data'
    } finally {
        $server.Dispose()
        if ($complete) {Remove-Item -LiteralPath $profileDir -Recurse -Force}
    }
}
