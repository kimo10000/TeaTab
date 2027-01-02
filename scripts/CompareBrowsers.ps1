#Requires -Version 7.2
# Use an unobstructed Windows desktop. Each case owns one disposable profile.
[CmdletBinding()]
param(
    [string]$TeaTab="$PSScriptRoot/../target/release/TeaTab.exe",
    [string]$OutputDir="$PSScriptRoot/../measurements/comparison",
    [string]$Edge,[string]$Chrome,[string]$Brave,[string]$Firefox,
    [ValidateRange(2,20)][int]$Rounds=2,
    [ValidateRange(2,60)][int]$Intervals=2,
    [ValidateRange(30,7200)][int]$IdleSeconds=30,
    [switch]$Full,[switch]$RequireAll,[switch]$SelfTest
)
$ErrorActionPreference='Stop'
Set-StrictMode -Version Latest
. "$PSScriptRoot/ProcessTree.ps1"
. "$PSScriptRoot/CompareCounters.ps1"
Add-Type -Path "$PSScriptRoot/CompareFixture.cs"
Add-Type -Path "$PSScriptRoot/Fixture.cs"
Add-Type -Path "$PSScriptRoot/WindowTest.cs"

function Wait-Probe([scriptblock]$Ready,[string]$What,[int]$Limit=45) {
    $until=[Diagnostics.Stopwatch]::StartNew()
    do {
        if ($proc.HasExited) {throw "$trial exited during $What"}
        if (& $Ready) {return}
        Start-Sleep -Milliseconds 10
    } while ($until.Elapsed.TotalSeconds -lt $Limit)
    throw "$trial timed out during $What"
}

function Find-Browser([string]$Path,[string]$Relative) {
    if ($Path) {return (Resolve-Path -LiteralPath $Path).Path}
    foreach ($base in $env:ProgramFiles,${env:ProgramFiles(x86)},$env:LOCALAPPDATA) {
        if ($base -and (Test-Path -LiteralPath (Join-Path $base $Relative) -PathType Leaf)) {
            return Join-Path $base $Relative
        }
    }
}

function New-ComparisonCommand {
    $start=[Diagnostics.ProcessStartInfo]::new($browsers[$browser])
    $start.UseShellExecute=$false
    $options=switch ($browser) {
        TeaTab {
            $start.Environment['TEATAB_PROFILE_DIR']=$folder
            $null=$start.Environment.Remove('TEATAB_DIAGNOSTICS')
            if ($case -eq 'pressure') {
                # First use an intentionally unreachable soft budget to trigger
                # suspension. Only the larger workload eventually unloads.
                '--mode=performance'; '--budget-mib=1'; '--idle-seconds=1'
                if ($pages -eq 100) {'--unload-seconds=8'}
            } elseif ($case -notin 'seed','session') {
                '--mode=performance'; '--load-all'
            }
        }
        Firefox {
            '-no-remote'; '-profile'; $folder
        }
        default {
            "--user-data-dir=$folder"; '--no-first-run'; '--no-default-browser-check'
            '--window-size=1200,800'
        }
    }
    foreach ($option in $options) {$start.ArgumentList.Add($option)}
    if ($case -ne 'session') {
        for ($i=1;$i -le $pages;$i++) {
            $start.ArgumentList.Add("http://127.0.0.1:$($server.Port)/page/$i")
        }
        if (!$pages -and $browser -ne 'TeaTab') {$start.ArgumentList.Add('about:blank')}
    }
    return $start
}

