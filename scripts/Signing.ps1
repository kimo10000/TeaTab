# The key stays in the Windows certificate provider. A thumbprint selects a
# certificate, never the algorithm used to sign the file.
function Get-TeaTabSigningTool([string]$Thumbprint,[bool]$TestOnly) {
    if (!$IsWindows -or $Thumbprint -notmatch '^[a-fA-F0-9]{40}$') {throw 'Expected a certificate thumbprint'}
    $cert=Get-Item -LiteralPath "Cert:\CurrentUser\My\$Thumbprint" -ErrorAction Stop
    if (!$cert.HasPrivateKey -or $cert.NotAfter -le (Get-Date) -or $cert.NotBefore -gt (Get-Date) -or
        '1.3.6.1.5.5.7.3.3' -notin @($cert.Extensions | Where-Object { $_.Oid.Value -eq '2.5.29.37' } | ForEach-Object { $_.EnhancedKeyUsages.Value })) {throw 'A current code signing certificate with its key is required'}
    $params=@('sign','/s','My','/sha1',$cert.Thumbprint,'/fd','SHA256')
    if ($TestOnly) {
        if ($env:RUNNER_ENVIRONMENT -ne 'github-hosted' -or $env:GITHUB_ACTIONS -ne 'true' -or
            $cert.Subject -notmatch '^CN=TeaTab CI [0-9a-f]{32}$' -or $cert.Subject -ne $cert.Issuer) {
            throw 'Test identity allowed only on the disposable Windows test runner'
        }
    } else {
        if ($cert.Subject -eq $cert.Issuer -or !$cert.Verify()) {throw 'Untrusted production identity'}
        $params+=@('/tr','http://timestamp.digicert.com','/td','SHA256')
    }
    $bin=Join-Path ([Environment]::GetFolderPath('ProgramFilesX86')) 'Windows Kits\10\bin'
    $tool=Get-ChildItem "$bin\*\x64\signtool.exe" | Sort-Object FullName -Descending | Select-Object -First 1
    if (!$tool) {throw 'Windows SDK SignTool is missing'}
    [pscustomobject]@{Path=$tool.FullName;Arguments=$params;Thumbprint=$cert.Thumbprint;TestOnly=$TestOnly}
}

function Assert-TeaTabSignature($Tool,[string]$Path) {
    $signature=Get-AuthenticodeSignature -LiteralPath $Path
    if ($signature.Status -ne 'Valid' -or $signature.SignerCertificate.Thumbprint -ne $Tool.Thumbprint -or
        (!$Tool.TestOnly -and !$signature.TimeStamperCertificate)) {
        throw "Invalid publisher or timestamp on $([IO.Path]::GetFileName($Path))"
    }
    & $Tool.Path verify /pa /all /q $Path
    if ($LASTEXITCODE) {throw 'SignTool verification failed'}
}

function Protect-TeaTabFile($Tool,[string]$Path) {
    $parameters=$Tool.Arguments
    & $Tool.Path @parameters $Path
    if ($LASTEXITCODE) {throw 'Code signing failed'}
    Assert-TeaTabSignature $Tool $Path
}
