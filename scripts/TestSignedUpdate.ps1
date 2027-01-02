#Requires -Version 7.2
# Disposable hosted runner only. No test hooks in the production binary.
# Replace only the two network responses in a private copy of the old client.
# The installer, signature checks, UI, close and upgrade are real.
$ErrorActionPreference='Stop'
Set-StrictMode -Version Latest
if ($env:RUNNER_ENVIRONMENT -ne 'github-hosted' -or $env:GITHUB_ACTIONS -ne 'true' -or !$IsWindows) {
    throw 'Requires a disposable hosted Windows runner'
}
$root=(Resolve-Path "$PSScriptRoot/..").Path
. "$PSScriptRoot/Signing.ps1"
. "$PSScriptRoot/Everyday.ps1"
Add-Type -Path "$PSScriptRoot/Fixture.cs"
Add-Type -Path "$PSScriptRoot/WindowTest.cs"
$area=Join-Path $env:RUNNER_TEMP ('TeaTab signature '+[guid]::NewGuid().ToString('N'))
$work=Join-Path $area 'checkout'
$install=Join-Path $area 'installed browser'
$profile=Join-Path $area 'test profile'
$exe=Join-Path $install 'TeaTab.exe'
$stage=Join-Path $install 'TeaTab.Update\TeaTab-Setup.exe'
$null=New-Item -ItemType Directory -Path $work,$profile
foreach ($file in 'Cargo.toml','Cargo.lock','assets','src','build.rs','scripts') {
    Copy-Item -LiteralPath "$root/$file" -Destination $work -Recurse
}
$testCerts=[Collections.Generic.List[string]]::new()
function New-RunnerIdentity {
    $id=[guid]::NewGuid().ToString('N')
    $cert=New-SelfSignedCertificate -Subject "CN=TeaTab CI $id" -Type CodeSigningCert -HashAlgorithm SHA256 -KeyExportPolicy NonExportable -NotAfter (Get-Date).AddHours(3) -CertStoreLocation Cert:\CurrentUser\My
    $testCerts.Add($cert.Thumbprint)
    $null=Export-Certificate -Cert $cert -FilePath "$area\$id.cer"
    $null=Import-Certificate -CertStoreLocation Cert:\LocalMachine\Root -FilePath "$area\$id.cer"
    return $cert.Thumbprint
}
function Wait-Condition([scriptblock]$Condition,[string]$Label,[int]$Timeout=35) {
    $clock=[Diagnostics.Stopwatch]::StartNew()
    do {
        if (& $Condition) {return}
        Start-Sleep -Milliseconds 100
    } while ($clock.Elapsed.TotalSeconds -lt $Timeout)
    throw "Timeout during $Label"
}
function Set-FixtureVersion([string]$Version) {
    # Change only the local teatab package inside the disposable checkout.
    # A stable checkout also needs a distinct older client for this exercise.
    $pattern = '(^name = "teatab"\r?\nversion = ")[0-9]+\.[0-9]+\.[0-9]+(?:-dev)?(")\r?$'
    foreach ($path in 'Cargo.toml','Cargo.lock') {
        $file=Join-Path $work $path
        $contents=[IO.File]::ReadAllText($file)
        $match=[regex]::Matches($contents,$pattern,'Multiline')
        if ($match.Count -ne 1) {throw "Expected one TeaTab package in $path"}
        $start=$match[0].Groups[1].Index + $match[0].Groups[1].Length
        $end=$match[0].Groups[2].Index
        [IO.File]::WriteAllText($file,$contents.Substring(0,$start) + $Version + $contents.Substring($end))
    }
}
function Build-Client {
    $env:RUSTFLAGS='-C target-feature=+crt-static'
    & cargo build --locked --release --target-dir "$work/target"
    if ($LASTEXITCODE) {throw 'Client build failed'}
}
function Save-Setup([string]$Name,[string]$Identity) {
    & ./scripts/Install.ps1 -SigningThumbprint $Identity -TestCertificate
    Copy-Item -LiteralPath './target/setup/TeaTab-Setup.exe' -Destination "$area/$Name.exe"
}
function Invoke-TestSetup([string]$Name,[string]$Extra='') {
    $argsList='/DIR="'+$install+'" /VERYSILENT /SUPPRESSMSGBOXES /NORESTART /NOCLOSEAPPLICATIONS /LOG="'+$area+'\'+$Name+'.log" '+$Extra
    $proc=Start-Process "$area/$Name.exe" -ArgumentList $argsList -PassThru
    if (!$proc.WaitForExit(90000)) {throw "Timeout during setup $Name"}
    return $proc.ExitCode
}
function Set-Feed([string]$Name,[string]$Tag='0.4.0',[switch]$WrongDigest) {
    $file=Get-Item "$area/$Name.exe"
    $sha=(Get-FileHash -LiteralPath $file.FullName).Hash.ToLowerInvariant()
    if ($WrongDigest) {$sha='0'*64}
    $base='https://github.com/kimo10000/TeaTab/releases'
    $item=@{name='TeaTab-Setup.exe';state='uploaded';size=$file.Length;digest="sha256:$sha";browser_download_url="$base/download/v$Tag/TeaTab-Setup.exe"}
    @{tag_name="v$Tag";draft=$false;prerelease=$false;html_url="$base/tag/v$Tag";assets=@($item)} |
        ConvertTo-Json -Depth 5 | Set-Content "$area/feed.json"
    Copy-Item $file.FullName "$area/download.exe" -Force
}
function Test-Window([string]$Scenario,[string]$Keys,[string]$Expected,[switch]$Cancel,[switch]$Private) {
    $launch=if ($Private) {'--private'} else {''}
    $driver=[TeaWindow]::new($exe,$profile,[string[]]@($launch))
    $proc=$driver.Browser
    try {
        Wait-Condition {$proc.Refresh();$proc.MainWindowHandle -ne 0} 'window'
        $hwnd=$proc.MainWindowHandle
        if ($Keys) {
            Select-Tool $driver $Keys
            Wait-Condition {$driver.Dialog($hwnd,'TeaTab',0,'',6)} 'confirmed opt-in'
        }
        if ($Expected) {
            Wait-Condition {
                if ($Expected -eq 'update ready' -and $driver.Trace.Contains('update verification failed')) {throw 'Valid signed update was rejected'}
                $driver.Trace.Contains($Expected)
            } $Scenario
        } else {
            Start-Sleep -Seconds 3
            if ($driver.Trace.Contains('update check')) {throw 'Unrequested update check'}
        }
        if ($Expected -eq 'update verification failed') {
            if (!$driver.Trace.Contains('installed signature verified')) {throw 'The installed test client itself was untrusted'}
            if ($driver.Trace.Contains('update digest verified') -ne ($Scenario -ne 'digest mismatch')) {throw 'Unexpected digest result'}
            if ($driver.Trace.Contains('update signer verified') -ne ($Scenario -eq 'signed installer version mismatch')) {throw 'Unexpected signer result'}
        }
        if ($Expected -eq 'update ready') {
            $blocked=$false
            try {$f=[IO.File]::OpenWrite($stage);$f.Dispose()} catch [IO.IOException] {$blocked=$true}
            if (!$blocked) {throw 'Verified file could be rewritten'}
            if ((Get-Item $exe).VersionInfo.ProductVersion -ne '0.4.0-dev') {throw 'Installed before closing'}
        }
        if ($Cancel) {
            Select-Tool $driver 'up'
            Wait-Condition {$driver.Trace.Contains('update cancelled')} 'cancellation'
        }
        if (!$proc.CloseMainWindow() -or !$proc.WaitForExit(15000) -or $proc.ExitCode) {throw 'Browser exit failed'}
        if (($Cancel -or $Expected -ne 'update ready') -and (Test-Path $stage)) {throw 'Unexpected staging file'}
        Write-Host "Verified $Scenario"
    } catch {Write-Host $driver.Trace;throw}
    finally {$driver.Dispose()}
}