function Find-ComparisonWindow {
    $wait=[Diagnostics.Stopwatch]::StartNew()
    do {
        $launcher.Refresh()
        if (!$launcher.HasExited -and $launcher.MainWindowHandle -ne 0) {return $launcher}
        # Firefox can pass control to a child launcher. Match only the exact
        # disposable profile in a command line for the same executable.
        if ($browser -eq 'Firefox' -and $wait.ElapsedMilliseconds -ge 100) {
            $candidates=Get-CimInstance Win32_Process -Filter "Name='firefox.exe'" -Property ProcessId,ExecutablePath,CommandLine
            foreach ($c in $candidates) {
                if ($c.ExecutablePath -ine $browsers[$browser] -or !$c.CommandLine -or
                    !$c.CommandLine.Contains($folder,[StringComparison]::OrdinalIgnoreCase)) {continue}
                $candidate=Get-Process -Id $c.ProcessId -ErrorAction SilentlyContinue
                if ($candidate -and $candidate.MainWindowHandle -ne 0) {
                    # Hold a handle so the exit status is still available after close.
                    $null=$candidate.Handle
                    return $candidate
                }
                if ($candidate) {$candidate.Dispose()}
            }
            Start-Sleep -Milliseconds 80
        } elseif ($browser -ne 'Firefox' -and $launcher.HasExited) {throw "$trial exited before its first window"}
        Start-Sleep -Milliseconds 10
    } while ($wait.Elapsed.TotalSeconds -lt 40)
    throw "$trial did not produce a window"
}

function Wait-ComparisonClose {
    # A browser can own more than one native top-level window. Request close
    # once per distinct handle on this test process. Never kill it or accept
    # samples when the process or its descendants remain alive.
    $seen=[Collections.Generic.HashSet[IntPtr]]::new()
    $close=[Diagnostics.Stopwatch]::StartNew()
    do {
        $proc.Refresh()
        if ($proc.HasExited) {break}
        $handle=$proc.MainWindowHandle
        if ($handle -ne 0 -and $seen.Add($handle)) {
            if (!$proc.CloseMainWindow() -and !$proc.HasExited) {
                throw "$trial rejected close on a test window"
            }
        }
    } while (!$proc.WaitForExit(300) -and $close.Elapsed.TotalSeconds -lt 25)
    if (!$proc.HasExited) {throw "$trial still running after closing $($seen.Count) windows"}
    if ($proc.ExitCode -ne 0) {throw "$trial exit code $($proc.ExitCode)"}
    if (!$launcher.HasExited -and !$launcher.WaitForExit(10000)) {throw "$trial launcher still running"}
    $wait=[Diagnostics.Stopwatch]::StartNew()
    do {
        $alive=@(Get-CimInstance Win32_PerfRawData_PerfProc_Process -Property IDProcess,ElapsedTime |
             Where-Object {$tracked.ContainsKey($_.IDProcess) -and $tracked[$_.IDProcess] -eq $_.ElapsedTime})
        if (!$alive.Count) {return}
        Start-Sleep -Milliseconds 400
    } while ($wait.Elapsed.TotalSeconds -lt 30)
    throw "$trial left a measured process running"
}

function Test-Pages([int]$First,[int]$Last) {
    for ($i=$First;$i -le $Last;$i++) {
        if (!$server.Count("done/$i")) {return $false}
    }
    return $true
}

function Select-AdjacentTab([int]$From,[int]$To) {
    $seen=$server.Count("visible/$To")
    $clock=[Diagnostics.Stopwatch]::StartNew()
    [TeaFixture]::Tab($window,($To-1),$pages,$false,($From-1))
    Wait-Probe {
        $proc.Refresh()
        $proc.MainWindowTitle -eq "Bench $To — TeaTab" -and $server.Count("visible/$To") -gt $seen
    } "selecting tab $To"
    return [math]::Round($clock.Elapsed.TotalMilliseconds,1)
}

function Invoke-TabChurn {
    for ($i=2;$i -le 11;$i++) {
        [TeaFixture]::Click($window,246,22)
        Wait-Probe {$proc.Refresh(); $proc.MainWindowTitle -eq 'New tab — TeaTab'} 'adding a tab'
        [TeaFixture]::Navigate($window,"http://127.0.0.1:$($server.Port)/page/$i")
        Wait-Probe {
            $proc.Refresh()
            $proc.MainWindowTitle -eq "Bench $i — TeaTab" -and $server.Count("done/$i") -eq 1
        } "loading new tab $i"
        [TeaFixture]::Tab($window,1,2,$true,1)
        Wait-Probe {$proc.Refresh(); $proc.MainWindowTitle -eq 'Bench 1 — TeaTab'} 'closing the new tab'
    }
    if ($server.Count('page/1') -ne 1) {throw 'Resting document was unexpectedly reloaded'}
}

