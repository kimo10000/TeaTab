#Requires -Version 7.2
[CmdletBinding()]
param(
    [string]$TeaTab = "$PSScriptRoot\..\target\release\TeaTab.exe",
    [string]$Edge = "${env:ProgramFiles(x86)}\Microsoft\Edge\Application\msedge.exe",
    [string]$OutputDir = "$PSScriptRoot\..\measurements",
    [ValidateRange(1,20)][int]$Rounds = 2,
    [ValidateRange(3,120)][int]$Samples = 5,
    [ValidateRange(3,120)][int]$SettleSeconds = 10,
    [switch]$CaptureWindow,
    [switch]$TaskManagerOnly,
    [switch]$ExerciseBudget,
    [switch]$PublicSites,
    [string]$StableTeaTab
)
$ErrorActionPreference = 'Stop'
Set-StrictMode -Version Latest
$TeaTab = (Resolve-Path $TeaTab).Path
$Edge = (Resolve-Path $Edge).Path
$OutputDir = (New-Item -ItemType Directory -Path $OutputDir -Force).FullName
$dir = Join-Path $OutputDir ([datetime]::UtcNow.ToString('yyyyMMdd-HHmmss-fff'))
$null = New-Item -ItemType Directory $dir
$logical = [Environment]::ProcessorCount
Add-Type -Path "$PSScriptRoot\Fixture.cs"
. "$PSScriptRoot/ProcessTree.ps1"
$rows = [Collections.Generic.List[object]]::new()

function Wait-Condition([scriptblock]$Condition, [string]$Label, [int]$Timeout = 30, [int]$PollMs = 100) {
    $timer = [Diagnostics.Stopwatch]::StartNew()
    do {
        if (& $Condition) { return }
        Start-Sleep -Milliseconds $PollMs
    } while ($timer.Elapsed.TotalSeconds -lt $Timeout)
    throw "Timeout waiting for $Label"
}

function Wait-Title($Process, [int]$Number) {
    Wait-Condition {
        $Process.Refresh()
        if ($Process.HasExited) { throw "Unexpected exit $($Process.ExitCode)" }
        $Process.MainWindowTitle -eq "Fixture $Number — TeaTab"
    } "tab $Number"
}

function Test-Recovery($Process, [string]$Origin, [TeaFixture]$Server) {
    Wait-Title $Process 1
    $window = $Process.MainWindowHandle
    [TeaFixture]::Click($window, 246, 22)
    Wait-Condition { $Process.Refresh(); $Process.MainWindowTitle -eq 'New tab — TeaTab' } 'plus button'
    [TeaFixture]::Navigate($window, "$Origin/page/2")
    Wait-Title $Process 2
    # A title can arrive while WebView2 is still refreshing the address.
    Wait-Condition {
        $Server.Visits('/done/2') -gt 0 -and [TeaFixture]::Address($window) -eq "$Origin/page/2"
    } 'completed second page before redirect'
    [TeaFixture]::Navigate($window, "$Origin/blank")
    Wait-Condition { $Server.Visits('/blank') -gt 0 } 'blank redirect request'
    Wait-Condition { [TeaFixture]::Address($window) -eq 'about:blank' } 'committed blank address'
    [TeaFixture]::Navigate($window, "$Origin/drop")
    Wait-Condition { $Server.Visits('/drop') -gt 0 } 'interrupted network request'
    [TeaFixture]::Navigate($window, "$Origin/page/3")
    Wait-Title $Process 3
    [TeaFixture]::Tab($window, 1, 2, $true, 1)
    Wait-Title $Process 1
    Write-Host 'Plus button, blank address, dropped connection, recovery and neighboring tab passed'
}

