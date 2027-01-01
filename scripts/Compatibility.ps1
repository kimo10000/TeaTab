#Requires -Version 7.2
# Upgrade a real profile on a second Windows image. No installed user data or accounts.
$ErrorActionPreference='Stop'
Set-StrictMode -Version Latest
if ($env:RUNNER_ENVIRONMENT -ne 'github-hosted' -or $env:GITHUB_ACTIONS -ne 'true') {
    throw 'This test installs and removes a per-user application on an ephemeral runner'
}
$root=(Resolve-Path "$PSScriptRoot/..").Path
$area=Join-Path $env:RUNNER_TEMP ('TeaTab compatibility '+[guid]::NewGuid().ToString('N'))
$profileDir=Join-Path $area 'ملف المستخدم'
$install=Join-Path $area 'TeaTab إصدار'
$exe=Join-Path $install 'TeaTab.exe'
$null=New-Item -ItemType Directory -Path $profileDir
$stable=Join-Path $area 'v0.2.0.exe'
$latest=Join-Path $root 'target/setup/TeaTab-Setup.exe'
$bookmarks=Join-Path $profileDir 'bookmarks.tsv'
$history=Join-Path $profileDir 'history.toml'
$env:TEATAB_PROFILE_DIR=$profileDir
Add-Type -Path "$PSScriptRoot/Fixture.cs"
Add-Type -Path "$PSScriptRoot/WindowTest.cs"
. "$PSScriptRoot/Bookmarks.ps1"
function Wait-Condition([scriptblock]$Condition,[string]$Label,[int]$Timeout=30) {
    $timer=[Diagnostics.Stopwatch]::StartNew()
    do {
        if (& $Condition) {return}
        Start-Sleep -Milliseconds 100
    } while ($timer.Elapsed.TotalSeconds -lt $Timeout)
    throw "Timeout during $Label"
}
function Invoke-Package([string]$Setup,[string]$Extra='') {
    $job=Start-Process -FilePath $Setup -ArgumentList "/VERYSILENT /NORESTART /SUPPRESSMSGBOXES $Extra" -PassThru
    if (!$job.WaitForExit(150000) -or $job.ExitCode) {throw 'Setup failed to complete'}
}
function Test-ProfileStep([string]$Package,[string]$Expected,[int]$Number) {
    Invoke-Package $Package ('/DIR="'+$install+'"')
    if ((Get-FileHash -LiteralPath $exe).Hash -ne $Expected) {throw 'Wrong installed binary'}
    $probe=Start-Process $exe -ArgumentList '--check-runtime' -Wait -PassThru
    if ($probe.ExitCode) {throw 'Runtime probe failed'}
    $version=(Get-Item -LiteralPath $exe).VersionInfo.ProductVersion
    $target="$origin/page/$Number"
    $driver=[TeaWindow]::new($exe,$profileDir,[string[]]@($target))
    $proc=$driver.Browser
    try {
        Wait-Condition {
            $proc.Refresh()
            $proc.MainWindowTitle -eq "Fixture $Number — TeaTab" -and $driver.Trace.Contains('Tab 1 document ready')
        } 'first local page'
        Select-BookmarkCommand $driver 'b'
        Wait-Condition {$driver.Trace.Contains('bookmark saved')} 'saving a new bookmark'
        if ($Number -gt 1) {
            Select-BookmarkCommand $driver ([string]$Number)
            Wait-Condition {
                $proc.Refresh()
                $proc.MainWindowTitle -eq 'Fixture 1 — TeaTab' -and $driver.Trace.Contains('Tab 2 document ready')
            } 'opening the original saved bookmark'
        }
        if (!$proc.CloseMainWindow() -or !$proc.WaitForExit(15000) -or $proc.ExitCode) {throw 'Exit failed'}
    } catch {Write-Host $driver.Trace; throw}
    finally {$driver.Dispose()}
    $links=Get-Content -LiteralPath $bookmarks -Raw
    $log=Get-Content -LiteralPath $history -Raw
    foreach ($i in 1..$Number) {
        if (!$links.Contains("$origin/page/$i") -or !$log.Contains("$origin/page/$i")) {throw 'Missing history or bookmark'}
    }
    Write-Host "Verified step $Number · $version · $Number bookmarks and history entries"
}
[Environment]::OSVersion.VersionString
Invoke-WebRequest -Uri 'https://github.com/kimo10000/TeaTab/releases/download/v0.2.0/TeaTab-Setup.exe' -OutFile $stable -MaximumRetryCount 2
if ((Get-FileHash $stable).Hash -ne 'f601c192a8097d21abaf09b0296212038c50701cc1b1731cd936b6576589d5a5') {
    throw 'Unexpected stable installer'
}
$published='ae201777e0caac3b70885e3c760243948493dc6d780447788b2cfb3846337aae'
$development=(Get-FileHash "$root/target/setup/TeaTab.exe").Hash
$server=[TeaFixture]::new()
$origin="http://127.0.0.1:$($server.Port)"
try {
    Test-ProfileStep $stable $published 1
    Test-ProfileStep $latest $development 2
    Test-ProfileStep $stable $published 3
    Test-ProfileStep $latest $development 4
    $before=(Get-FileHash $history,$bookmarks).Hash -join ','
    Invoke-Package "$install/unins000.exe"
    if ((Test-Path $exe) -or ((Get-FileHash $history,$bookmarks).Hash -join ',') -ne $before) {
        throw 'Profile or uninstallation mismatch'
    }
    Write-Host 'Verified stable to development and back, Unicode paths, bookmarks, history and removal'
} finally { $server.Dispose() }
