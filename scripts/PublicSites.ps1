# Optional signed-out network workload, separate from all deterministic checks.
# Public sites may change or block the runner. Suppress comparisons on failure.
$publicUrls = @(
    'https://www.w3.org/TR/WCAG22/',
    'https://www.rfc-editor.org/rfc/rfc9110.html',
    'https://doc.rust-lang.org/book/',
    'https://www.sqlite.org/about.html',
    'https://www.wikipedia.org/'
)
$expectedTitles = @('Web Content Accessibility Guidelines','HTTP Semantics','The Rust Programming Language','About SQLite','Wikipedia')

function Get-DocumentCount([string]$Trace, [string]$Event) {
    @([regex]::Matches($Trace, "(?m)^Tab ([1-5]) $Event$") |
        ForEach-Object { $_.Groups[1].Value } | Sort-Object -Unique).Count
}

function Test-PublicState([string]$Trace,[int]$Number,[bool]$Unloaded) {
    if ($Unloaded -or $Trace.Contains("Tab $Number unloaded")) {
        return $Trace.Contains("Tab $Number restored")
    }
    if ($Trace.Contains("Tab $Number suspended")) {
        return $Trace -match "(?m)^Tab $Number resumed$"
    }
    return $true
}

function Test-PublicReturn($Driver,$Window,[int]$Index,[bool]$Unloaded,[int]$Timeout=12) {
    $number = $Index+1
    $clock = [Diagnostics.Stopwatch]::StartNew()
    do {
        $Driver.Browser.Refresh()
        if ($Driver.Browser.HasExited) { throw 'Unexpected public workload exit' }
        if ([TeaFixture]::Address($Window) -ceq $publicUrls[$Index] -and
            $Driver.Browser.MainWindowTitle.Contains($expectedTitles[$Index]) -and
            (Test-PublicState $Driver.Trace $number $Unloaded)) { return $true }
        if ($Driver.Trace.Contains("Tab $number restore failed")) { return $false }
        Start-Sleep -Milliseconds 100
    } while ($clock.Elapsed.TotalSeconds -lt $Timeout)
    return $false
}

function Invoke-PublicCase([int]$Round,[string]$Variant) {
    $label = "public-$Round-$Variant"
    $switches = if ($Variant -eq 'warm') { @('--mode=performance') }
        else { @('--mode=eco','--idle-seconds=15','--unload-seconds=25') }
    Invoke-TestWindow $label (@('--load-all') + $switches + $publicUrls) {
        param($driver,$proc,$window)
        $clock = [Diagnostics.Stopwatch]::StartNew()
        while ((Get-DocumentCount $driver.Trace 'document (?:ready|unconfirmed)') -lt $publicUrls.Count -and
               $clock.Elapsed.TotalSeconds -lt 45) {
            if ($proc.HasExited) { throw 'Unexpected public workload exit' }
            Start-Sleep -Milliseconds 250
        }
        $ready = Get-DocumentCount $driver.Trace 'document ready'
        $verified = 0
        $returned = 0
        $memory = $null
        $initial = $driver.Trace
        $settled = $initial
        $measured = $false
        if ($ready -eq $publicUrls.Count -and $initial -notmatch 'document unconfirmed|unloaded|suspended') {
            $active = $publicUrls.Count - 1
            # Check exact native addresses on every tab before the idle interval.
            for ($i=0; $i -lt $publicUrls.Count; $i++) {
                [TeaFixture]::Tab($window,$i,$publicUrls.Count,$false,$active)
                if (!(Test-PublicReturn $driver $window $i $false)) { break }
                $verified++
                $active = $i
            }
            if ($verified -eq $publicUrls.Count -and $driver.Trace -notmatch 'unloaded|suspended') {
                Start-Sleep -Seconds 38
                $data = @(Save-UnloadSample $proc $label 'settled' @{})
                $data | Export-Csv (Join-Path $dir 'public-processes.csv') -NoTypeInformation -Append
                $settled = $driver.Trace
                if ($settled -match "(?m)^Tab $($publicUrls.Count) (suspended|unloaded)$") {throw 'Evicted foreground public page'}
                if ($Variant -eq 'warm' -and $settled -match 'unloaded|suspended') {throw 'Performance preset evicted a page'}
                $memory = [Math]::Round(($data | Measure-Object PrivateWSBytes -Sum).Sum / 3 / 1MB, 2)
                $measured = $true
                for ($i=0; $i -lt $publicUrls.Count; $i++) {
                    $timer = [Diagnostics.Stopwatch]::StartNew()
                    [TeaFixture]::Tab($window,$i,$publicUrls.Count,$false,$active)
                    $unloaded = $settled.Contains("Tab $($i+1) unloaded")
                    $ok = Test-PublicReturn $driver $window $i $unloaded
                    $timer.Stop()
                    [pscustomobject]@{
                        Round=$Round; Variant=$Variant; Tab=$i+1; Unloaded=$unloaded
                        Confirmed=$ok; ObservedMs=$timer.ElapsedMilliseconds
                    } | Export-Csv (Join-Path $dir 'public-returns.csv') -NoTypeInformation -Append
                    if (!$ok) {break}
                    $returned++
                    $active = $i
                }
            }
        }
        $valid = $measured -and $returned -eq $publicUrls.Count -and
            $driver.Trace -notmatch 'document unconfirmed|restore failed|resume unavailable'
        if ($Variant -eq 'managed' -and !(Get-DocumentCount $settled 'suspended')) { $valid=$false }
        if ($valid) {
            foreach ($number in 1..($publicUrls.Count-1)) {
                if (!(Test-PublicState $driver.Trace $number $settled.Contains("Tab $number unloaded"))) {
                    $valid=$false
                }
            }
        }
        if (!$valid) {
            Write-Warning "$label was incomplete. Results are excluded from paired memory comparisons."
            $memory = $null
        }
        [pscustomobject]@{
            Round=$Round; Variant=$Variant; Ready=$ready; Verified=$verified; Returned=$returned
            Suspended=(Get-DocumentCount $settled 'suspended'); Unloaded=(Get-DocumentCount $settled 'unloaded')
            Restored=(Get-DocumentCount $driver.Trace 'restored'); Valid=$valid; MeanPrivateMiB=$memory
        } | Export-Csv (Join-Path $dir 'public.csv') -NoTypeInformation -Append
        Write-Host "$label confirmed $ready documents, $verified addresses, $returned returns. Complete: $valid"
    }
}