function Test-Navigation($Process, [string]$Origin, [TeaFixture]$Server) {
    $window = $Process.MainWindowHandle
    Wait-Title $Process 10
    $active = 9
    foreach ($index in 8..0) {
        $path = "/visible/$($index+1)"
        $prior = $Server.Visits($path)
        [TeaFixture]::Tab($window, $index, 10, $false, $active)
        Wait-Title $Process ($index+1)
        Wait-Condition { $Server.Visits($path) -gt $prior } "document visibility for tab $($index+1)"
        $active = $index
    }
    Write-Host "All ten tab titles verified through native tab switches"
    # Explore a repeatable random walk after checking the main path.
    $rng = [Random]::new(631)
    foreach ($iteration in 1..12) {
        $index = $active + $(if ($active -eq 0) { 1 } elseif ($active -eq 9 -or $rng.Next(2) -eq 0) { -1 } else { 1 })
        [TeaFixture]::Tab($window, $index, 10, $false, $active)
        Wait-Title $Process ($index+1)
        $active = $index
    }
    while ($active -gt 0) {
        [TeaFixture]::Tab($window, ($active-1), 10, $false, $active)
        Wait-Title $Process $active
        $active--
    }
    Write-Host 'Visibility and seeded tab walk passed'
    [TeaFixture]::Navigate($window, "$Origin/page/11")
    Wait-Title $Process 11
    # Focus the native address field before each history command.
    [TeaFixture]::Click($window, 130, 69)
    [TeaFixture]::Click($window, 25, 69)
    Wait-Title $Process 1
    Wait-Condition { [TeaFixture]::Address($window) -eq "$Origin/page/1" } 'address after Back' 5
    [TeaFixture]::Click($window, 130, 69)
    [TeaFixture]::Click($window, 61, 69)
    Wait-Title $Process 11
    Wait-Condition { [TeaFixture]::Address($window) -eq "$Origin/page/11" } 'address after Forward' 5
    Wait-Condition { $Server.Visits('/done/11') -ge 1 } 'first navigation beacon'
    # The title can change before NavigationCompleted changes Stop to Reload.
    Start-Sleep -Milliseconds 500
    $visits = $Server.Visits('/done/11')
    [TeaFixture]::Click($window, 97, 69)
    Wait-Condition { $Server.Visits('/done/11') -gt $visits } 'reload beacon'
    Write-Host "Address entry, back, forward, and reload passed"
    [TeaFixture]::Navigate($window, "$Origin/page/11#section")
    Wait-Condition { [TeaFixture]::Address($window) -eq "$Origin/page/11#section" } 'fragment address'
    Start-Sleep -Milliseconds 500
    $visits = $Server.Visits('/done/11')
    [TeaFixture]::Click($window, 97, 69)
    Wait-Condition { $Server.Visits('/done/11') -gt $visits } 'reload after fragment navigation' 10
    Write-Host "Focused history navigation and reload after a fragment change passed"
    foreach ($left in 10..1) {
        [TeaFixture]::Tab($window, 0, $left, $true, 0)
        if ($left -gt 1) { Wait-Title $Process (12-$left) }
    }
    Write-Host "Closed all ten tabs using their close buttons"
}

function Test-Lifecycle($Process, [TeaFixture]$Server, [int]$Round) {
    $window = $Process.MainWindowHandle
    Wait-Title $Process 10
    foreach ($id in 1..9) {
        if ($Server.Visits("/page/$id") -ne 0) { throw "Deferred page $id loaded before selection" }
    }
    Write-Host 'Nine background URLs made no document requests before selection'
    [TeaFixture]::Tab($window, 8, 10, $false, 9)
    Wait-Title $Process 9
    Wait-Condition { $Server.Visits('/done/9') -eq 1 } 'first deferred page'
    # Allow two timer ticks and the asynchronous callback. Check the runtime
    # confirmation after the process closes its redirected diagnostic stream.
    Start-Sleep -Seconds 6
    if ($CaptureWindow -and $Round -eq 1) {
        Save-Window $Process "$dir\TeaTab-suspended.png"
    }
    $before = $Server.Visits('/visible/10')
    [TeaFixture]::Tab($window, 9, 10, $false, 8)
    Wait-Title $Process 10
    Wait-Condition { $Server.Visits('/visible/10') -gt $before } 'resumed page visibility'
    [TeaFixture]::Tab($window, 8, 10, $true, 9)
    [TeaFixture]::Tab($window, 7, 9, $true, 8)
    Wait-Title $Process 10
    if ($Server.Visits('/page/10') -ne 1 -or $Server.Visits('/page/9') -ne 1) {
        throw 'Returning to a tab caused a new navigation'
    }
}

function Get-Tree([int]$RootId) {
    $all = @(Get-CimInstance Win32_PerfRawData_PerfProc_Process -Property Name,IDProcess,CreatingProcessID,WorkingSetPrivate,PercentProcessorTime,Timestamp_Sys100NS,ElapsedTime)
    Select-ProcessTree $RootId $all
}

