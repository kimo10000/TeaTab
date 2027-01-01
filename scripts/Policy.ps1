# Loaded by Measure.ps1. The same isolated app driver is used for public cases.
Add-Type -Path "$PSScriptRoot/WindowTest.cs"

function Invoke-TestWindow([string]$Name,[string[]]$Arguments,[scriptblock]$Scenario,[string]$SharedProfile,[switch]$MeasureLaunch) {
    $profile = if ($SharedProfile) { $SharedProfile } else {
        Join-Path ([IO.Path]::GetTempPath()) ("TeaTab-test-" + [guid]::NewGuid().ToString('N'))
    }
    $pollMs = if ($MeasureLaunch) {5} else {100}
    $started = [Diagnostics.Stopwatch]::StartNew()
    $driver = [TeaWindow]::new($TeaTab, $profile, $Arguments)
    $proc = $driver.Browser
    $clean = $false
    try {
        Wait-Condition {
            $proc.Refresh()
            if ($proc.HasExited) {throw "Unexpected $Name exit"}
            $proc.MainWindowHandle -ne 0 -and (!$MeasureLaunch -or $proc.MainWindowTitle -eq 'New tab — TeaTab')
        } "$Name native window" 30 $pollMs
        $started.Stop()
        $window = $proc.MainWindowHandle
        [TeaFixture]::Place($window)
        if ($MeasureLaunch) {
            & $Scenario $driver $proc $window $started.Elapsed.TotalMilliseconds
        } else { & $Scenario $driver $proc $window }
        $tracked = @{}
        foreach ($p in Get-Tree $proc.Id) { $tracked[$p.IDProcess]=$p.ElapsedTime }
        if (!$proc.CloseMainWindow() -or !$proc.WaitForExit(15000) -or $proc.ExitCode -ne 0) {throw "Unclean $Name exit"}
        $proc.WaitForExit()
        if ('--private' -in $Arguments -and (!$driver.Trace.Contains('private cleanup complete') -or
            $driver.Trace.Contains('private cleanup pending'))) {
            throw "Unconfirmed private profile cleanup in $Name"
        }
        Wait-Condition {
            $alive=@(Get-CimInstance Win32_PerfRawData_PerfProc_Process -Property IDProcess,ElapsedTime |
                Where-Object {$tracked.ContainsKey($_.IDProcess) -and $tracked[$_.IDProcess] -eq $_.ElapsedTime})
            !$alive.Count
        } "$Name descendants to exit"
        $clean = $true
    } finally {
        $driver.Dispose()
        $driver.Trace | Set-Content (Join-Path $dir "$Name.log")
        if (!$clean) {Write-Host $driver.Trace}
        if ($clean -and !$SharedProfile -and (Test-Path -LiteralPath $profile)) {Remove-Item -LiteralPath $profile -Recurse -Force}
    }
}

function Select-MemoryOption($Driver, [string]$Keys, [switch]$Capture) {
    $h = $Driver.Browser.MainWindowHandle
    [TeaFixture]::OpenOptions($h)
    Wait-Condition {$Driver.InMenu} 'RAM menu' 5
    if ($Capture -and $CaptureWindow) {
        Start-Sleep -Milliseconds 400
        Save-Window $Driver.Browser "$dir\TeaTab-options.png"
    }
    foreach ($key in $Keys.ToCharArray()) {
        $Driver.MenuKey($key)
        Start-Sleep -Milliseconds 250
    }
    Wait-Condition {!$Driver.InMenu} "selecting RAM menu item $Keys" 5
}

