#requires -Version 7.4
[CmdletBinding()]
param()

$ErrorActionPreference = 'Stop'
$signer = Join-Path $PSScriptRoot 'authenticode.ps1'
$missing = '0' * 40

function Assert-Refusal([string] $Reason, [scriptblock] $Action) {
    try { & $Action } catch {
        if (!$_.Exception.Message.Contains($Reason)) { throw }
        "PASS refused $Reason"
        return
    }
    throw "Expected refusal: $Reason"
}

$dir = [IO.Directory]::CreateTempSubdirectory('jvm-signing-').FullName
try {
    $file = Join-Path $dir 'test file.ps1'
    [IO.File]::WriteAllText($file, 'Write-Output test')
    $before = (Get-FileHash -LiteralPath $file).Hash
    & $signer -Path $file
    Assert-Refusal 'thumbprint is required' { & $signer -Path $file -Sign }
    Assert-Refusal 'invalid Authenticode signer' { & $signer -Path $file -CertificateThumbprint $missing }
    Assert-Refusal 'trusted, current code-signing certificate' { & $signer -Path $file -Sign -CertificateThumbprint $missing }
    Assert-Refusal 'trusted, current code-signing certificate' { & "$PSScriptRoot/portable.ps1" -CertificateThumbprint $missing }
    Assert-Refusal 'trusted, current code-signing certificate' {
        & "$PSScriptRoot/installer.ps1" -CertificateThumbprint $missing -BundleDirectory $dir
    }
    Assert-Refusal 'trusted, current code-signing certificate' {
        & "$PSScriptRoot/test-installer.ps1" -CertificateThumbprint $missing -BundleDirectory $dir -Iscc 'unused'
    }
    if ((Get-FileHash -LiteralPath $file).Hash -ne $before -or @(Get-ChildItem -LiteralPath $dir -Force).Count -ne 1) {
        throw 'A failed signing attempt changed the input or left an output.'
    }
    $hostFile = Join-Path $PSHOME 'pwsh.exe'
    $signature = Get-AuthenticodeSignature -LiteralPath $hostFile
    if ($signature.Status -eq 'Valid' -and $signature.SignatureType -eq 'Authenticode' -and $signature.TimeStamperCertificate) {
        & $signer -Path $hostFile -CertificateThumbprint $signature.SignerCertificate.Thumbprint
        Assert-Refusal 'invalid Authenticode signer' { & $signer -Path $hostFile -CertificateThumbprint $missing }
        Assert-Refusal 'Unexpected signature in unsigned build' { & $signer -Path $hostFile }
        'PASS verified a signed, timestamped PowerShell executable and rejected the wrong signer'
    } else {
        'No timestamped Authenticode signature on this PowerShell host. Positive verification skipped.'
    }
} finally {
    [IO.Directory]::Delete($dir, $true)
}
