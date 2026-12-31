#Requires -Version 7.2
$ErrorActionPreference = 'Stop'
Set-StrictMode -Version Latest
$root = (Resolve-Path "$PSScriptRoot/..").Path
foreach ($document in 'goals.md','principles.md','research.md') {
    $page = Get-Content -LiteralPath (Join-Path $root $document) -Raw
    if (!$page -or ($page -split '\s+').Length -gt 500) {throw "Keep $document to one concise page"}
}
$source = (Get-ChildItem "$root/src" -Filter *.rs -Recurse | Get-Content -Raw) -join "`n"
foreach ($setting in 'SetAreHostObjectsAllowed(false)', 'SetIsWebMessageEnabled(false)', 'SetIsReputationCheckingRequired(true)') {
    if (!$source.Contains($setting)) { throw "Missing $setting" }
}
if ($source -match 'SetUserAgent\(|AddHostObjectToScript\(|add_WebMessageReceived\(|AddScriptToExecuteOnDocumentCreated\(|--no-sandbox|--disable-web-security|EmptyWorkingSet\(|SetProcessWorkingSetSize\(') {
    throw 'Unexpected host integration, security override or working-set manipulation'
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
