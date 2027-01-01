#Requires -Version 7.2
# Only install or remove the test copy on the ephemeral GitHub runner.
$ErrorActionPreference = 'Stop'
Set-StrictMode -Version Latest
if ($env:GITHUB_ACTIONS -ne 'true' -or $env:RUNNER_ENVIRONMENT -ne 'github-hosted') {throw 'Requires an ephemeral hosted runner'}
$root = (Resolve-Path "$PSScriptRoot/..").Path
$box = Join-Path $env:RUNNER_TEMP ('One file ' + [guid]::NewGuid().ToString('N'))
$null = New-Item -ItemType Directory -Path $box
$setup = Join-Path $box 'TeaTab-Setup.exe'
Copy-Item "$root/target/setup/TeaTab-Setup.exe" $setup
$folder = "$box/Installed TeaTab"
$app = "$folder/TeaTab.exe"
$env:TEATAB_PROFILE_DIR = "$box/Test profile"
$hash = (Get-FileHash "$root/target/release/TeaTab.exe").Hash
function Invoke-Setup([string]$Exe, [string]$Options) {
    $process = Start-Process $Exe -ArgumentList "/VERYSILENT /SUPPRESSMSGBOXES /NORESTART $Options" -WorkingDirectory $box -PassThru -Wait
    if ($process.ExitCode) {throw "Unexpected setup exit $($process.ExitCode)"}
}
# Exercise a return to the published build on this branch only. Verify both
# hashes before use, then remove its installation before the clean setup test.
$stable=''
if ($env:GITHUB_EVENT_NAME -eq 'push' -and $env:GITHUB_REF -in 'refs/heads/milestone-5','refs/heads/milestone-6') {
    $release=Join-Path $box 'stable-setup.exe'
    $stable=Join-Path $box 'stable-browser.exe'
    $url='https://github.com/kimo10000/TeaTab/releases/download/v0.1.0/TeaTab-Setup.exe'
    Invoke-WebRequest -Uri $url -OutFile $release -TimeoutSec 90 -MaximumRetryCount 2
    if ((Get-FileHash $release -Algorithm SHA256).Hash -ne '8914d081a2cc906aee3731389494e7397bb7b2e665d5498a340a58c5b79eb101') {
        throw 'Unexpected v0.1.0 installer'
    }
    Invoke-Setup $release ('/DIR="' + $folder + '"')
    Copy-Item -LiteralPath $app -Destination $stable
    if ((Get-FileHash $stable -Algorithm SHA256).Hash -ne 'f9c853ee75e6cd8dcb4a168f0c2742d3a5d79721af39c65f9dac5e46b9e546c0') {
        throw 'Unexpected v0.1.0 browser'
    }
    Invoke-Setup "$folder/unins000.exe" ''
    if (Test-Path -LiteralPath $app) {throw 'Stable test setup was not removed'}
}
$desktop=Join-Path ([Environment]::GetFolderPath('DesktopDirectory')) 'TeaTab.lnk'
$start=Join-Path ([Environment]::GetFolderPath('Programs')) 'TeaTab.lnk'
for ($pass=1; $pass -le 4; $pass++) {
    $log = "$box/setup-$pass.log"
    # The option creates missing links. It never removes an existing shortcut.
    $tasks = @('/MERGETASKS="!desktopicon"','','/MERGETASKS="desktopicon"','/MERGETASKS="!desktopicon"')[$pass-1]
    Invoke-Setup $setup ('/DIR="' + $folder + '" /LOG="' + $log + '" ' + $tasks)
    if (!(Test-Path -LiteralPath $start) -or (Test-Path -LiteralPath $desktop) -ne ($pass -ge 3)) {
        throw "Unexpected Start or desktop shortcut after setup pass $pass"
    }
    if ($pass -eq 3) { $shortcutHash = (Get-FileHash $desktop).Hash }
    if ($pass -eq 4 -and (Get-FileHash $desktop).Hash -ne $shortcutHash) {
        throw 'Existing shortcut changed on opt-out'
    }
    if ((Get-FileHash $app).Hash -ne $hash -or !(Select-String -Path $log -SimpleMatch 'TeaTab detected WebView2.' -Quiet)) {
        throw 'Payload mismatch or unexpected runtime installation'
    }
    if ((Get-FileHash "$folder/Notices/adblock-notice.txt").Hash -ne (Get-FileHash "$root/assets/adblock-notice.txt").Hash) {
        throw 'Filtering library notice missing or changed'
    }
    if (@(Get-ChildItem "$folder/*.dll").Count -gt 0) {throw 'Unexpected companion DLL'}
    if ($pass -eq 1) {
        $null = New-Item -ItemType Directory -Path $env:TEATAB_PROFILE_DIR -Force
        Set-Content "$env:TEATAB_PROFILE_DIR/keep.txt" 'profile'
    }
}
Write-Host 'Desktop shortcut opt-out, remembered reinstall, opt-in and existing link preservation verified'
# The timing comparison and profile compatibility check also use the pinned reference build.
./scripts/Measure.ps1 -TeaTab $app -CaptureWindow -ExerciseBudget -StableTeaTab $stable
Invoke-Setup "$folder/unins000.exe" ''
if ((Test-Path $app) -or !(Test-Path "$box/Test profile/keep.txt") -or (Test-Path -LiteralPath $start) -or (Test-Path -LiteralPath $desktop)) {
    throw 'Uninstall did not remove only the program and shortcuts'
}
Write-Host 'Single EXE install, reinstall, installed browser checks and uninstall passed'
