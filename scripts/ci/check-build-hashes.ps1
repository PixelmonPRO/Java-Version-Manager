#requires -Version 7.0
[CmdletBinding()]
param(
    [Parameter(Mandatory)][string] $Directory,
    [Parameter(Mandatory)][ValidatePattern('\A[12]\.[0-9]+\.[0-9]+(?:-rc\.[1-9][0-9]*)?\z')][string] $Version,
    [Parameter(Mandatory, ParameterSetName='Windows')][ValidatePattern('\A[0-9a-fA-F]{64}\z')][string] $WindowsHash,
    [Parameter(Mandatory, ParameterSetName='Windows')][ValidatePattern('\A[0-9a-fA-F]{64}\z')][string] $SourceHash,
    [Parameter(Mandatory, ParameterSetName='Legacy')][ValidatePattern('\A[0-9a-fA-F]{64}\z')][string] $LegacyHash
)

$ErrorActionPreference = 'Stop'
$root = Get-Item -LiteralPath $Directory -Force -ErrorAction SilentlyContinue
if ($root -isnot [IO.DirectoryInfo] -or $root.LinkType -or ($root.Attributes -band [IO.FileAttributes]::ReparsePoint)) {
    throw "Expected a regular build output directory at $Directory"
}

# Use digests from the build job, independently of the downloaded sidecars.
$digests = if ($PSCmdlet.ParameterSetName -eq 'Legacy') {
    if ($Version -cnotmatch '^1\.[0-9]+\.[0-9]+$') { throw 'Expected a stable 1.x version' }
    @{ 'java-manager.zip' = $LegacyHash }
} else {
    if (!$Version.StartsWith('2.')) { throw 'Expected a 2.x version' }
    @{
        "Java-Version-Manager-$Version-windows-x64.zip" = $WindowsHash
        "Java-Version-Manager-$Version-source.zip" = $SourceHash
    }
}
foreach ($name in $digests.Keys) {
    $file = Get-Item -LiteralPath (Join-Path $root.FullName $name) -Force -ErrorAction SilentlyContinue
    if ($file -isnot [IO.FileInfo] -or $file.LinkType -or ($file.Attributes -band [IO.FileAttributes]::ReparsePoint) -or !$file.Length) {
        throw "Expected a regular build output at $name"
    }
    if ((Get-FileHash -LiteralPath $file.FullName -Algorithm SHA256).Hash -ne $digests[$name]) {
        throw "Build SHA-256 mismatch for $name"
    }
}
"PASS $($digests.Count) ZIP(s) match the build job outputs"
