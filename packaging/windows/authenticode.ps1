#requires -Version 7.4
[CmdletBinding(DefaultParameterSetName = 'File')]
param(
    [Parameter(Mandatory, ParameterSetName = 'Certificate')][switch] $CheckCertificate,
    [Parameter(ParameterSetName = 'Certificate')][switch] $InnoSetup,
    [Parameter(Mandatory, ParameterSetName = 'File')][string] $Path,
    [Parameter(ParameterSetName = 'File')][switch] $Sign,
    [ValidatePattern('\A[0-9a-fA-F]{40}\z')][string] $CertificateThumbprint
)

$ErrorActionPreference = 'Stop'
if (!$IsWindows) { throw 'Authenticode checks require Windows.' }
if ($PSCmdlet.ParameterSetName -eq 'File') {
    $file = Get-Item -LiteralPath $Path -Force
    if ($file -isnot [IO.FileInfo] -or !$file.Length -or $file.LinkType -or ($file.Attributes -band [IO.FileAttributes]::ReparsePoint)) {
        throw 'Expected a regular, non-empty file.'
    }
    $Path = $file.FullName
    if (!$CertificateThumbprint -and !$Sign) {
        if ((Get-AuthenticodeSignature -LiteralPath $Path).Status -ne 'NotSigned') {
            throw "Unexpected signature in unsigned build: $Path"
        }
        return
    }
}
if (!$CertificateThumbprint) { throw 'A signing certificate thumbprint is required.' }
if ($CheckCertificate -or $Sign) {
    $cert = Get-ChildItem Cert:\CurrentUser\My -CodeSigningCert |
        Where-Object Thumbprint -EQ $CertificateThumbprint | Select-Object -First 1
    $now = Get-Date
    if (!$cert -or !$cert.HasPrivateKey -or $now -lt $cert.NotBefore -or $now -ge $cert.NotAfter -or
        $cert.Subject -eq $cert.Issuer -or !$cert.Verify()) {
        throw 'Expected a trusted, current code-signing certificate with a private key in CurrentUser\My.'
    }
}
$sdk = Join-Path ([Environment]::GetFolderPath('ProgramFilesX86')) 'Windows Kits\10\bin'
$toolkit = Get-ChildItem -LiteralPath $sdk -Directory | Where-Object {
    $_.Name -match '^\d+\.\d+\.\d+\.\d+$' -and (Test-Path -LiteralPath "$($_.FullName)\x64\signtool.exe" -PathType Leaf)
} | Sort-Object { [version]$_.Name } -Descending | Select-Object -First 1
if (!$toolkit) { throw 'Install SignTool from the Windows SDK.' }
if ($CheckCertificate) {
    if ($InnoSetup) {
        $shell = (Join-Path $PSHOME 'pwsh.exe').Replace('$', '$$')
        $signer = $PSCommandPath.Replace('$', '$$')
        $command = '$q' + $shell + '$q -NoProfile -NonInteractive -File $q' + $signer +
            '$q -Sign -CertificateThumbprint ' + $CertificateThumbprint + ' -Path $f'
        '/DSignRelease'
        "/SJVMCodeSign=$command"
    }
    return
}

$tool = Join-Path $toolkit.FullName 'x64\signtool.exe'
if ($Sign) {
    & $tool sign /s My /sha1 $CertificateThumbprint /fd SHA256 /tr http://timestamp.digicert.com /td SHA256 $Path
    if ($LASTEXITCODE -ne 0) { throw "SignTool failed to sign $Path" }
}
$signature = Get-AuthenticodeSignature -LiteralPath $Path
if ($signature.Status -ne 'Valid' -or $signature.SignatureType -ne 'Authenticode' -or
    $signature.SignerCertificate.Thumbprint -ne $CertificateThumbprint -or !$signature.TimeStamperCertificate) {
    throw "Missing timestamp or invalid Authenticode signer: $Path"
}
& $tool verify /pa /all /tw $Path
if ($LASTEXITCODE -ne 0) { throw "SignTool failed to verify $Path" }
