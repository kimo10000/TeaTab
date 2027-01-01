#Requires -Version 7.2
$ErrorActionPreference = 'Stop'
Set-StrictMode -Version Latest
$root = (Resolve-Path "$PSScriptRoot/..").Path
foreach ($document in 'goals.md','principles.md','research.md') {
    $page = Get-Content -LiteralPath (Join-Path $root $document) -Raw
    if (!$page -or ($page -split '\s+').Length -gt 500) {throw "Keep $document to one concise page"}
}
$source = (Get-ChildItem "$root/src" -Filter *.rs -Recurse | Get-Content -Raw) -join "`n"
foreach ($setting in 'SetIsInPrivateModeEnabled(true)', 'SetSavesInProfile(false)', 'SetIsGeneralAutofillEnabled(false)', 'SetAreHostObjectsAllowed(false)', 'SetIsWebMessageEnabled(false)', 'SetIsReputationCheckingRequired(true)') {
    if (!$source.Contains($setting)) { throw "Missing $setting" }
}
if ($source -match 'SetUserAgent\(|AddHostObjectToScript\(|add_WebMessageReceived\(|AddScriptToExecuteOnDocumentCreated\(|--no-sandbox|--disable-web-security|EmptyWorkingSet\(|SetProcessWorkingSetSize\(') {
    throw 'Unexpected host integration, security override or working-set manipulation'
}
if ($source.IndexOf('a.SetState(COREWEBVIEW2_PERMISSION_STATE_DENY)') -lt 0 -or
    $source.IndexOf('a.SetState(COREWEBVIEW2_PERMISSION_STATE_DENY)') -gt $source.IndexOf('SetSavesInProfile(false)')) {
    throw 'Permission requests must deny by default before optional API calls'
}
$adapters = @(Get-ChildItem "$root/src" -Filter *.rs -Recurse | Select-String -SimpleMatch '.SetResponse(')
if (!$source.Contains('COREWEBVIEW2_WEB_RESOURCE_CONTEXT_ALL') -or
    !$source.Contains('COREWEBVIEW2_WEB_RESOURCE_REQUEST_SOURCE_KINDS_ALL') -or
    $adapters.Count -ne 1 -or $adapters[0].Filename -ne 'filtering.rs' -or
    !$source.Contains('RequestedSourceKind(&mut source)') -or !$source.Contains('guard.request(args)') -or !$source.Contains('page.activity.install(web, blocker)')) {
    throw 'Keep response handling isolated and retain source classification and unload protection'
}
Write-Host 'Decision pages and direct WebView2 configuration verified'

. "$PSScriptRoot/ProcessTree.ps1"
# Process 3 was created after the root but before the current holder of PID 2.
# Its own child must also be excluded. Valid equal timestamps are permitted.
$fixture = foreach ($row in @(@(5,2,20), @(4,3,30), @(3,2,15), @(1,0,10), @(2,1,20))) {
    [pscustomobject]@{IDProcess=[uint32]$row[0]; CreatingProcessID=[uint32]$row[1]; ElapsedTime=[uint64]$row[2]}
}
$actual = @(Select-ProcessTree 1 $fixture | ForEach-Object IDProcess | Sort-Object)
if (($actual -join ',') -ne '1,2,5') { throw "Wrong process tree after PID reuse: $actual" }
if (@(Select-ProcessTree 6 $fixture).Count) { throw 'Missing root matched a process' }
Write-Host 'Process creation order and PID reuse verified'

# Exercise public measurement acceptance without making network requests.
. "$PSScriptRoot/PublicSites.ps1"
$asleep="Tab 2 suspended"
if ((Test-PublicState $asleep 2 $false) -or !(Test-PublicState "$asleep`nTab 2 resumed" 2 $false)) {
    throw 'Sleep requires a confirmed resume'
}
if ((Test-PublicState "$asleep`nTab 2 unloaded" 2 $false) -or
    (Test-PublicState "$asleep`nTab 2 resumed" 2 $true) -or
    !(Test-PublicState "$asleep`nTab 2 unloaded`nTab 2 restored" 2 $true)) {
    throw 'An unloaded tab requires a confirmed restoration'
}
$warm=[pscustomobject]@{Round='1';Variant='warm';Valid='True';MeanPrivateMiB='150'}
$managed=[pscustomobject]@{Round='1';Variant='managed';Valid='False';MeanPrivateMiB='110'}
if ((Get-PublicPair @($warm,$managed) 1).Valid -or (Get-PublicPair @($warm) 1).Valid) {
    throw 'Incomplete pair counted'
}
$managed.Valid='True'
if ((Get-PublicPair @($warm,$managed) 1).WarmMinusManagedMiB -ne 40) {throw 'Unexpected pair difference'}
Write-Host 'Confirmed public tab returns and complete measurement pairs required'

# Fixture observations validate aggregation only. Windows measurements use real launches.
. "$PSScriptRoot/Startup.ps1"
$temp=Join-Path ([IO.Path]::GetTempPath()) ([guid]::NewGuid().ToString('N'))
$null=New-Item -ItemType Directory -Path $temp
try {
$rows=foreach ($build in 'development','baseline') {
    foreach ($profile in 'fresh','reopened') {
        foreach ($i in 1..4) {
          [pscustomobject]@{Build=$build; Version='0.0.0'; Profile=$profile; Pair=$i; WindowMs=$i; FirstPageMs=($i*9)}
        }
    }
}
Export-LaunchResults $rows $temp
$s=Get-Content "$temp/startup.json" -Raw | ConvertFrom-Json
if ($s.Count -ne 4 -or $s[0].MeanWindowMs -ne 2.5 -or $s[0].MeanFirstPageMs -ne 22.5) {throw 'Wrong aggregates'}
$rejected=$false
try { Export-LaunchResults $rows[1..15] $temp } catch {if ($_.Exception.Message -eq 'Incomplete or duplicate startup rounds') { $rejected=$true } else { throw }}
if (!$rejected) {throw 'Accepted partial round'}
Write-Host 'Verified startup summary and rejection of incomplete rounds'
} finally { Remove-Item -Recurse -Force -LiteralPath $temp }