function Get-PublicPair($Cases, [int]$Round) {
    $warm = @($Cases | Where-Object { $_.Round -eq "$Round" -and $_.Variant -eq 'warm' })
    $managed = @($Cases | Where-Object { $_.Round -eq "$Round" -and $_.Variant -eq 'managed' })
    $valid = $warm.Count -eq 1 -and $managed.Count -eq 1 -and
        $warm[0].Valid -eq 'True' -and $managed[0].Valid -eq 'True' -and
        [double]$warm[0].MeanPrivateMiB -gt 0 -and [double]$managed[0].MeanPrivateMiB -gt 0
    [pscustomobject]@{
        Round=$Round; Valid=$valid
        WarmMinusManagedMiB=if ($valid) {[Math]::Round([double]$warm[0].MeanPrivateMiB - [double]$managed[0].MeanPrivateMiB,2)}
    }
}

function Invoke-PublicSites {
    # Pick a single common set before measuring either variant. Record the
    # original indices, never text received from the network.
    $usable = [Collections.Generic.List[int]]::new()
    Invoke-TestWindow 'public-preflight' (@('--load-all','--mode=performance') + $publicUrls) {
        param($driver,$proc,$window)
        $active = $publicUrls.Count-1
        for ($i=0; $i -lt $publicUrls.Count; $i++) {
            [TeaFixture]::Tab($window,$i,$publicUrls.Count,$false,$active)
            $number = $i+1
            $ok = Test-PublicReturn $driver $window $i $false 15
            if ($ok) {
                $clock = [Diagnostics.Stopwatch]::StartNew()
                while (!$driver.Trace.Contains("Tab $number document ready") -and $clock.Elapsed.TotalSeconds -lt 12) {
                    Start-Sleep -Milliseconds 100
                }
            }
            $confirmed = $ok -and $driver.Trace.Contains("Tab $number document ready")
            if ($confirmed) { $usable.Add($i) }
            [pscustomobject]@{SourceIndex=$number;Confirmed=$confirmed} |
                Export-Csv (Join-Path $dir 'public-preflight.csv') -NoTypeInformation -Append
            $active = $i
        }
    }
    if ($usable.Count -lt 2) {
        Write-Warning 'Insufficient reachable public pages. No comparison available.'
        return
    }
    $publicUrls = @($publicUrls[$usable.ToArray()])
    $expectedTitles = @($expectedTitles[$usable.ToArray()])
    foreach ($round in 1..2) {
        $variants = if ($round -eq 1) { 'warm','managed' } else { 'managed','warm' }
        foreach ($variant in $variants) { Invoke-PublicCase $round $variant }
    }
    $cases = @(Import-Csv (Join-Path $dir 'public.csv'))
    $cases | Format-Table | Out-Host
    foreach ($round in 1..2) {
        Get-PublicPair $cases $round | Export-Csv (Join-Path $dir 'public-pairs.csv') -NoTypeInformation -Append
    }
}