function Invoke-ComparisonTrial([string]$case,[string]$state) {
    $trial="$round-$browser-$case-$pages-$state"
    Write-Host "Starting $trial"
    $launcher=$proc=$driver=$null
    $tracked=@{}
    $managed=$case -in 'pressure','seed','session','churn'
    $clock=[Diagnostics.Stopwatch]::new()
    $completion=$switchMs=$restoreMs=$retained=$null
    $start=New-ComparisonCommand
    try {
        $server.Start()
        $clock.Start()
        if ($managed) {
            $driver=[TeaWindow]::new($browsers[$browser],$folder,[string[]]$start.ArgumentList)
            $launcher=$driver.Browser
        } else {
            $launcher=[Diagnostics.Process]::Start($start)
        }
        $proc=Find-ComparisonWindow
        $windowMs=[math]::Round($clock.Elapsed.TotalMilliseconds,1)
        $rootProcess=if ($launcher.HasExited) {$proc} else {$launcher}
        $window=$proc.MainWindowHandle
        [TeaFixture]::Place($window)
        $first=if ($case -in 'seed','pressure','session') {$pages} else {1}
        $loaded=if ($pages) {$pages-$first+1} else {0}
        if ($pages) {
            Wait-Probe {Test-Pages $first $pages} 'page load beacons' 60
            $completion=[math]::Round(($first..$pages | ForEach-Object {$server.Loaded($_)} | Measure-Object -Maximum).Maximum,1)
            Wait-Probe {$server.Viewport} 'active viewport' 12
        }
        if ($managed) {
            Wait-Probe {$driver.Trace.Contains("Tab $pages document ready")} 'initial committed document'
        }
        if ($case -eq 'seed') {
            [TeaFixture]::OpenTools($window)
            foreach ($key in 's','r') {
                Wait-Probe {$driver.InMenu} 'settings menu'
                $driver.MenuKey([char]$key)
                Start-Sleep -Milliseconds 320
            }
            Wait-Probe {(Test-Path "$folder/session.toml") -and [IO.File]::ReadAllText("$folder/session.toml").Contains('clean = false')} 'saved restart choice'
        } else {
            if ($case -eq 'pressure') {
                $null=Select-AdjacentTab $pages ($pages-1)
                Wait-Probe {$server.Count("done/$($pages-1)") -eq 1 -and $driver.Trace.Contains("Tab $($pages-1) document ready")} 'second live page'
                $null=Select-AdjacentTab ($pages-1) ($pages-2)
                Wait-Probe {$server.Count("done/$($pages-2)") -eq 1 -and $driver.Trace.Contains("Tab $($pages-2) document ready")} 'third live page'
                $loaded=3
                $expected=if ($pages -eq 100) {'unloaded'} else {'suspended'}
                Wait-Probe {
                    $driver.Trace.Contains('pressure true') -and $driver.Trace.Contains("Tab $pages $expected") -and
                    $driver.Trace.Contains("Tab $($pages-1) $expected")
                } "two inactive tabs $expected"
            }
            if ($case -in 'video','javascript') {
                Wait-Probe { $server.Count('progress/1') -ge 2 -or $server.Count('error/1') } 'active media or script'
            }
            if ($case -eq 'idle') {Start-Sleep -Seconds $IdleSeconds} else {Start-Sleep -Seconds 2}
            $before=$server.Count('progress/1')
            $observations=@(Add-ComparisonSamples 'settled')
            if ($case -in 'video','javascript' -and $server.Count('progress/1') -le $before) {throw "$trial stalled"}
            for ($i=1;$i -le $pages;$i++) {
                $target=[int]($i -gt ($pages-$loaded))
                if ($server.Count("done/$i") -ne $target -or $server.Count("page/$i") -ne $target -or $server.Count("error/$i")) {
                    throw "$trial page $i expected $target, requests $($server.Count("page/$i")), completed $($server.Count("done/$i")), errors $($server.Count("error/$i"))"
                }
            }
            if ($case -eq 'churn') {
                Invoke-TabChurn
                Start-Sleep -Seconds 2
                $later=@(Add-ComparisonSamples 'after-ten-cycles')
                $retained=[math]::Round((Get-ObservedMean $later PrivateMiB)-(Get-ObservedMean $observations PrivateMiB),3)
            }
            if ($case -eq 'session') {
                if (!$driver.Trace.Contains('session reopened')) {throw 'Session restoration was not confirmed'}
                $restoreMs=Select-AdjacentTab $pages ($pages-1)
                Wait-Probe {$server.Count("done/$($pages-1)") -eq 1} 'restored deferred document'
            }
            if ($case -eq 'pressure') {
                $restoreMs=Select-AdjacentTab ($pages-2) ($pages-1)
                $event=if ($pages -eq 100) {'restored'} else {'resumed'}
                Wait-Probe {$driver.Trace.Contains("Tab $($pages-1) $event")} "confirmed $event"
                if ($server.Count("page/$($pages-1)") -ne $(if ($pages -eq 100) {2} else {1})) {throw "Unexpected navigation for $event"}
            }
            if ($browser -eq 'TeaTab' -and $case -eq 'loaded' -and $pages -eq 5) {
                $switchMs=Select-AdjacentTab 5 4
                if ($server.Count('page/4') -ne 1) {throw 'Warm tab caused a new request'}
            }
        }
        foreach ($p in (Get-ComparisonTree $rootProcess.Id)) {$tracked[$p.IDProcess]=$p.ElapsedTime}
        Wait-ComparisonClose
        if ($case -eq 'seed') {
            if (![IO.File]::ReadAllText("$folder/session.toml").Contains('clean = true')) { throw 'Missing clean session' }
            return
        }
        $summary=[pscustomobject]@{
            Trial=$trial; Round=$round; Browser=$browser; Scenario=$case; Profile=$state
            Tabs=$pages; PagesVisited=$loaded; Viewport=$server.Viewport
            WindowMs=$windowMs; LaunchToLoadMs=$completion; SwitchMs=$switchMs; RestoreMs=$restoreMs; RetainedMiB=$retained
            PrivateMiB=Get-ObservedMean $observations PrivateMiB
            CommitMiB=Get-ObservedMean $observations CommitMiB
            Processes=Get-ObservedMean $observations Processes
            CPUPercent=Get-ObservedMean $observations CPUPercent
            CPUIntervals=@($observations | Where-Object {$null -ne $_.CPUPercent}).Count
            PeakEnginePercent=Get-ObservedMean $observations PeakEnginePercent
            GPUIntervals=@($observations | Where-Object {$null -ne $_.PeakEnginePercent}).Count
        }
        $results.Add($summary)
        Write-Host "$trial verified $($summary.PrivateMiB) MiB private, $($summary.CommitMiB) MiB committed"
    } catch {
        if ($driver) {Write-Host $driver.Trace}
        throw
    } finally {
        if ($driver) {$driver.Dispose()}
        elseif ($proc -and !$proc.HasExited) {$null=$proc.CloseMainWindow()}
        if ($proc -and $proc -ne $launcher) {$proc.Dispose()}
        if ($launcher -and !$driver) {$launcher.Dispose()}
    }
}