function Save-Samples($Process, [int]$Round, [string]$Browser, [int]$Tabs) {
    $previous = @{}
    $tracked = @{}
    for ($sample=0; $sample -le $Samples; $sample++) {
        if ($sample -gt 0) { Start-Sleep -Milliseconds 1100 }
        $tree = @(Get-Tree $Process.Id)
        if ($Process.HasExited -or $Process.Id -notin $tree.IDProcess) { throw "$Browser lost its root process" }
        if ($Browser -like 'TeaTab*' -and $Tabs -gt 0 -and !($tree.Name -match '^msedgewebview2')) {
            throw 'Expected WebView2 descendants'
        }
        if ($Browser -eq 'TeaTab' -and $Tabs -eq 0 -and $tree.Count -ne 1) { throw 'Unexpected process for native empty tab' }
        if ($Browser -eq 'Edge' -and $tree.Count -lt 2) { throw 'Expected Edge descendants' }
        $current = @{}
        foreach ($p in $tree) {
            $key = "$($p.IDProcess)-$($p.ElapsedTime)"
            $current[$key] = $p
            $tracked[$p.IDProcess] = $p.ElapsedTime
            $cpu = $null
            if ($previous.ContainsKey($key)) {
                $prev = $previous[$key]
                $delta = [long]$p.Timestamp_Sys100NS - [long]$prev.Timestamp_Sys100NS
                if ($delta -le 0) { throw 'Non-increasing process counter timestamp' }
                $cpu = 100.0 * ([long]$p.PercentProcessorTime - [long]$prev.PercentProcessorTime) / ($delta * $logical)
            }
            $group = if ($p.IDProcess -eq $Process.Id) { 'Host' }
                elseif ($p.Name -match '^msedgewebview2') { 'WebView2' } else { 'OtherChildren' }
            $rows.Add([pscustomobject]@{
                Round=$Round; Browser=$Browser; Pages=$Tabs; Sample=$sample
                Group=$group; Name=$p.Name; ProcessId=$p.IDProcess; ParentId=$p.CreatingProcessID
                StartCounter=$p.ElapsedTime; Timestamp100ns=$p.Timestamp_Sys100NS
                CPUTime100ns=$p.PercentProcessorTime; CPUPercent=$cpu; PrivateWSBytes=$p.WorkingSetPrivate
            })
        }
        $departed = @($previous.Keys | Where-Object { !$current.ContainsKey($_) }).Count
        $previous = $current
        if (!$sample) { continue }
        $set = @($rows | Select-Object -Last $tree.Count)
        $matched = @($set | Where-Object { $null -ne $_.CPUPercent })
        if (!$matched.Count) { throw 'No CPU intervals matched' }
        $sum = ($set | Measure-Object PrivateWSBytes -Sum).Sum
        $cpuSum = if (!$departed -and $matched.Count -eq $set.Count) {
            "{0:N3}%" -f ($matched | Measure-Object CPUPercent -Sum).Sum
        } else { 'incomplete (process churn)' }
        $hostWS = @($set | Where-Object Group -eq Host)[0].PrivateWSBytes
        $webWS = 0L
        foreach ($row in $set) { if ($row.Group -eq "WebView2") { $webWS += $row.PrivateWSBytes } }
        Write-Host ("{0} round {1} pages {2} sample {3} | total {4:N1} MiB | host {5:N1} MiB | WebView2 {6:N1} MiB | CPU {7}" -f $Browser,$Round,$Tabs,$sample,($sum/1MB),($hostWS/1MB),($webWS/1MB),$cpuSum)
    }
    return $tracked
}

