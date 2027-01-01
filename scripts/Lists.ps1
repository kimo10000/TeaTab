function Wait-ListOperation($Driver,[int]$Count,[string]$Name) {
    Wait-Condition {
        if ($Driver.Trace.Contains('lists failed')) { throw "List operation failed ($Name)" }
        ([regex]::Matches($Driver.Trace,'lists ready')).Count -ge $Count
    } $Name 150
}

function Submit-FilterFile($Driver,$Window,[string]$Path) {
    # The shell picker receives the literal edit text. Use the filesystem's
    # native absolute path and require a launch event for this specific import.
    $file=Get-Item -LiteralPath $Path -ErrorAction Stop
    if ($file.PSIsContainer -or !$file.Exists) {
        throw 'Filter test needs a native absolute path to the input file'
    }
    $before=([regex]::Matches($Driver.Trace,'lists loading')).Count
    Wait-Condition {$Driver.Dialog($Window,'Import filter list',-1,$file.FullName,1)} 'filter list file picker' 8
    Wait-Condition {([regex]::Matches($Driver.Trace,'lists loading')).Count -gt $before} 'accepting the file in the Windows picker' 12
}

function Invoke-StableFilterCheck([string]$TeaTab,[string]$ProfilePath) {
    # Only this nested test uses v0.1.0. Invoke-TestWindow inherits the test
    # executable from this function's scope and still uses the isolated profile.
    $legacyServer=[TeaFixture]::new()
    $legacyUrl="http://127.0.0.1:$($legacyServer.Port)/filter"
    try {
        Invoke-TestWindow 'list-stable' @($legacyUrl) {
            param($driver,$proc,$window)
            Wait-FilterPage $legacyServer 1 1
            Select-Tool $driver 'fa'
            Wait-Condition {$driver.Trace.Contains('filter exception changed')} 'stable filter edit'
            [TeaFixture]::Click($window,97,69)
            Wait-FilterPage $legacyServer 2 1
            Select-Tool $driver 'fa'
            Wait-Condition {([regex]::Matches($driver.Trace,'filter exception changed')).Count -eq 2} 'remove stable exception'
        } -SharedProfile $ProfilePath
    } finally { $legacyServer.Dispose() }
}