function Invoke-ComparisonSet([string]$Scenario,[int]$Pages) {
    $folder=Join-Path ([IO.Path]::GetTempPath()) ('teatab-comparison-'+[guid]::NewGuid().ToString('N'))
    $null=New-Item -ItemType Directory -Path $folder
    if ($browser -in 'Chrome','Brave','Edge') {
        # In a new, isolated profile, select new-tab startup rather than
        # restoring the last session in addition to command-line documents.
        $null=New-Item -ItemType Directory -Path "$folder/Default"
        $preferences=@{session=@{restore_on_startup=5}}
        if ($browser -eq 'Brave') {
            # The multi-tab close confirmation otherwise blocks unattended
            # WM_CLOSE. This preference belongs to the new test profile only.
            $preferences.brave=@{enable_window_closing_confirm=$false}
        }
        $preferences | ConvertTo-Json -Depth 3 -Compress | Set-Content "$folder/Default/Preferences" -Encoding ascii
    }
    if ($browser -eq 'Firefox') {
        # Local to this disposable profile. Avoid first-use pages and the
        # multi-tab close prompt, preserving Firefox security defaults.
        @(
            'user_pref("browser.shell.checkDefaultBrowser", false);'
            'user_pref("browser.tabs.warnOnClose", false);'
            'user_pref("browser.startup.page", 0);'
            'user_pref("browser.aboutwelcome.enabled", false);'
            'user_pref("startup.homepage_welcome_url", "");'
            'user_pref("startup.homepage_welcome_url.additional", "");'
        ) | Set-Content -LiteralPath "$folder/user.js" -Encoding ascii
    }
    $server=[CompareFixture]::new($Scenario)
    try {
        if ($Scenario -eq 'session') {
            Invoke-ComparisonTrial seed fresh
            Invoke-ComparisonTrial session reopened
        } else {
            Invoke-ComparisonTrial $Scenario fresh
            if ($Scenario -eq 'loaded' -and $Pages -eq 0) {
                # Warm the browser with a blank window only. This leaves no
                # previous workload document for the browser to reopen.
                if ($browser -in 'Chrome','Edge','Brave') {
                    # Leave caches intact. A Chromium peer may restore an empty
                    # previous window even with an explicit new-tab preference.
                    # This path only exists inside the GUID test profile above.
                    $sessions=Join-Path $folder 'Default/Sessions'
                    if (Test-Path -LiteralPath $sessions -PathType Container) {
                        Remove-Item -LiteralPath $sessions -Recurse -Force
                    }
                }
                $Pages=1
                Invoke-ComparisonTrial $Scenario reopened
            }
        }
    } finally {
        $server.Dispose()
    }
    # A failure leaves the private test path for inspection. Never remove a
    # profile until all recorded processes have exited.
    for ($attempt=1;$attempt -le 8;$attempt++) {
        try {
            if (Test-Path -LiteralPath $folder) {Remove-Item -LiteralPath $folder -Recurse -Force}
            break
        } catch {
            if ($attempt -eq 8) {throw}
            Start-Sleep -Milliseconds 500
        }
    }
}

