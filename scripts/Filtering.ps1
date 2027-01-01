# A real page on 127.0.0.1 loads scripts from both 127.0.0.1 and localhost.
# Count network arrivals separately from script execution and native decisions.
function Wait-FilterPage($Server, [int]$Loads, [int]$Blocked) {
    try {
        Wait-Condition {
            $Server.Visits('/load') -eq $Loads -and $Server.FilterLoadUs -gt 0 -and
            $Server.Visits('/check/local') -eq $Loads -and $Server.Visits('/check/normal') -eq $Loads -and
            $Server.Visits('/check/blocked') -eq $Blocked -and $Server.Visits('/check/ad') -eq ($Loads - $Blocked)
        } "filter loads $Loads, blocked $Blocked"
    } catch {
        foreach ($route in '/filter','/check/normal','/check/local','/check/ad','/check/blocked','/load','/pagead/js/adsbygoogle.js?client=one') {
            Write-Host "Loopback $route count $($Server.Visits($route))"
        }
        throw
    }
    if ($Server.Visits('/filter') -ne $Loads -or
        $Server.Visits('/pagead/js/adsbygoogle.js?client=one') -ne ($Loads - $Blocked) -or
        $Server.Visits('/pagead/js/adsbygoogle.js?client=local') -ne $Loads -or
        $Server.Visits('/normal.js') -ne $Loads) {
        throw 'Unexpected network request count'
    }
}

function Invoke-FilteringCheck {
    $cost = [Collections.Generic.List[object]]::new()
    foreach ($pair in 1,2) {
        $order = if ($pair -eq 1) { 'on','off' } else { 'off','on' }
        foreach ($variant in $order) {
            $server = [TeaFixture]::new()
            $page = "http://127.0.0.1:$($server.Port)/filter"
            $shared = Join-Path ([IO.Path]::GetTempPath()) ("TeaTab-filter-" + [guid]::NewGuid().ToString('N'))
            $clean = $false
            try {
                Invoke-TestWindow "filter-$pair-$variant" @() {
                    param($driver,$proc,$window)
                    if ($variant -eq 'off') {
                        Select-Tool $driver 'fb'
                        Wait-Condition {$driver.Trace.Contains('filtering disabled')} 'disabling the blocker'
                    }
                    [TeaFixture]::Navigate($window,$page)
                    Wait-Title $proc 93
                    Wait-FilterPage $server 1 ([int]($variant -eq 'on'))
                    Wait-Condition {$driver.Trace.Contains('document ready')} 'completed filtering navigation'
                    if ($driver.Trace.Contains('request blocked') -ne ($variant -eq 'on')) {throw 'Wrong filtering state'}
                    Start-Sleep -Seconds 3
                    foreach ($sample in 1..3) {
                        $tree = @(Get-Tree $proc.Id)
                        if ($proc.HasExited -or $proc.Id -notin $tree.IDProcess -or !($tree.Name -match '^msedgewebview2')) {
                            throw 'Incomplete filtering process tree'
                        }
                        foreach ($p in $tree) {
                            $cost.Add([pscustomobject]@{
                                Round=$pair; Variant=$variant; Sample=$sample; LoadUs=$server.FilterLoadUs
                                PID=$p.IDProcess; Host=($p.IDProcess -eq $proc.Id); PrivateWSBytes=$p.WorkingSetPrivate
                            })
                        }
                        if ($sample -lt 3) { Start-Sleep -Milliseconds 1100 }
                    }
                    if ($variant -eq 'on' -and $pair -eq 1) {
                        [TeaFixture]::OpenTools($window)
                        Wait-Condition {$driver.InMenu} 'filter menu'
                        $driver.MenuKey('f')
                        Start-Sleep -Milliseconds 450
                        if ($CaptureWindow) {Save-Window $proc "$dir/TeaTab-filtering.png"}
                        $driver.MenuKey('a')
                        Wait-Condition {$driver.Trace.Contains('filter exception changed')} 'adding exact host exception'
                        if ($server.Visits('/filter') -ne 1) { throw 'Unexpected automatic reload' }
                        [TeaFixture]::Click($window,97,69)
                        Wait-FilterPage $server 2 1
                    }
                } -SharedProfile $shared
                if ($variant -eq 'on' -and $pair -eq 1) {
                    Invoke-TestWindow 'filter-reopen' @($page) {
                        param($driver,$proc,$window)
                        Wait-FilterPage $server 3 1
                        if ($driver.Trace.Contains('request blocked')) {throw 'Exception did not persist'}
                    } -SharedProfile $shared
                    $settings = "$shared/blocking.toml"
                    $saved = (Get-FileHash $settings).Hash
                    Invoke-TestWindow 'filter-private' @('--private',$page) {
                        param($driver,$proc,$window)
                        Wait-FilterPage $server 4 2
                        Wait-Condition {$driver.Trace.Contains('private verified') -and $driver.Trace.Contains('request blocked')} 'independent private blocking'
                        Select-Tool $driver 'fb'
                        Wait-Condition {$driver.Trace.Contains('filtering disabled')} 'temporary private preference'
                        [TeaFixture]::Click($window,97,69)
                        Wait-FilterPage $server 5 2
                    } -SharedProfile $shared
                    if ((Get-FileHash $settings).Hash -ne $saved) {throw 'Private window modified regular preferences'}
                }
                $clean = $true
            } finally {
                $server.Dispose()
                if ($clean -and (Test-Path -LiteralPath $shared)) { Remove-Item -LiteralPath $shared -Recurse -Force }
            }
        }
    }
    $cost | Export-Csv "$dir/filter-cost.csv" -NoTypeInformation
    Write-Host 'Network filtering, exceptions, private isolation and two matched on/off pairs verified'
}