function Invoke-PolicyCheck {
    $server = [TeaFixture]::new()
    $origin = "http://127.0.0.1:$($server.Port)"
    try {
        # The same server is reachable under two distinct hosts.
        $launch = @('--mode=performance','--idle-seconds=1','--budget-mib=1','--load-all',
            '--protect-site=127.0.0.1',"$origin/page/1","http://localhost:$($server.Port)/page/2","$origin/page/3")
        Invoke-TestWindow 'policy' $launch {
            param($driver,$proc,$window)
            Wait-Title $proc 3
            Wait-Condition {
                $server.Visits('/done/1') -eq 1 -and $server.Visits('/done/2') -eq 1 -and
                $server.Visits('/done/3') -eq 1 -and $driver.Trace.Contains('Tab 2 suspended')
            } 'suspension of the unprotected host'
            if ($driver.Trace -match 'Tab [13] suspended' -or !$driver.Trace.Contains('pressure true')) {
                throw 'Pressure failed to respect site or active tab protection'
            }
            Select-MemoryOption $driver 'k'
            Wait-Condition {$driver.Trace.Contains('Tab 1 suspended')} 'removing the site rule'
            Select-MemoryOption $driver 'k'
            Wait-Condition {$driver.Trace.Contains('Tab 1 resumed for site')} 'waking the other page on this host'
            Select-MemoryOption $driver 'b'
            Wait-Condition {$driver.Trace -match 'Mode Balanced budget Automatic target Some\([1-9][0-9]+\)'} 'automatic budget'
            Select-MemoryOption $driver 'r5' -Capture
            Wait-Condition {$driver.Trace.Contains('Mode Custom budget Fixed(536870912) target Some(536870912)')} '512 MiB preset'
            Select-MemoryOption $driver 'e'
            Wait-Condition {$driver.Trace.Contains('Mode Eco budget Automatic target Some(')} 'Eco mode'
            Select-MemoryOption $driver 'p'
            Wait-Condition {$driver.Trace.Contains('Mode Performance budget Off target None')} 'Performance mode'
            Select-MemoryOption $driver 'c'
            Wait-Condition {([regex]::Matches($driver.Trace,'Mode Custom budget Fixed\(536870912\)')).Count -ge 2} 'restoring custom settings'
            Wait-Title $proc 3
            [TeaFixture]::Tab($window,0,3,$false,2)
            Wait-Title $proc 1
            if ($driver.Trace -match 'Tab 3 suspended|unloaded' -or $server.Visits('/page/1') -ne 1) {
                throw 'A protected page was lost'
            }
            Write-Host 'RAM menu, all four modes, budget presets and exact site protection passed'
        }
    } finally { $server.Dispose() }
}

function Invoke-DeadlineCheck {
    $server = [TeaFixture]::new()
    $origin = "http://127.0.0.1:$($server.Port)"
    try {
        $launch = @('--load-all','--mode=custom','--budget-mib=off','--idle-seconds=1',
            '--unload-seconds=15',"$origin/case/1","$origin/case/8")
        Invoke-TestWindow 'deadline' $launch {
            param($driver,$proc,$window)
            Wait-Title $proc 8
            Wait-Condition {$server.Visits('/ready/1') -eq 1 -and $server.Visits('/ready/8') -eq 1} 'deadline documents'
            Select-MemoryOption $driver 'w0'
            Wait-Condition {$driver.Trace.Contains('warm 0 idle 1 unload 15') -and $driver.Trace.Contains('Tab 1 suspended')} 'changed warm limit' 8
            Select-MemoryOption $driver 'p'
            Wait-Condition {$driver.Trace.Contains('Mode Performance budget Off')} 'pause automatic unloading'
            Start-Sleep -Seconds 18
            if ($driver.Trace.Contains('unloaded')) {throw 'An old deadline survived Performance mode'}
            Select-MemoryOption $driver 'c'
            Wait-Condition {$driver.Trace.Contains('Tab 1 unloaded')} 'deadline from original hide time' 10
            [TeaFixture]::Tab($window,0,2,$false,1)
            Wait-Title $proc 1
            Wait-Condition {$server.Visits('/case/1') -eq 2 -and $driver.Trace.Contains('Tab 1 restored')} 'restored once after mode change'
            Select-MemoryOption $driver 's5'
            Select-MemoryOption $driver 'uo'
            Wait-Condition {$driver.Trace.Contains('warm 0 idle 300 unload 0')} 'suspension delay and disabling unload'
            Write-Host 'Warm count, suspension delay, live unload cancellation and rescheduled restore passed'
        }
    } finally { $server.Dispose() }
}