function Invoke-ListCheck {
    $server=[TeaFixture]::new()
    $url="http://127.0.0.1:$($server.Port)/lists"
    $shared=Join-Path ([IO.Path]::GetTempPath()) ("TeaTab-lists-"+[guid]::NewGuid().ToString('N'))
    $null=New-Item -ItemType Directory -Path $shared
    $local=Join-Path $shared 'Personal rules.txt'
    $cache="$shared/filter-lists.json"
    @('/teatab-sponsored.js^$script,third-party','##.teatab-promo') | Set-Content $local
    $clean=$false
    try {
        Invoke-TestWindow 'list-import' @() {
            param($driver,$proc,$window)
            # Write the shared stable settings before changing the new options.
            Select-Tool $driver 'fb'
            Wait-Condition {$driver.Trace.Contains('filtering disabled')} 'initial filter preference'
            Select-Tool $driver 'fb'
            Wait-Condition {$driver.Trace.Contains('filtering enabled')} 'restoring the default'
            $baseHash=(Get-FileHash (Join-Path $shared 'blocking.toml')).Hash
            Select-Tool $driver 'fli'
            Submit-FilterFile $driver $window $local
            Wait-ListOperation $driver 1 'compiling a local list'
            Select-Tool $driver 'fh'
            Wait-Condition {$driver.Trace.Contains('cosmetic setting changed')} 'cosmetic setting'
            if ((Get-FileHash (Join-Path $shared 'blocking.toml')).Hash -ne $baseHash) {
                throw 'New filter settings changed the stable file'
            }
            [TeaFixture]::Navigate($window,$url)
            Wait-Title $proc 94
            Wait-Condition {
                $driver.Trace.Contains('request blocked') -and $driver.Trace.Contains('cosmetic style installed') -and
                $server.Visits('/check/custom-block') -eq 1 -and $server.Visits('/check/hidden') -eq 1
            } 'network and cosmetic rules in a real page'
            if ($server.Visits('/teatab-sponsored.js')) {throw 'Expected script reached the server'}
            if ($CaptureWindow) {
                [TeaFixture]::OpenTools($window)
                Wait-Condition {$driver.InMenu} 'lists screenshot'
                foreach ($key in 'f','l') { $driver.MenuKey($key); Start-Sleep -Milliseconds 480 }
                Save-Window $proc "$dir/TeaTab-lists.png"
                $driver.MenuKey('i')
            } else { Select-Tool $driver 'fli' }
            $saved=(Get-FileHash $cache).Hash
            '<html>wrong format</html>' | Set-Content $local
            Submit-FilterFile $driver $window $local
            Wait-Condition {$driver.Trace.Contains('lists failed')} 'invalid import safely refused'
            if ((Get-FileHash $cache).Hash -ne $saved) {throw 'Bad file replaced the working rules'}
        } -SharedProfile $shared
        $before=(Get-FileHash $cache).Hash
        $options=Join-Path $shared 'filter-options.toml'
        $preferences=(Get-FileHash $options).Hash
        if ($StableTeaTab) {
            Invoke-StableFilterCheck $StableTeaTab $shared
            if ((Get-FileHash $options).Hash -ne $preferences -or (Get-FileHash $cache).Hash -ne $before) {
                throw 'Stable build changed the new list settings or rules'
            }
            Write-Host 'Published v0.1.0 read and edited filter choices without changing the development lists'
        }
        Invoke-TestWindow 'list-private' @('--private',$url) {
            param($driver,$proc,$window)
            Wait-Condition {$driver.Trace.Contains('private verified') -and $server.Visits('/check/custom-loaded') -eq 1} 'private default rules'
            if ($driver.Trace.Contains('lists loading') -or $driver.Trace.Contains('cosmetic style installed')) {throw 'Private list access'}
        } -SharedProfile $shared
        if ((Get-FileHash $cache).Hash -ne $before -or (Get-FileHash $options).Hash -ne $preferences) {
            throw 'Private window changed normal filter data'
        }
        Invoke-TestWindow 'list-restart' @($url) {
            param($driver,$proc,$window)
            Wait-ListOperation $driver 1 'local list restored without its original file'
            Wait-Condition {$server.Visits('/check/hidden') -eq 2 -and $server.Visits('/check/custom-block') -eq 2} 'restored styles and rules'
            Select-Tool $driver 'fb'
            Wait-Condition {$driver.Trace.Contains('filtering disabled')} 'pause filtering'
            Select-Tool $driver 'fb'
            Wait-ListOperation $driver 2 'restoring rules after enabling filtering'
            [TeaFixture]::Click($window,97,69)
            Wait-Condition {$server.Visits('/check/hidden') -eq 3 -and $server.Visits('/check/custom-block') -eq 3} 're-enabled network and cosmetic filters'
            Select-Tool $driver 'flr'
            Wait-ListOperation $driver 3 'removing a list'
            [TeaFixture]::Click($window,97,69)
            Wait-Condition {$server.Visits('/check/custom-loaded') -eq 2} 'previously filtered script runs again'
            if (!(Test-Path -LiteralPath $local)) {throw 'Import source deleted'}
        } -SharedProfile $shared
        'unreadable snapshot' | Set-Content -LiteralPath $cache
        $badHash=(Get-FileHash $cache).Hash
        Invoke-TestWindow 'list-recovery' @($url) {
            param($driver,$proc,$window)
            Wait-Title $proc 94
            Wait-Condition {$driver.Trace.Contains('lists failed') -and $server.Visits('/check/custom-loaded') -eq 3} 'safe startup after list damage'
            Select-Tool $driver 'fl'
            Wait-Condition {$driver.Dialog($window,'TeaTab',0,'',6)} 'list reset confirmation'
            Wait-Condition {$driver.Trace.Contains('lists ready')} 'list reset completed'
            $backups=@(Get-ChildItem -LiteralPath $shared -Filter 'filter-lists-*.bak')
            if ((Test-Path -LiteralPath $cache) -or $backups.Count -ne 1 -or (Get-FileHash $backups[0].FullName).Hash -ne $badHash) {
                throw 'Damaged list backup mismatch'
            }
        } -SharedProfile $shared
        $clean=$true
        Write-Host 'Native list import, safe rejection, style hiding, private isolation, restoration, removal and recovery verified'
    } finally {
        $server.Dispose()
        if ($clean) { Remove-Item -LiteralPath $shared -Recurse -Force }
    }
}

