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
