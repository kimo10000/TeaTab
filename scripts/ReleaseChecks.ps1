# Run the public GitHub check only on the development branch, with a clean profile.
function Invoke-ReleaseCheck {
    Invoke-TestWindow 'updates' @() {
        param($driver,$proc,$window)
        Wait-Condition {$proc.Refresh(); $proc.MainWindowTitle -eq 'New tab — TeaTab'} 'update check initial window'
        if ($driver.Trace.Contains('update check')) { throw 'Update check started without user input' }
        Select-Tool $driver 'uc'
        Wait-Condition {
            if ($driver.Trace.Contains('update check failed')) { throw 'Could not validate the published TeaTab release' }
            $driver.Trace.Contains('update check complete')
        } 'latest release from GitHub' 90
        if (([regex]::Matches($driver.Trace,'update check started')).Count -ne 1) {throw 'Unexpected number of update checks'}
        Wait-Condition {$driver.Dialog($window,'TeaTab updates',0,'',7)} 'declining to open the release page'
        Start-Sleep -Milliseconds 500
        $proc.Refresh()
        $tree = @(Get-Tree $proc.Id)
        if ($proc.MainWindowTitle -ne 'New tab — TeaTab' -or $tree.Count -ne 1 -or $tree[0].IDProcess -ne $proc.Id) {
            throw 'Checking for a release or declining it started another process'
        }
        [TeaFixture]::OpenTools($window)
        Wait-Condition {$driver.InMenu} 'opening updates again'
        $driver.MenuKey('u')
        Start-Sleep -Milliseconds 500
        if ($CaptureWindow) {Save-Window $proc "$dir/TeaTab-updates.png"}
        $driver.MenuKey('r')
        Wait-Condition {
            [TeaFixture]::Address($window) -cmatch '^https://github\.com/kimo10000/TeaTab/releases/tag/v\d+\.\d+\.\d+$' -and
            $driver.Trace.Contains('document ready')
        } 'opening the explicit versioned GitHub release page' 60
    }
    Write-Host 'User-requested update check, decline without a WebView, and explicit GitHub page verified'
}
