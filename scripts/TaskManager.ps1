# Only local fixture pages are used. Do not write page titles or URLs to logs.
Add-Type -Path "$PSScriptRoot/TaskManager.cs"

function Measure-TaskManager([string]$Phase) {
    foreach ($i in 1..3) {
        Start-Sleep -Milliseconds 1100
        $tree=@(Get-Tree $proc.Id)
        if ($tree.Count -ne 1 -or $tree[0].IDProcess -ne $proc.Id -or $tree[0].WorkingSetPrivate -le 0) {
            throw "Expected an isolated blank browser while measuring $Phase"
        }
        [pscustomobject]@{
            Phase=$Phase; Sample=$i; PrivateWSBytes=$tree[0].WorkingSetPrivate
        } | Export-Csv -LiteralPath "$dir/task-manager.csv" -NoTypeInformation -Append
    }
}

function Invoke-TaskManagerCheck {
    Invoke-TestWindow 'task-manager-empty' @('--mode=performance') {
        param($driver,$proc,$window)
        Measure-TaskManager 'baseline'
        [TeaFixture]::DraftAddress($window,'unfinished search')
        Select-Tool $driver 't'
        Wait-Condition {
            [TaskManagerTest]::Read($window,205,-1) -match '^Performance mode +\| +1 tab$' -and
            [TaskManagerTest]::Read($window,203,-1) -eq '1' -and
            [TaskManagerTest]::Read($window,204,-1) -match '^[0-9]+\.[0-9]%$'
        } 'a stable CPU interval for the initial browser' 15
        foreach ($id in 201,202,209) {
            if ([TaskManagerTest]::Read($window,$id,-1) -notmatch '^[0-9]+\.[0-9] MiB$') {throw "Missing memory counter $id"}
        }
        Measure-TaskManager 'visible'
        if (![TaskManagerTest]::Finish($window,-1)) {throw 'Task manager close failed'}
        Wait-Condition {[TaskManagerTest]::Find($window) -eq [IntPtr]::Zero} 'task manager close'
        if ($proc.HasExited) {throw 'Task manager close exited TeaTab'}
        Wait-Condition {[TeaFixture]::Address($window) -ceq 'unfinished search'} 'restored address draft'
        Measure-TaskManager 'closed'
    }
    $diagnostics=@{Estimate=$false}
    $server = [TeaFixture]::new()
    $origin = "http://127.0.0.1:$($server.Port)"
    try {
        Invoke-TestWindow 'task-manager-tabs' @('--mode=balanced','--protect-site=127.0.0.1',"$origin/page/1","$origin/page/2","$origin/page/3") {
            param($driver,$proc,$window)
            Wait-Title $proc 3
            Wait-Condition {$driver.Trace.Contains('Tab 3 document ready')} 'active fixture'
            Select-Tool $driver 't'
            if ($CaptureWindow -and !$proc.HasExited) {Save-Window $proc "$dir/TeaTab-manager-opening.png"}
            Wait-Condition {
                if ($proc.HasExited) {throw "Unexpected manager exit $($proc.ExitCode)"}
                [TaskManagerTest]::Find($window) -ne [IntPtr]::Zero
            } 'modeless task manager on a live document' 5
            Wait-Condition {[TaskManagerTest]::Read($window,207,0) -match '^1\tWaiting\tSite\t'} 'protected waiting row' 6
            Wait-Condition {[TaskManagerTest]::Read($window,207,2) -match '^3\tActive\tSite\t[^\t]+\t[^\t]+\tFixture 3$'} 'active tab state, input, renderer and title' 6
            Wait-Condition {[int][TaskManagerTest]::Read($window,203,-1) -gt 1} 'browser and renderer process counts' 10
            Wait-Condition {[TaskManagerTest]::Read($window,204,-1) -match '%$'} 'CPU with an active renderer' 20
            # Check attribution separately so a runtime failure cannot hide
            # unrelated lifecycle results. No title or address is logged.
            try {
                Wait-Condition {
                    [TaskManagerTest]::Read($window,207,2) -match '^3\tActive\tSite\t[^\t]+\t~[0-9]+\.[0-9] MiB\tFixture 3$'
                } 'private working set estimate on a single renderer' 12
                $diagnostics.Estimate=$true
            } catch {
                Write-Host 'No single-renderer estimate on the active page'
                Write-Host $driver.Trace
            }
            if ($server.Visits('/page/1') -or $server.Visits('/page/2')) {throw 'Task manager visited a waiting tab'}
            if ($CaptureWindow) {Save-Window $proc "$dir/TeaTab-task-manager.png"}
            if (![TaskManagerTest]::Finish($window,0)) {throw 'Go to tab failed'}
            Wait-Title $proc 1
            Wait-Condition {$server.Visits('/done/1') -eq 1} 'requested tab only'
            if ($server.Visits('/page/2') -or $server.Visits('/page/3') -ne 1 -or [TaskManagerTest]::Find($window) -ne [IntPtr]::Zero) {
                throw 'Task manager selected an unrelated tab or stayed open'
            }
            Select-Tool $driver 't'
            Wait-Condition {[TaskManagerTest]::Read($window,207,2) -match '^3\tWarm\tSite\t'} 'reopened task manager'
            if (![TaskManagerTest]::Finish($window,-1)) {throw 'Reopened task manager close failed'}
            Wait-Condition {[TaskManagerTest]::Find($window) -eq [IntPtr]::Zero} 'second task manager close'
        }
        Invoke-TestWindow 'task-manager-actions' @('--load-all','--mode=performance',
            "$origin/case/1","$origin/case/2","$origin/case/8","$origin/case/9") {
            param($driver,$proc,$window)
            Wait-Title $proc 9
            Wait-Condition {
                foreach ($id in 1,2,8,9) {if ($server.Visits("/ready/$id") -ne 1) {return $false}}
                $server.Visits('/check/scroll-1') -ge 1 -and $driver.Trace.Contains('Tab 4 document ready')
            } 'read-only pages, a draft and a scrolled document'
            # The initial scroll event needs a visible page. Hide it only after
            # the browser reports its position and record a deliberate selection.
            [TeaFixture]::Tab($window,2,4,$false,3)
            Wait-Title $proc 8
            Select-Tool $driver 't'
            Wait-Condition {
                [TaskManagerTest]::Read($window,207,2) -match '^3\tActive\tNone\t[0-9]+s\t' -and
                [TaskManagerTest]::Read($window,207,0) -match '^1\tWarm\tNone\tNone\t' -and
                [TaskManagerTest]::Enabled($window,214)
            } 'active input time and idle background candidates'
            foreach($id in 210,211,212,215) {
                if ([TaskManagerTest]::Enabled($window,$id)) {throw "Unexpected control enabled on active row $id"}
            }
            if (![TaskManagerTest]::Select($window,0)) {throw 'Selecting the first candidate failed'}
            Wait-Condition {[TaskManagerTest]::Enabled($window,211)} 'first unload candidate'
            if (![TaskManagerTest]::Click($window,213)) {throw 'Protect failed'}
            Wait-Condition {
                [TaskManagerTest]::Read($window,207,0) -match '^1\tWarm\tTab\t' -and
                ![TaskManagerTest]::Enabled($window,210) -and ![TaskManagerTest]::Enabled($window,211)
            } 'tab protection blocks both operations'
            if (![TaskManagerTest]::Click($window,213)) {throw 'Unprotect failed'}
            Wait-Condition {[TaskManagerTest]::Enabled($window,210)} 'unprotected background page'
            if (![TaskManagerTest]::Click($window,210)) {throw 'Suspend failed'}
            Wait-Condition {
                [TaskManagerTest]::Read($window,207,0) -match '^1\tSuspended\t' -and
                [TaskManagerTest]::Enabled($window,212)
            } 'confirmed manual suspension'
            if (![TaskManagerTest]::Click($window,212)) {throw 'Resume failed'}
            Wait-Condition {
                [TaskManagerTest]::Read($window,207,0) -match '^1\tWarm\t' -and
                [TaskManagerTest]::Read($window,207,2) -match '^3\tActive\t'
            } 'background resume without a switch'
            if (![TaskManagerTest]::Select($window,3)) {throw 'Selecting scrolled page failed'}
            Wait-Condition {[TaskManagerTest]::Enabled($window,211)} 'eligible scrolled page'
            if (![TaskManagerTest]::Click($window,211)) {throw 'Unload failed'}
            Wait-Condition {
                [TaskManagerTest]::Read($window,207,3) -match '^4\tUnloaded\tNone\t[^\t]+\tNo view\t' -and
                [TaskManagerTest]::Read($window,206,-1) -match '^(No change|[0-9]+\.[0-9] MiB (less|more))$'
            } 'confirmed manual unload and private working set change' 20
            if (![TaskManagerTest]::Click($window,214)) {throw 'Unload eligible tabs failed'}
            Wait-Condition {
                [TaskManagerTest]::Read($window,208,-1) -match '^Unloaded 1 of 2 candidates' -and
                [TaskManagerTest]::Read($window,207,0) -match '^1\tUnloaded\t' -and
                [TaskManagerTest]::Read($window,207,1) -match '^2\tWarm\t' -and
                [TaskManagerTest]::Read($window,207,2) -match '^3\tActive\t' -and
                [TaskManagerTest]::Read($window,206,-1) -match '^(No change|[0-9]+\.[0-9] MiB (less|more))$'
            } 'bulk release retains active page and resumes the refused draft' 25
            if ($CaptureWindow) {Save-Window $proc "$dir/TeaTab-manager-actions.png"}
            if (![TaskManagerTest]::Click($window,212)) {throw 'Restore failed'}
            Wait-Title $proc 9
            Wait-Condition {$server.Visits('/check/scroll-2') -ge 1} 'task manager restores scroll position'
            [TeaFixture]::Tab($window,1,4,$false,3)
            Wait-Title $proc 2
            Wait-Condition {$server.Visits('/check/draft') -gt 0} 'retained draft after manual bulk unload'
            if ($server.Visits('/case/1') -ne 1 -or $server.Visits('/case/2') -ne 1 -or
                $server.Visits('/case/8') -ne 1 -or $server.Visits('/case/9') -ne 2 -or
                [TaskManagerTest]::Find($window) -ne [IntPtr]::Zero) {throw 'Unexpected restore or background reload'}
        }
        Invoke-TestWindow 'task-manager-stop' @('--load-all','--mode=performance',
            "$origin/case/12","$origin/case/13","$origin/case/14") {
            param($driver,$proc,$window)
            Wait-Title $proc 14
            Wait-Condition {
                $driver.Trace.Contains('Tab 1 document ready') -and $driver.Trace.Contains('Tab 2 document ready')
            } 'two background documents for cancellation'
            Select-Tool $driver 't'
            Wait-Condition {[TaskManagerTest]::Enabled($window,214)} 'bulk action ready'
            if (![TaskManagerTest]::StartAndStop($window)) {throw 'Stopping a bulk request failed'}
            Wait-Condition {[TaskManagerTest]::Read($window,208,-1) -eq 'Stopped. Completed 0 of 2.'} 'cancellation before release'
            Start-Sleep -Milliseconds 2300
            if ([TaskManagerTest]::Enabled($window,215) -or $driver.Trace.Contains(' unloaded') -or
                [TaskManagerTest]::Read($window,207,0) -notmatch '^1\tWarm\t' -or
                [TaskManagerTest]::Read($window,207,1) -notmatch '^2\tWarm\t' -or
                [TaskManagerTest]::Read($window,207,2) -notmatch '^3\tActive\t') {throw 'A late callback overrode Stop'}
        }
        Invoke-TestWindow 'task-manager-private' @('--private',"$origin/page/4") {
            param($driver,$proc,$window)
            Wait-Condition {$driver.Trace.Contains('Tab 1 document ready')} 'private fixture'
            Select-Tool $driver 't'
            Wait-Condition {[TaskManagerTest]::Read($window,207,0) -cmatch '^1\tActive\tNone\t[^\t]+\t[^\t]+\tPrivate tab$'} 'private title suppression'
            # Close the owner while its modeless window is still visible.
        }
    } finally {$server.Dispose()}
    if (!$diagnostics.Estimate) {throw 'Single-renderer estimate missing on the local page'}
    Write-Host 'Native task manager verified counters, renderer estimates, timing, protection, suspension, resume, guarded unload, bulk, restore, lazy selection, private titles and shutdown'
}