function Export-Comparison {
    $summary=@(
        '# Browser workload measurements'
        ''
        'Each row averages only complete rounds. Raw counters and interval counts are in the CSV files. A dash means no measurement. Fresh profiles share the OS cache.'
        ''
        'The startup clock begins at process launch. Load ends on the last expected loopback beacon. Window detection includes polling and launcher discovery. Browser toolbars and startup pages may differ.'
        ''
        'Pressure tests visit three documents under a 1 MiB test target. At 50 slots two background tabs suspend. At 100 they unload. Session reopening loads only the selected page. Restore times end at the browser title and visible page beacon.'
        ''
        'Video plays a muted local canvas stream. Script work repeatedly updates a 4 MiB array. Retained memory is the change after ten open and close cycles. GPU figures average the busiest observed engine per sample.'
        ''
        '| Browser | Case | Slots | Profile | Rounds | Window ms | Load ms | Private MiB | Commit MiB | CPU % | GPU % | Processes | Switch ms | Restore ms | Retained MiB |'
        '|---|---|---:|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|'
    )
    foreach ($group in ($results | Group-Object Browser,Scenario,Tabs,Profile)) {
        $first=$group.Group[0]
        if (($group.Group.Round | Sort-Object) -join ',' -ne (1..$Rounds -join ',')) {throw "Incomplete rounds for $($group.Name)"}
        $values=foreach ($metric in 'WindowMs','LaunchToLoadMs','PrivateMiB','CommitMiB','CPUPercent','PeakEnginePercent','Processes','SwitchMs','RestoreMs','RetainedMiB') {
            $v=Get-ObservedMean $group.Group $metric
            if ($null -eq $v) {'–'} else {$v}
        }
        $summary+="| $($first.Browser) | $($first.Scenario) | $($first.Tabs) | $($first.Profile) | $Rounds | $($values -join ' | ') |"
    }
    $summary | Set-Content -LiteralPath "$dir/comparison.md"
    $results | ConvertTo-Json -Depth 4 | Set-Content -LiteralPath "$dir/comparison.json"
}

