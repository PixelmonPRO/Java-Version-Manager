#requires -Version 7.4
using namespace System.IO
using namespace System.IO.Compression

[CmdletBinding()]
param(
    [Parameter(Mandatory)][string] $BundleDirectory,
    [ValidatePattern('\A[a-zA-Z0-9_-]+\z')][string] $OutputDir = 'installer',
    [string] $Iscc,
    [ValidatePattern('\A[0-9a-fA-F]{40}\z')][string] $CertificateThumbprint,
    [switch] $ExportBuildHash
)

$ErrorActionPreference = 'Stop'
if (!$IsWindows) { throw 'The setup compiler requires Windows.' }
if ($ExportBuildHash -and !$env:GITHUB_OUTPUT) { throw 'Missing GITHUB_OUTPUT' }
$signing = @{}
$compilerOptions = @()
if ($PSBoundParameters.ContainsKey('CertificateThumbprint')) {
    $signing.CertificateThumbprint = $CertificateThumbprint
    & "$PSScriptRoot/authenticode.ps1" -CheckCertificate @signing
    $shell = (Join-Path $PSHOME 'pwsh.exe').Replace('$', '$$')
    $signer = (Join-Path $PSScriptRoot 'authenticode.ps1').Replace('$', '$$')
    $command = '$q' + $shell + '$q -NoProfile -NonInteractive -File $q' + $signer +
        '$q -Sign -CertificateThumbprint ' + $CertificateThumbprint + ' -Path $f'
    $compilerOptions = @('/DSignRelease', "/SJVMCodeSign=$command")
}
$bundle = (Resolve-Path -LiteralPath $BundleDirectory).Path
if (!$Iscc) {
    $Iscc = @("$env:LOCALAPPDATA/Programs/Inno Setup 6/ISCC.exe", "${env:ProgramFiles(x86)}/Inno Setup 6/ISCC.exe") |
        Where-Object { Test-Path -LiteralPath $_ -PathType Leaf } | Select-Object -First 1
}
if (!$Iscc) { throw 'Install Inno Setup 6.7.3 or pass -Iscc with the full path to ISCC.exe.' }
$Iscc = (Get-Item -LiteralPath $Iscc).FullName
Push-Location (Join-Path $PSScriptRoot '../..')
try {
    $metadata = cargo metadata --locked --offline --no-deps --format-version 1 | ConvertFrom-Json
    if ($LASTEXITCODE -or !$metadata.workspace_members) { throw 'Cannot read workspace metadata.' }
    $versions = @($metadata.packages.version | Sort-Object -Unique)
    if ($versions.Count -ne 1 -or $versions[0] -cnotmatch '\A(2\.\d+\.\d+)(?:-rc\.[1-9]\d*)?\z') { throw 'Unexpected versions.' }
    $version = $versions[0]
    $fileVersion = "$($Matches[1]).0"
    & ./scripts/ci/check-bundle.ps1 -Directory $bundle -Version $version
    $stem = "Java-Version-Manager-$version"
    $output = [Directory]::CreateDirectory((Join-Path $PWD "target/$OutputDir")).FullName
    foreach ($dir in (Split-Path $output), $output) {
        if ((Get-Item -LiteralPath $dir -Force).Attributes -band [FileAttributes]::ReparsePoint) { throw "Linked output: $dir" }
    }
    if (Get-ChildItem -LiteralPath $output -Force) { throw 'Use a new empty installer directory.' }
    $work = [Directory]::CreateTempSubdirectory('jvm-build-').FullName
    try {
        $payload = Join-Path $work 'files'
        $source = Join-Path $bundle "$stem-windows-x64.zip"
        [ZipFile]::ExtractToDirectory($source, $payload)
        foreach ($exe in 'java-manager.exe', 'set-java.exe') {
            & "$PSScriptRoot/authenticode.ps1" -Path (Join-Path $payload $exe) @signing
        }
        & "$PSScriptRoot/setup-art.ps1" -Directory $work
        & $Iscc /Qp @compilerOptions "/DProductVersion=$version" "/DFileVersion=$fileVersion" "/DPortable=$payload" "/DArt=$work" "/DBuildOutput=$work" "$PSScriptRoot/manager.iss"
        if ($LASTEXITCODE) { throw "ISCC failed with exit code $LASTEXITCODE" }
        $setup = Join-Path $work "$stem-setup-x64.exe"
        & "$PSScriptRoot/authenticode.ps1" -Path $setup @signing
        $digest = & "$PSScriptRoot/save-portable.ps1" -Zip $setup -OutputDirectory $output
        & ./scripts/ci/check-installer.ps1 -Directory $output -Version $version -SetupHash $digest
        if ($ExportBuildHash) { [File]::AppendAllLines($env:GITHUB_OUTPUT, [string[]]@("setup_sha256=$digest")) }
    } finally {
        [Directory]::Delete($work, $true)
    }
} finally {
    Pop-Location
}
