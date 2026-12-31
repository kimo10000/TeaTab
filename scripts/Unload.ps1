# Invoked by Measure.ps1 on an isolated Windows test desktop.
function Save-UnloadSample($Process, [string]$Case, [string]$Phase, $Tracked) {
    foreach ($sample in 1..3) {
        Start-Sleep -Milliseconds 1100
        $tree = @(Get-Tree $Process.Id)
        if ($Process.HasExited -or $Process.Id -notin $tree.IDProcess -or $tree.Count -lt 2) {
            throw 'Lost the measured process tree during the unload case'
        }
        foreach ($p in $tree) {
            $Tracked[$p.IDProcess] = $p.ElapsedTime
            [pscustomobject]@{
                Case=$Case; Phase=$Phase; Sample=$sample; ProcessId=$p.IDProcess
                ParentId=$p.CreatingProcessID; StartCounter=$p.ElapsedTime
                Name=$p.Name; PrivateWSBytes=$p.WorkingSetPrivate; Timestamp100ns=$p.Timestamp_Sys100NS
            }
        }
    }
}

function Invoke-UnloadCheck([bool]$Retain) {
    $case = if ($Retain) {'suspend'} else {'unload'}
    $limit = if ($Retain) {0} else {12}
    $profile = Join-Path ([IO.Path]::GetTempPath()) ("TeaTab-test-" + [guid]::NewGuid().ToString('N'))
    $server = [TeaFixture]::new()
    $origin = "http://127.0.0.1:$($server.Port)"
    $oldProfile = $env:TEATAB_PROFILE_DIR
    $oldDiagnostics = $env:TEATAB_DIAGNOSTICS
    $log = Join-Path $dir "$case.log"
    $proc = $null
    $clean = $false
    $tracked = @{}
    try {
        $env:TEATAB_PROFILE_DIR=$profile
        $env:TEATAB_DIAGNOSTICS='1'
        $arguments=@('--load-all','--warm-tabs=0','--idle-seconds=12',"--unload-seconds=$limit") + @(1..9 | ForEach-Object {"$origin/case/$_"})
        $proc=Start-Process -FilePath $TeaTab -ArgumentList $arguments -PassThru -RedirectStandardError $log
        Write-Host "Starting nine-page $case case, PID $($proc.Id)"
        Wait-Title $proc 9
        $window=$proc.MainWindowHandle
        [TeaFixture]::Place($window)
        Wait-Condition {
            foreach ($id in 1..9) { if ($server.Visits("/ready/$id") -ne 1) {return $false} }
            return $server.Visits('/check/upload') -eq 1 -and $server.Visits('/check/scroll-1') -ge 1
        } 'all documents, the synthetic upload and the initial scroll position'
        [TeaFixture]::Tab($window,7,9,$false,8)
        Wait-Title $proc 8
        $out=Join-Path $dir 'unload.csv'
        Save-UnloadSample $proc $case 'loaded' $tracked | Export-Csv $out -NoTypeInformation -Append
        # Twelve seconds hidden, eight timer ticks for suspension, then time for
        # the asynchronous checks. The trace below verifies every transition.
        Start-Sleep -Seconds 31
        Wait-Title $proc 8
        Save-UnloadSample $proc $case 'settled' $tracked | Export-Csv $out -NoTypeInformation -Append
        foreach ($id in 1..9) {
            if ($server.Visits("/case/$id") -ne 1) { throw "Unexpected background reload of tab $id" }
        }
        if (!$Retain) {
            if ($CaptureWindow) { Save-Window $proc "$dir\TeaTab-unloaded.png" }
            # Remove a discarded neighbor first. Indices shift, controller identities must not.
            [TeaFixture]::Tab($window,0,9,$true,7)
            Start-Sleep -Milliseconds 300
            [TeaFixture]::Tab($window,7,8,$false,6)
            Wait-Title $proc 9
            Wait-Condition { $server.Visits('/check/scroll-2') -ge 1 } 'restored reading position' 12
            if ([TeaFixture]::Address($window) -ne "$origin/case/9" -or $server.Visits('/case/9') -ne 2) {
                throw 'Wrong restored URL or duplicate restore'
            }
            if ($CaptureWindow) { Save-Window $proc "$dir\TeaTab-restored.png" }
            [TeaFixture]::Tab($window,0,8,$false,7)
            Wait-Title $proc 2
            Wait-Condition { $server.Visits('/check/draft') -gt 0 } 'retained draft' 10
            foreach ($id in 3,4,6,7) {
                [TeaFixture]::Tab($window,($id-2),8,$false,0)
                Wait-Title $proc $id
            }
            $server.Unavailable=$true
            [TeaFixture]::Tab($window,3,8,$false,5)
            Wait-Condition { $proc.Refresh(); $proc.MainWindowTitle -eq 'Page unavailable — TeaTab' } 'failed restore on HTTP 503' 12
            if ([TeaFixture]::Address($window) -ne "$origin/case/5") {throw 'Failed restore lost its address'}
            $server.Unavailable=$false
            [TeaFixture]::Click($window,97,69)
            Wait-Title $proc 5
            Wait-Condition { $server.Visits('/ready/5') -eq 2 } 'successful retry'
            if ($server.Visits('/case/5') -ne 3) {throw 'Unexpected restore request count'}
            foreach ($id in 1,2,3,4,6,7,8) {
                if ($server.Visits("/case/$id") -ne 1) {throw "Tab $id was reloaded"}
            }
            if ($server.Visits('/check/upload') -ne 1) {throw 'Upload was replayed'}
        }
        foreach ($p in Get-Tree $proc.Id) { $tracked[$p.IDProcess]=$p.ElapsedTime }
        if (!$proc.CloseMainWindow() -or !$proc.WaitForExit(15000) -or $proc.ExitCode -ne 0) {throw "Unclean $case exit"}
        Wait-Condition {
            $alive=@(Get-CimInstance Win32_PerfRawData_PerfProc_Process -Property IDProcess,ElapsedTime |
                Where-Object {$tracked.ContainsKey($_.IDProcess) -and $tracked[$_.IDProcess] -eq $_.ElapsedTime})
            !$alive.Count
        } "$case processes to exit"
        $clean=$true
        $trace=[IO.File]::ReadAllText($log)
        foreach ($id in 1,2,3,4,5,6,7,9) {
            if ($trace -notmatch "(?m)^Tab $id suspended\s*$") {throw "Missing suspension for $id"}
        }
        if ($trace -match '(?m)^Tab 8 (suspended|unloaded)\s*$') {throw 'Foreground page evicted'}
        $removed=@([regex]::Matches($trace,'(?m)^Tab (\d+) unloaded\s*$') | ForEach-Object {$_.Groups[1].Value} | Sort-Object)
        if ($Retain) {
            if ($removed.Count) {throw 'Disabling unloading had no effect'}
        } else {
            if (($removed -join ',') -ne '1,5,9') {throw "Unexpected unloaded tabs $removed"}
            foreach ($event in '1 closed while unloaded','9 restored','9 scroll restored','5 restore failed','5 restored') {
                if ($trace -notmatch "(?m)^Tab $event\s*$") {throw "Missing $event"}
            }
            Write-Host 'Automatic unloading, closure, shifted selection, scroll, protected content and retry passed'
        }
    } finally {
        if ($null -ne $proc) {
            if (!$proc.HasExited) { $null=$proc.CloseMainWindow(); $null=$proc.WaitForExit(5000) }
            $proc.Dispose()
        }
        if (Test-Path $log) {Get-Content $log | Write-Host}
        $server.Dispose()
        $env:TEATAB_PROFILE_DIR=$oldProfile
        $env:TEATAB_DIAGNOSTICS=$oldDiagnostics
        if ($clean -and (Test-Path -LiteralPath $profile)) { Remove-Item -LiteralPath $profile -Recurse -Force }
    }
}
