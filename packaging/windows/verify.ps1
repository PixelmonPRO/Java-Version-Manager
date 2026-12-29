#requires -Version 7.4
[CmdletBinding()]
param(
    [ValidatePattern('\A[a-zA-Z0-9_-]+\z')]
    [string] $OutputDir = 'candidate',
    [ValidatePattern('\A[0-9a-fA-F]{40}\z')][string] $CertificateThumbprint,
    [switch] $ExportBuildHashes
)

$ErrorActionPreference = 'Stop'
if (!$IsWindows) { throw 'Windows x64 and the MSVC toolchain are required.' }
if ($ExportBuildHashes -and !$env:GITHUB_OUTPUT) { throw 'Missing GITHUB_OUTPUT for build checksums.' }
$signing = @{}
if ($PSBoundParameters.ContainsKey('CertificateThumbprint')) {
    $signing.CertificateThumbprint = $CertificateThumbprint
    & "$PSScriptRoot/authenticode.ps1" -CheckCertificate @signing
}

function Invoke-CheckedCargo {
    & cargo @args
    if ($LASTEXITCODE) { throw "cargo $args failed with exit code $LASTEXITCODE" }
}

Push-Location -LiteralPath (Join-Path $PSScriptRoot '../..')
try {
    $metadata = cargo metadata --locked --offline --no-deps --format-version 1 | ConvertFrom-Json
    if ($LASTEXITCODE -or !$metadata.workspace_members) { throw 'Missing locked workspace metadata' }
    $members = @($metadata.packages | Where-Object { $_.id -in $metadata.workspace_members })
    $versions = @($members.version | Sort-Object -Unique)
    if ($versions.Count -ne 1 -or $versions[0] -cnotmatch '^2\.\d+\.\d+(-rc\.[1-9]\d*)?$') {
        throw 'Expected all workspace members at the same 2.x candidate or stable version.'
    }
    $version = $versions[0]
    $out = Join-Path $PWD "target/$OutputDir"
    $names = foreach ($suffix in 'windows-x64', 'source') {
        "Java-Version-Manager-$version-$suffix.zip"
        "Java-Version-Manager-$version-$suffix.zip.sha256"
    }
    if (Test-Path -LiteralPath $out) {
        $dir = Get-Item -LiteralPath $out -Force
        if (!$dir.PSIsContainer -or ($dir.Attributes -band [IO.FileAttributes]::ReparsePoint)) {
            throw 'Output must be an ordinary directory under target.'
        }
        foreach ($item in Get-ChildItem -LiteralPath $out -Force) {
            if ($item.Name -cnotin $names -or $item.PSIsContainer -or $item.LinkType) {
                throw "Unexpected output $item. Use a separate -OutputDir."
            }
        }
    }
    & "$PSScriptRoot/../../scripts/check-docs.ps1"
    & "$PSScriptRoot/../../scripts/test-docs.ps1"
    & "$PSScriptRoot/../../scripts/ci/test-build-hashes.ps1"
    & "$PSScriptRoot/test-legacy.ps1"
    & "$PSScriptRoot/test-authenticode.ps1"
    Invoke-CheckedCargo fmt --all '--' --check
    $testDir = Join-Path $PWD 'target/gui-dev'
    Invoke-CheckedCargo test --workspace --offline --locked --no-fail-fast --target-dir $testDir
    Invoke-CheckedCargo clippy --workspace --offline --locked --all-targets --all-features --target-dir $testDir '--' -D warnings -A clippy::multiple-crate-versions
    & "$PSScriptRoot/test-portable.ps1"
    & "$PSScriptRoot/test-source.ps1"
    & "$PSScriptRoot/portable.ps1" -OutputDir $OutputDir @signing
    & "$PSScriptRoot/source.ps1" -OutputDir $OutputDir
    $checks = Join-Path $PSScriptRoot '../../scripts/ci'
    & "$checks/check-bundle.ps1" -Directory $out -Version $version
    if (!$version.Contains('-')) {
        & "$checks/test-release.ps1" -AssetDirectory $out
    } else {
        & "$checks/test-release.ps1"
    }
    $outputs = foreach ($suffix in 'windows-x64', 'source') {
        $file = Join-Path $out "Java-Version-Manager-$version-$suffix.zip"
        $key = if ($suffix -eq 'source') { 'source_sha256' } else { 'windows_sha256' }
        $digest = (Get-FileHash -LiteralPath $file -Algorithm SHA256).Hash.ToLowerInvariant()
        Write-Host "PASS $([IO.Path]::GetFileName($file)) $digest"
        "$key=$digest"
    }
    if ($ExportBuildHashes) {
        [IO.File]::AppendAllLines($env:GITHUB_OUTPUT, [string[]] $outputs)
    }
} finally {
    Pop-Location
}
