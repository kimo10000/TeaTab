#Requires -Version 7.2
# Build a per-user installer. The only external payload is the signed Evergreen bootstrapper.
$ErrorActionPreference = 'Stop'
Set-StrictMode -Version Latest
$root = (Resolve-Path "$PSScriptRoot/..").Path
$out = Join-Path $root 'target/setup'
$null = New-Item -ItemType Directory -Path $out -Force
$app = Join-Path $root 'target/release/TeaTab.exe'
$version = (Get-Item $app).VersionInfo.ProductVersion
if ($version -notmatch '^(\d+\.\d+\.\d+)(?:-dev)?$') {throw 'Unexpected application version'}
$numericVersion = $Matches[1]
# Fail packaging if a local build accidentally requires a companion runtime DLL.
$vswhere = Join-Path ([Environment]::GetFolderPath('ProgramFilesX86')) 'Microsoft Visual Studio/Installer/vswhere.exe'
$vs = & $vswhere -latest -products '*' -requires Microsoft.VisualStudio.Component.VC.Tools.x86.x64 -property installationPath
$dump = Get-ChildItem "$vs/VC/Tools/MSVC/*/bin/Hostx64/x64/dumpbin.exe" | Sort-Object FullName -Descending | Select-Object -First 1
$imports = & $dump.FullName /NOLOGO /DEPENDENTS $app | Out-String
if ($LASTEXITCODE -or $imports -notmatch 'kernel32\.dll' -or
    $imports -match '(?i)(?:msvcp\d+|vcruntime\d+|webview2loader)[\w_-]*\.dll') {
    throw 'Check the x64 MSVC static runtime and static WebView2 loader'
}
Write-Host 'No VC redistributable or WebView2 loader DLL import'
$helper = Join-Path $out 'MicrosoftEdgeWebview2Setup.exe'
Invoke-WebRequest -Uri 'https://go.microsoft.com/fwlink/p/?LinkId=2124703' -OutFile $helper -MaximumRetryCount 3 -ConnectionTimeoutSeconds 30
$sig = Get-AuthenticodeSignature -FilePath $helper
if ($sig.Status -ne 'Valid' -or $sig.SignerCertificate.GetNameInfo('SimpleName',$false) -ne 'Microsoft Corporation') {
    throw 'Invalid Microsoft signature on the WebView2 bootstrapper'
}
$compiler = Join-Path ([Environment]::GetFolderPath('ProgramFilesX86')) 'Inno Setup 6/ISCC.exe'
if (!(Test-Path $compiler)) { $compiler = (Get-Command ISCC.exe).Source }
& $compiler /Qp "/DTeaTabVersion=$version" "/DTeaTabNumericVersion=$numericVersion" "$PSScriptRoot/setup/TeaTab.iss"
if ($LASTEXITCODE) {throw "Installer build failed ($LASTEXITCODE)"}
Get-FileHash "$out/TeaTab-Setup.exe","$root/target/release/TeaTab.exe"
