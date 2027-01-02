# A pair uses a clean profile followed by a relaunch on the same directory.
# Keep the baseline executable local to this function. Other measurements
# always use the installed build.
function Invoke-LaunchPair([string]$TeaTab,[string]$Build,[int]$Pair,$Results) {
    $shared=Join-Path ([IO.Path]::GetTempPath()) ('TeaTab-launch-'+[guid]::NewGuid().ToString('N'))
    $server=[TeaFixture]::new()
    $url="http://127.0.0.1:$($server.Port)/page/1"
    $version=(Get-Item -LiteralPath $TeaTab).VersionInfo.ProductVersion
    $clean=$false
    try {
        foreach ($kind in 'fresh','reopened') {
            $previous=$server.Visits('/page/1')
            Invoke-TestWindow "startup-$Pair-$Build-$kind" @() {
                param($driver,$proc,$window,$launchMs)
                if ($driver.Trace.Contains('update check') -or $driver.Trace.Contains('document ready')) {
                    throw 'Unexpected check or navigation at startup'
                }
                $nav=[Diagnostics.Stopwatch]::StartNew()
                [TeaFixture]::Navigate($window,$url)
                Wait-Condition {
                    $proc.Refresh()
                    if ($proc.HasExited) {throw 'Exit during first navigation'}
                    $proc.MainWindowTitle -eq 'Fixture 1 — TeaTab' -and $driver.Trace.Contains('document ready')
                } 'first local document' 30 5
                $nav.Stop()
                if ($server.Visits('/page/1') -ne ($previous + 1) -or $driver.Trace.Contains('update check')) {
                    throw 'Expected one request and no background update check'
                }
                $Results.Add([pscustomobject]@{
                    Pair=$Pair; Build=$Build; Version=$version; Profile=$kind
                    WindowMs=[math]::Round($launchMs,1)
                    FirstPageMs=[math]::Round($nav.Elapsed.TotalMilliseconds,1)
                })
            } -SharedProfile $shared -MeasureLaunch
        }
        $clean=$true
    } finally {
        $server.Dispose()
        if ($clean -and (Test-Path -LiteralPath $shared)) {Remove-Item -LiteralPath $shared -Force -Recurse}
    }
}

function Export-LaunchResults($Results,[string]$Folder) {
    $lines=@('# TeaTab startup timings','','Mean elapsed milliseconds for each build and profile state. A fresh profile does not clear the operating system cache. The first page uses a local server.','',
        '| Build | Version | Profile | Trials | Window (ms) | First page (ms) |','|---|---|---|---:|---:|---:|')
    $summary=foreach ($group in ($Results | Group-Object Build,Version,Profile)) {
        $first=$group.Group[0]
        if ($first.Build -notin 'baseline','development' -or $first.Profile -notin 'fresh','reopened' -or
            ($group.Group | Where-Object { $_.WindowMs -le 0 -or $_.FirstPageMs -le 0 })) {
            throw 'Invalid startup sample'
        }
        if (($group.Group.Pair | Sort-Object) -join ',' -ne '1,2,3,4') {throw 'Incomplete or duplicate startup rounds'}
        $window=[math]::Round(($group.Group | Measure-Object WindowMs -Average).Average,1)
        $page=[math]::Round(($group.Group | Measure-Object FirstPageMs -Average).Average,1)
        if ($window -le 0 -or $page -le 0) {throw 'Invalid startup interval'}
        $lines+="| $($first.Build) | $($first.Version) | $($first.Profile) | $($group.Count) | $window | $page |"
        [pscustomobject]@{Build=$first.Build; Version=$first.Version; Profile=$first.Profile
            Trials=$group.Count; MeanWindowMs=$window; MeanFirstPageMs=$page}
    }
    if (@($summary).Count -ne 4 -or @($summary | Group-Object Build,Profile).Count -ne 4) {throw 'Missing startup comparison'}
    $Results | Export-Csv (Join-Path $Folder 'startup.csv')
    $summary | ConvertTo-Json | Set-Content (Join-Path $Folder 'startup.json')
    $lines | Set-Content (Join-Path $Folder 'startup.md')
}

function Invoke-LaunchComparison {
    $observations=[Collections.Generic.List[object]]::new()
    foreach ($pair in 1..4) {
        if ($pair % 2) {Invoke-LaunchPair $StableTeaTab 'baseline' $pair $observations}
        Invoke-LaunchPair $TeaTab 'development' $pair $observations
        if (!($pair % 2)) {Invoke-LaunchPair $StableTeaTab 'baseline' $pair $observations}
    }
    Export-LaunchResults $observations $dir
    Write-Host 'Startup and first navigation measured in four alternating rounds with fresh and reopened profiles'
}
