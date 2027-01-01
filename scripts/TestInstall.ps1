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
for ($pass=1; $pass -le 2; $pass++) {
    $log = "$box/setup-$pass.log"
    Invoke-Setup $setup ('/DIR="' + $folder + '" /LOG="' + $log + '"')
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
if (!(Test-Path "$([Environment]::GetFolderPath('Programs'))/TeaTab.lnk")) {throw 'Start shortcut missing'}
# The only payload under test is the installed copy.
./scripts/Measure.ps1 -TeaTab $app -CaptureWindow -ExerciseBudget
Invoke-Setup "$folder/unins000.exe" ''
if ((Test-Path $app) -or !(Test-Path "$box/Test profile/keep.txt") -or (Test-Path "$([Environment]::GetFolderPath('Programs'))/TeaTab.lnk")) {
    throw 'Uninstall did not remove only the program and shortcuts'
}
Write-Host 'Single EXE install, reinstall, installed browser checks and uninstall passed'