Test-ComparisonCounters
if ($SelfTest) {
    $handler=[Net.Http.HttpClientHandler]::new()
    $handler.UseProxy=$false
    $client=[Net.Http.HttpClient]::new($handler)
    try {
        foreach ($workload in 'loaded','javascript','video') {
            $server=[CompareFixture]::new($workload)
            try {
                $server.Start()
                $base="http://127.0.0.1:$($server.Port)"
                $page=$client.GetStringAsync("$base/page/1").GetAwaiter().GetResult()
                if (!$page.Contains('Bench 1') -or ($workload -eq 'video' -and !$page.Contains('requestVideoFrameCallback')) -or
                    ($workload -eq 'javascript' -and !$page.Contains('Uint32Array'))) {throw 'Workload page mismatch'}
                $null=$client.GetStringAsync("$base/done/1").GetAwaiter().GetResult()
                if ($server.Loaded(1) -le 0 -or !(Test-Pages 1 1) -or (Test-Pages 1 2)) {throw 'Missing load incorrectly counted'}
                $server.Start()
                if (Test-Pages 1 1) {throw 'Previous load leaked into the next trial'}
            } finally {$server.Dispose()}
        }
    } finally {$client.Dispose()}
    Write-Host 'Comparison counters, workload pages and missing load checks passed'
    return
}
if (!$IsWindows) {throw 'Requires a Windows desktop'}
$browsers=[ordered]@{
    Brave=Find-Browser $Brave 'BraveSoftware/Brave-Browser/Application/brave.exe'
    Firefox=Find-Browser $Firefox 'Mozilla Firefox/firefox.exe'
    TeaTab=(Resolve-Path -LiteralPath $TeaTab).Path
    Chrome=Find-Browser $Chrome 'Google/Chrome/Application/chrome.exe'
    Edge=Find-Browser $Edge 'Microsoft/Edge/Application/msedge.exe'
}
$versions=[ordered]@{}
foreach ($name in @($browsers.Keys)) {
    if (!$browsers[$name]) {
        if ($RequireAll) {throw "$name is required but missing"}
        Write-Warning "$name is unavailable. No values will be inferred."
        $browsers.Remove($name)
        $versions[$name]=$null
    } else {
        $versions[$name]=(Get-Item -LiteralPath $browsers[$name]).VersionInfo.ProductVersion
    }
}
$dir=(New-Item -ItemType Directory -Force -Path $OutputDir).FullName
$dir=(New-Item -ItemType Directory -Path (Join-Path $dir ([datetime]::UtcNow.ToString('yyyyMMdd-HHmmss-fff')))).FullName
$logical=[Environment]::ProcessorCount
$hasGPU=$null -ne (Get-CimClass -ClassName Win32_PerfFormattedData_GPUPerformanceCounters_GPUEngine -ErrorAction SilentlyContinue)
[pscustomobject]@{
    OS=[Environment]::OSVersion.VersionString; LogicalProcessors=$logical; Versions=$versions
    TeaTabHash=(Get-FileHash -LiteralPath $browsers.TeaTab).Hash
    Rounds=$Rounds; Intervals=$Intervals; Full=$Full.IsPresent; IdleSeconds=$IdleSeconds; GPUCounterClass=$hasGPU
} | ConvertTo-Json -Depth 4 | Set-Content -LiteralPath "$dir/environment.json"
$results=[Collections.Generic.List[object]]::new()
$raw=[Collections.Generic.List[object]]::new()
$intervalRows=[Collections.Generic.List[object]]::new()
try {
    for ($round=1;$round -le $Rounds;$round++) {
        $names=@($browsers.Keys)
        if ($round%2 -eq 0) {[array]::Reverse($names)}
        foreach ($browser in $names) {
            foreach ($count in 0,1,5,10,20) {Invoke-ComparisonSet loaded $count}
            Invoke-ComparisonSet javascript 1
            Invoke-ComparisonSet video 1
            if ($Full) {Invoke-ComparisonSet idle 1}
        }
        if ($Full) {
            $browser='TeaTab'
            Invoke-ComparisonSet pressure 50
            Invoke-ComparisonSet pressure 100
            Invoke-ComparisonSet session 5
            Invoke-ComparisonSet churn 1
        }
    }
    Export-Comparison
} finally {
    $raw | Export-Csv "$dir/processes.csv" -NoTypeInformation
    $intervalRows | Export-Csv "$dir/intervals.csv" -NoTypeInformation
    $results | Export-Csv "$dir/trials.csv" -NoTypeInformation
}
Write-Host "Verified $($results.Count) browser trials in $dir"
