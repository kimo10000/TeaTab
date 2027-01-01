#Requires -Version 7.2
# Build a per-user installer. The only external payload is the signed Evergreen bootstrapper.
$ErrorActionPreference = 'Stop'
Set-StrictMode -Version Latest
$root = (Resolve-Path "$PSScriptRoot/..").Path
$out = Join-Path $root 'target/setup'
$null = New-Item -ItemType Directory -Path $out -Force
$helper = Join-Path $out 'MicrosoftEdgeWebview2Setup.exe'
Invoke-WebRequest -Uri 'https://go.microsoft.com/fwlink/p/?LinkId=2124703' -OutFile $helper -MaximumRetryCount 3 -ConnectionTimeoutSeconds 30
$sig = Get-AuthenticodeSignature -FilePath $helper
if ($sig.Status -ne 'Valid' -or $sig.SignerCertificate.GetNameInfo('SimpleName',$false) -ne 'Microsoft Corporation') {
    throw 'Invalid Microsoft signature on the WebView2 bootstrapper'
}
$compiler = Join-Path ([Environment]::GetFolderPath('ProgramFilesX86')) 'Inno Setup 6/ISCC.exe'
if (!(Test-Path $compiler)) { $compiler = (Get-Command ISCC.exe).Source }
& $compiler /Qp "$PSScriptRoot/setup/TeaTab.iss"
if ($LASTEXITCODE) {throw "Installer build failed ($LASTEXITCODE)"}
Get-FileHash "$out/TeaTab-Setup.exe","$root/target/release/TeaTab.exe"