Push-Location $work
try {
    $identity=New-RunnerIdentity
    $other=New-RunnerIdentity
    $signer=Get-TeaTabSigningTool $identity $true
    $source=Get-Content -Raw ./src/https.rs
    $injected=$source.Replace('pub fn installer(','fn unused_installer(').Replace('pub fn latest_release(','fn unused_latest(')
    $injected+=@'
pub fn latest_release() -> io::Result<String> {
    std::fs::read_to_string(std::env::current_exe()?.parent().unwrap().parent().unwrap().join("feed.json"))
}
pub fn installer(_: crate::updates::Offer, mut file:impl Write) -> io::Result<()> {
    let mut source=std::fs::File::open(std::env::current_exe()?.parent().unwrap().parent().unwrap().join("download.exe"))?;
    io::copy(&mut source,&mut file).map(|_| ())
}
'@
    Set-Content -LiteralPath ./src/https.rs -Value $injected
    Set-FixtureVersion '0.4.0-dev'
    Build-Client
    Save-Setup previous $identity
    if ((Invoke-TestSetup previous) -ne 0) {throw 'Signed setup failed'}
    Assert-TeaTabSignature $signer $exe
    Assert-TeaTabSignature $signer "$install/unins000.exe"
    if (!(Test-Path "$install/TeaTab.signed")) {throw 'Missing signed channel marker'}
    $original=(Get-FileHash $exe).Hash
    Set-Content "$profile/keep.txt" 'preserve me'
    Copy-Item "$root/src/https.rs" './src/https.rs' -Force
    Set-FixtureVersion '0.4.0'
    Build-Client
    Save-Setup foreign $other
    Save-Setup stable $identity
    $newHash=(Get-FileHash -LiteralPath './target/setup/TeaTab.exe').Hash
    $iss='./scripts/setup/TeaTab.iss'
    $script=Get-Content -LiteralPath $iss -Raw
    $fault=$script.Replace('or (Code <> 0) then','or (Code = 0) then')
    if ($fault -eq $script) {throw 'Missing post-copy fault target'}
    Set-Content -LiteralPath $iss -Value $fault
    Save-Setup faulty $identity
    $exitStatus=Invoke-TestSetup faulty '/TeaTabUpdate=1'
    $oldRestored=(Test-Path $exe) -and (Get-FileHash $exe).Hash -eq $original
    $restoreLogged=Select-String -Path "$area/faulty.log" -SimpleMatch 'Restored the previous browser.' -Quiet
    if ($exitStatus -ne 12 -or !$oldRestored -or !$restoreLogged) {
        Get-Content "$area/faulty.log" | Select-String 'signed upgrade|installed replacement|previous browser|[Ee]rror |[Ee]xit code|could not|[Ff]ailed|[Ee]xception'
        throw "Recovery failed. Exit $exitStatus, previous hash $oldRestored, recovery recorded $restoreLogged"
    }
    Assert-TeaTabSignature $signer $exe
    Write-Host 'Post-copy failure restored the previous signed browser'
    Set-Feed stable -WrongDigest
    Test-Window 'digest mismatch' 'uc' 'update verification failed'
    Set-Feed foreign
    Test-Window 'trusted but different signer' 'uc' 'update verification failed'
    Set-Feed stable '0.4.1'
    Test-Window 'signed installer version mismatch' 'uc' 'update verification failed'
    Set-Feed stable
    Test-Window 'manual update cancellation and file lock' 'uc' 'update ready' -Cancel
    Test-Window 'automatic opt-in and cancellation' 'ua' 'update ready' -Cancel
    Test-Window 'same-day suppression' '' ''
    $options=Join-Path $profile 'app-updates.toml'
    $data=Get-Content -Raw -LiteralPath $options
    $expired=$data -replace 'last_attempt = \d+', 'last_attempt = 1'
    if ($data -eq $expired) {throw 'Missing last check record'}
    Set-Content -LiteralPath $options -Value $expired -NoNewline
    Test-Window 'private mode isolation' '' '' -Private
    Test-Window 'automatic download' '' 'update ready'
    Wait-Condition {
        if (!(Test-Path $exe)) {return $false}
        try {return (Get-FileHash $exe -ErrorAction Stop).Hash -eq $newHash} catch {return $false}
    } 'installation on clean exit' 80
    Wait-Condition {!@(Get-Process -Name TeaTab-Setup -ErrorAction SilentlyContinue).Count} 'setup exit'
    Assert-TeaTabSignature $signer $exe
    Assert-TeaTabSignature $signer "$install/unins000.exe"
    if ((Get-Item $exe).VersionInfo.ProductVersion -ne '0.4.0' -or (Get-Content "$profile/keep.txt") -ne 'preserve me') {throw 'Profile or installed version mismatch'}
    Test-Window 'new build startup and cleanup' '' ''
    if (Test-Path "$install/TeaTab.Update/pending.txt") {throw 'Incomplete update marker remained'}
    Write-Host 'Verified signed installation on exit and profile preservation'
} finally {
    Pop-Location
    foreach ($thumb in $testCerts) {
        Remove-Item -LiteralPath "Cert:\LocalMachine\Root\$thumb" -ErrorAction SilentlyContinue
        Remove-Item -LiteralPath "Cert:\CurrentUser\My\$thumb" -DeleteKey -ErrorAction SilentlyContinue
    }
    Remove-Item -LiteralPath $area -Force -Recurse -ErrorAction SilentlyContinue
}