# Only the explicitly selected M5 branch exercises the public publishers.
function Invoke-LiveLists {
    $server=[TeaFixture]::new()
    $url="http://127.0.0.1:$($server.Port)/lists"
    $shared=Join-Path ([IO.Path]::GetTempPath()) ("TeaTab-sources-"+[guid]::NewGuid().ToString('N'))
    $cache="$shared/filter-lists.json"
    $samples=[Collections.Generic.List[object]]::new()
    $clean=$false
    try {
        Invoke-TestWindow 'list-publishers' @() {
            param($driver,$proc,$window)
            $loads=0
            foreach ($mode in 'starter','easylist','both') {
                if ($mode -eq 'easylist') {
                    Select-Tool $driver 'fle'
                    Wait-ListOperation $driver 1 'EasyList from the official host'
                }
                if ($mode -eq 'both') {
                    Select-Tool $driver 'flp'
                    Wait-ListOperation $driver 2 'EasyPrivacy from the official host'
                    Select-Tool $driver 'flu'
                    Wait-Condition {$driver.Trace.Contains('automatic updates changed')} 'automatic list updates'
                }
                $loads++
                if ($loads -eq 1) { [TeaFixture]::Navigate($window,$url) } else { [TeaFixture]::Click($window,97,69) }
                Wait-Title $proc 94
                Wait-Condition {$server.Visits('/load') -eq $loads -and $server.FilterLoadUs -gt 0} 'list test navigation'
                Start-Sleep -Seconds 3
                foreach ($sample in 1..3) {
                    $tree=@(Get-Tree $proc.Id)
                    if ($proc.Id -notin $tree.IDProcess -or !($tree.Name -match '^msedgewebview2')) {throw 'Incomplete subscription process tree'}
                    foreach ($p in $tree) {
                        $samples.Add([pscustomobject]@{
                            Variant=$mode; Sample=$sample; LoadUs=$server.FilterLoadUs; PID=$p.IDProcess
                            Host=($p.IDProcess -eq $proc.Id); PrivateWSBytes=$p.WorkingSetPrivate
                        })
                    }
                    Start-Sleep -Milliseconds 1100
                }
            }
        } -SharedProfile $shared
        $samples | Export-Csv "$dir/list-cost.csv" -NoTypeInformation
        $snapshot=Get-Content -LiteralPath $cache -Raw | ConvertFrom-Json
        if ($snapshot.revision -ne 2 -or !$snapshot.text[0].Contains('! Title: EasyList') -or !$snapshot.text[1].Contains('! Title: EasyPrivacy')) {
            throw 'Subscription content mismatch'
        }
        $snapshot.updated=@(1,1)
        $snapshot | ConvertTo-Json -Depth 5 -Compress | Set-Content -LiteralPath $cache
        Invoke-TestWindow 'list-auto' @() {
            param($driver,$proc,$window)
            Wait-ListOperation $driver 2 'loading and automatically refreshing expired lists'
            $fresh=Get-Content -LiteralPath $cache -Raw | ConvertFrom-Json
            if ($fresh.revision -ne 3 -or $fresh.updated[0] -le 1 -or $fresh.updated[1] -le 1) {throw 'Missing automatic refresh'}
            Select-Tool $driver 'fln'
            Wait-ListOperation $driver 3 'manual update'
            Select-Tool $driver 'flp'
            Wait-ListOperation $driver 4 'remove EasyPrivacy'
            Select-Tool $driver 'fle'
            Wait-ListOperation $driver 5 'remove EasyList'
        } -SharedProfile $shared
        $clean=$true
        Write-Host 'Live EasyList and EasyPrivacy, automatic expiry, manual refresh and removal verified'
    } finally {
        $server.Dispose()
        if ($clean) {Remove-Item -LiteralPath $shared -Recurse -Force}
    }
}