function Invoke-Case([string]$Browser, [int]$Round, [int]$Pages) {
    $profile = Join-Path ([IO.Path]::GetTempPath()) ("TeaTab-test-" + [guid]::NewGuid().ToString('N'))
    $server = [TeaFixture]::new()
    $origin = "http://127.0.0.1:$($server.Port)"
    $oldProfile = $env:TEATAB_PROFILE_DIR
    $oldDiagnostics = $env:TEATAB_DIAGNOSTICS
    $lazy = $Browser -eq 'TeaTab-Lazy'
    $log = if ($lazy) { "$dir\lazy-$Round.log" } else { "$dir\launch-$Round-$Pages.log" }
    $proc = $null
    $clean = $false
    try {
        $urls = @()
        $slots = if ($lazy) { 10 } else { $Pages }
        for ($i=1; $i -le $slots; $i++) { $urls += "$origin/page/$i" }
        $start = @{ PassThru=$true; FilePath=$TeaTab }
        if ($Browser -like 'TeaTab*') {
            $start.RedirectStandardError = $log
            $env:TEATAB_PROFILE_DIR = $profile
            if ($lazy) {
                $env:TEATAB_DIAGNOSTICS = '1'
                if ($ExerciseBudget -and $Round % 2 -eq 0) {
                    Write-Host 'Suspension trigger: private working set above 1 MiB, no count limit'
                    $start.ArgumentList = @('--mode=performance','--budget-mib=1','--idle-seconds=1') + $urls
                } else {
                    Write-Host 'Suspension trigger: zero warm tabs, no memory limit'
                    $start.ArgumentList = @('--warm-tabs=0','--idle-seconds=1','--budget-mib=off') + $urls
                }
            } elseif ($Pages) {
                $start.ArgumentList = @('--load-all','--mode=performance') + $urls
            }
        } else {
            $start.FilePath = $Edge
            if (!$Pages) { $urls = @('about:blank') }
            $start.ArgumentList = @("--user-data-dir=`"$profile`"", '--no-first-run', '--no-default-browser-check',
                '--window-size=1200,800','--new-window') + $urls
        }
        $proc = Start-Process @start
        Write-Host "Starting $Browser PID $($proc.Id) with $Pages test pages"
        Wait-Condition {
            $proc.Refresh()
            if ($proc.HasExited) { throw "Browser exited during startup ($($proc.ExitCode))" }
            $proc.MainWindowHandle -ne 0
        } 'main window'
        [TeaFixture]::Place($proc.MainWindowHandle)
        Wait-Condition {
            if ($lazy) {return $server.Visits('/done/10') -gt 0}
            for ($i=1; $i -le $Pages; $i++) {
                if ($server.Visits("/done/$i") -lt 1) {return $false}
            }
            return $true
        } "$Pages load beacons" 60
        Start-Sleep -Seconds $SettleSeconds
        $viewport = $server.Viewport
        if ($Pages -and $viewport -notmatch '^[1-9]\d*x[1-9]\d*$') {
            throw "Missing visible viewport for $Browser with $Pages pages"
        }
        if ($Pages -and $Browser -like 'TeaTab*') {
            [TeaFixture]::CheckPageBounds($proc.MainWindowHandle, $viewport)
        }
        [pscustomobject]@{Browser=$Browser;Round=$Round;Pages=$Pages;Viewport=$viewport} |
            Export-Csv "$dir\viewports.csv" -Append -NoTypeInformation
        $tracked = Save-Samples $proc $Round $Browser $Pages
        if ($lazy) { Test-Lifecycle $proc $server $Round }
        if ($CaptureWindow -and $Browser -eq 'TeaTab' -and $Round -eq 1) {
            Save-Window $proc "$dir\TeaTab-$Pages.png"
        }
        if ($Pages -eq 0 -and $Browser -eq 'TeaTab') {
            # Start the first renderer from the native edit control after sampling the empty shell.
            $window = $proc.MainWindowHandle
            [TeaFixture]::Navigate($window, "127.0.0.1:$($server.Port)/page/1")
            Wait-Title $proc 1
            Wait-Condition { [TeaFixture]::Address($window) -eq "$origin/page/1" } 'first address'
            Wait-Condition { $server.Visits('/done/1') -gt 0 } 'first live page'
            Write-Host 'Native empty tab started WebView2 on the first typed address'
        }
        if ($Pages -eq 1 -and $Browser -eq 'TeaTab') {
            Test-Recovery $proc $origin $server
        }
        if ($Pages -eq 10 -and $Browser -eq 'TeaTab') {
            Test-Navigation $proc $origin $server
        } else {
            # The first navigation and recovery checks may have started new descendants.
            foreach ($p in (Get-Tree $proc.Id)) { $tracked[$p.IDProcess] = $p.ElapsedTime }
            if (!$proc.CloseMainWindow()) { throw "Could not request window close" }
        }
        if (!$proc.WaitForExit(15000) -or $proc.ExitCode -ne 0) { throw "Unclean exit ($Browser)" }
        Wait-Condition {
            $remaining = @(Get-CimInstance Win32_PerfRawData_PerfProc_Process -Property IDProcess,ElapsedTime |
                Where-Object { $tracked.ContainsKey($_.IDProcess) -and $tracked[$_.IDProcess] -eq $_.ElapsedTime })
            !$remaining.Count
        } "$Browser descendants to exit" 30
        $leftovers = @(Get-CimInstance Win32_Process -Property Name,ProcessId,CommandLine |
            Where-Object { $_.Name -in 'msedge.exe','msedgewebview2.exe','TeaTab.exe' -and $_.CommandLine -like "*$profile*" })
        if ($leftovers.Count) { throw "Remaining profile processes $($leftovers.ProcessId)" }
        $clean = $true
        if ($lazy) {
            $trace = [IO.File]::ReadAllText($log)
            if ($trace -notmatch '(?s)Tab 10 suspended\s+.*?Tab 10 resumed') {
                throw 'WebView2 did not confirm suspension and resume'
            }
            if ($trace -notmatch '(?m)^Tab 8 closed before loading\s*$') {
                throw 'Deferred tab close was not observed'
            }
            foreach ($id in 1..8) {
                if ($server.Visits("/page/$id") -ne 0) { throw "Untouched tab $id issued a request" }
            }
            Write-Host 'WebView2 confirmed suspension and resume without reload'
        }
        Write-Host "$Browser clean exit verified"
    } finally {
        $server.Dispose()
        if ($Browser -like 'TeaTab*' -and (Test-Path $log)) { Get-Content $log | Write-Host }
        $env:TEATAB_PROFILE_DIR = $oldProfile
        $env:TEATAB_DIAGNOSTICS = $oldDiagnostics
        if ($null -ne $proc) {
            if (!$proc.HasExited) { $null = $proc.CloseMainWindow() }
            $proc.Dispose()
        }
        if ($clean -and (Test-Path -LiteralPath $profile)) { Remove-Item -LiteralPath $profile -Recurse -Force }
        $rows | Export-Csv "$dir\processes.csv" -NoTypeInformation
    }
}

function Save-Window($Process,[string]$Path) {
    Add-Type -AssemblyName System.Drawing
    $r = [TeaFixture]::Bounds($Process.MainWindowHandle)
    $bmp = [Drawing.Bitmap]::new($r[2],$r[3])
    $g = [Drawing.Graphics]::FromImage($bmp)
    try {
        $g.CopyFromScreen($r[0], $r[1], 0, 0, $bmp.Size)
        $bmp.Save($Path, [Drawing.Imaging.ImageFormat]::Png)
    } finally { $g.Dispose(); $bmp.Dispose() }
}

[ordered]@{
    utc = [datetime]::UtcNow; os = [Environment]::OSVersion.VersionString
    logicalProcessors = $logical; samples = $Samples; settleSeconds = $SettleSeconds
    rounds = $Rounds; build = (Get-FileHash $TeaTab).Hash
    edge = (Get-Item $Edge).VersionInfo.FileVersion
    webview2Installed = @(Get-ChildItem "${env:ProgramFiles(x86)}\Microsoft\EdgeWebView\Application\*\msedgewebview2.exe" | ForEach-Object { $_.VersionInfo.FileVersion })
    zero = 'Zero content pages. Native new tab vs Edge about:blank'
    deferred = 'TeaTab-Lazy has 1 loaded page and 9 deferred URLs. It is separate from the fully loaded comparison.'
    exerciseBudgetOnEvenRounds = [bool]$ExerciseBudget
} | ConvertTo-Json | Set-Content "$dir\environment.json"
. "$PSScriptRoot/Policy.ps1"
. "$PSScriptRoot/Bookmarks.ps1"
. "$PSScriptRoot/Everyday.ps1"
if ($TaskManagerOnly) {
    . "$PSScriptRoot/TaskManager.ps1"
    Invoke-TaskManagerCheck
    return
}
. "$PSScriptRoot/Filtering.ps1"
$previousFilterCheck = $env:TEATAB_CHECK_FILTER
try {
    $env:TEATAB_CHECK_FILTER = '1'
    Invoke-FilteringCheck
} finally {
    $env:TEATAB_CHECK_FILTER = $previousFilterCheck
}
. "$PSScriptRoot/Retention.ps1"
Invoke-RetentionCheck
. "$PSScriptRoot/Lists.ps1"
Invoke-ListCheck
if ($env:GITHUB_EVENT_NAME -eq 'push' -and $env:GITHUB_REF -in 'refs/heads/milestone-5','refs/heads/milestone-6','refs/heads/milestone-7','refs/heads/main') {
    Invoke-LiveLists
}
. "$PSScriptRoot/ReleaseChecks.ps1"
if ($env:GITHUB_EVENT_NAME -eq 'push' -and $env:GITHUB_REF -in 'refs/heads/milestone-6','refs/heads/milestone-7','refs/heads/main') {
    Invoke-ReleaseCheck
}
. "$PSScriptRoot/TaskManager.ps1"
Invoke-TaskManagerCheck
Invoke-EverydayCheck
Invoke-BookmarkCheck
Invoke-PolicyCheck
Invoke-DeadlineCheck
. "$PSScriptRoot/Unload.ps1"
Invoke-UnloadCheck $false
Invoke-UnloadCheck $true
Invoke-UnloadCheck $false -Retention
if (!(Test-Path -LiteralPath "$Dir/prediction.log") -or
    !(Select-String -LiteralPath "$Dir/prediction.log" -SimpleMatch 'Mode Retention switches 5 lru 0 predicted 1' -Quiet) -or
    !(Select-String -LiteralPath "$Dir/prediction.log" -SimpleMatch 'Mode Retention switches 5 lru 1 predicted 0' -Quiet) -or
    !(Select-String -LiteralPath "$Dir/retention.log" -SimpleMatch 'Tab 3 restored' -Quiet)) {
    throw 'Missing independent prediction and unload guard traces'
}
for ($round=1; $round -le $Rounds; $round++) {
    Invoke-Case 'TeaTab-Lazy' $round 1
    $order = if ($round % 2) { 'TeaTab','Edge' } else { 'Edge','TeaTab' }
    foreach ($browser in $order) {
        foreach ($pages in 0,1,10) { Invoke-Case $browser $round $pages }
    }
}

$totals = foreach ($group in ($rows | Where-Object Sample -gt 0 | Group-Object Browser,Pages,Round,Sample)) {
    $first = $group.Group[0]
    $before = @($rows | Where-Object { $_.Round -eq $first.Round -and $_.Browser -eq $first.Browser -and $_.Pages -eq $first.Pages -and $_.Sample -eq ($first.Sample - 1) })
    foreach ($role in 'Host','WebView2','OtherChildren','Total') {
        $members = @($group.Group | Where-Object { $role -eq 'Total' -or $_.Group -eq $role })
        if (!$members.Count) {continue}
        $previousCount = @($before | Where-Object { $role -eq 'Total' -or $_.Group -eq $role }).Count
        $matches = @($members | Where-Object { $null -ne $_.CPUPercent }).Count
        $stable = $members.Count -eq $matches -and $previousCount -eq $matches
        [pscustomobject]@{
            Browser=$first.Browser; Pages=$first.Pages; Round=$first.Round; Sample=$first.Sample; Group=$role
            Processes=$members.Count; CPUIntervals=$matches; Started=$members.Count-$matches; Exited=$previousCount-$matches
            PrivateMiB=($members | Measure-Object PrivateWSBytes -Sum).Sum / 1MB
            CPUPercent=if ($stable) { ($members | Measure-Object CPUPercent -Sum).Sum } else { $null }
        }
    }
}
$totals | Export-Csv "$dir\totals.csv" -NoTypeInformation
$means = foreach ($group in ($totals | Group-Object Browser,Pages,Group)) {
    $first = $group.Group[0]
    $complete = @($group.Group | Where-Object { $null -ne $_.CPUPercent })
    [pscustomobject]@{
        Browser=$first.Browser; Pages=$first.Pages; Group=$first.Group
        MeanPrivateMiB=[math]::Round(($group.Group | Measure-Object PrivateMiB -Average).Average,2)
        StableIntervals=$complete.Count; Observations=$group.Count
        MeanCPUPercent=if ($complete.Count) { [math]::Round(($complete | Measure-Object CPUPercent -Average).Average,4) } else { $null }
    }
}
$means | Export-Csv "$dir\means.csv" -NoTypeInformation
$means | Format-Table
Write-Host "Raw samples and results saved in $dir"

if ($PublicSites) {
    . "$PSScriptRoot/PublicSites.ps1"
    Invoke-PublicSites
}

if ($StableTeaTab -and $env:GITHUB_REF -in 'refs/heads/milestone-6','refs/heads/milestone-7','refs/heads/main') {
    . "$PSScriptRoot/Startup.ps1"
    Invoke-LaunchComparison
}
