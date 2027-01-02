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
        foreach ($id in 201,202) {
            if ([TaskManagerTest]::Read($window,$id,-1) -notmatch '^[0-9]+\.[0-9] MiB$') {throw "Missing memory counter $id"}
        }
        Measure-TaskManager 'visible'
        if (![TaskManagerTest]::Finish($window,-1)) {throw 'Task manager close failed'}
        Wait-Condition {[TaskManagerTest]::Find($window) -eq [IntPtr]::Zero} 'task manager close'
        if ($proc.HasExited) {throw 'Task manager close exited TeaTab'}
        Wait-Condition {[TeaFixture]::Address($window) -ceq 'unfinished search'} 'restored address draft'
        Measure-TaskManager 'closed'
    }
    $server = [TeaFixture]::new()
    $origin = "http://127.0.0.1:$($server.Port)"
    try {
        Invoke-TestWindow 'task-manager-tabs' @('--mode=balanced','--protect-site=127.0.0.1',"$origin/page/1","$origin/page/2","$origin/page/3") {
            param($driver,$proc,$window)
            Wait-Title $proc 3
            Wait-Condition {$driver.Trace.Contains('Tab 3 document ready')} 'active fixture'
            Select-Tool $driver 't'
            Wait-Condition {
                [TaskManagerTest]::Read($window,207,0) -match '^1\tWaiting\tSite\t' -and
                [TaskManagerTest]::Read($window,207,2) -match '^3\tActive\tSite\tFixture 3' -and
                [int][TaskManagerTest]::Read($window,203,-1) -gt 1 -and
                [TaskManagerTest]::Read($window,204,-1) -match '%$'
            } 'active and waiting rows with host protection' 20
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
        Invoke-TestWindow 'task-manager-private' @('--private',"$origin/page/4") {
            param($driver,$proc,$window)
            Wait-Condition {$driver.Trace.Contains('Tab 1 document ready')} 'private fixture'
            Select-Tool $driver 't'
            Wait-Condition {[TaskManagerTest]::Read($window,207,0) -ceq "1`tActive`tNone`tPrivate tab"} 'private title suppression'
            # Close the owner while its modeless window is still visible.
        }
    } finally {$server.Dispose()}
    Write-Host 'Native task manager verified counters, lazy selection, warm state, private title suppression and owner shutdown'
}
