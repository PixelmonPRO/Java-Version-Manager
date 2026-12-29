#requires -Version 7.0
using namespace System.IO

[CmdletBinding()]
param(
    [Parameter(Mandatory)][string] $Zip,
    [Parameter(Mandatory)][string] $OutputDirectory
)

$ErrorActionPreference = 'Stop'

function Get-PortableHash([string] $Path) {
    $item = Get-Item -LiteralPath $Path -Force
    if ($item -isnot [FileInfo] -or ($item.Attributes -band [FileAttributes]::ReparsePoint) -or $item.LinkType) {
        throw [IOException]::new("Expected a regular unlinked file at $Path")
    }
    return (Get-FileHash -LiteralPath $Path -Algorithm SHA256).Hash
}

$output = Get-Item -LiteralPath $OutputDirectory -Force
if ($output -isnot [DirectoryInfo] -or ($output.Attributes -band [FileAttributes]::ReparsePoint)) {
    throw [IOException]::new("Expected an unlinked output directory at $OutputDirectory")
}
$name = [Path]::GetFileName($Zip)
$destination = Join-Path $output.FullName $name
$digest = (Get-PortableHash $Zip).ToLowerInvariant()
$stream = [File]::Open("$Zip.sha256", [FileMode]::CreateNew)
try {
    $stream.Write([Text.Encoding]::ASCII.GetBytes("$digest  $name`n"))
} finally {
    $stream.Dispose()
}
$expected = [ordered]@{ '' = $digest; '.sha256' = Get-PortableHash "$Zip.sha256" }

# Check both names before moving either file. A retry can finish an interrupted pair.
$missing = foreach ($suffix in $expected.Keys) {
    $path = "$destination$suffix"
    if (!(Test-Path -LiteralPath $path)) {
        $suffix
    } elseif ((Get-PortableHash $path) -ne $expected[$suffix]) {
        throw [IOException]::new("Existing output differs at $path. Use a new -OutputDir under target.")
    }
}
foreach ($suffix in $missing) {
    [File]::Move("$Zip$suffix", "$destination$suffix")
}
foreach ($suffix in $expected.Keys) {
    if ((Get-PortableHash "$destination$suffix") -ne $expected[$suffix]) {
        throw [IOException]::new("Published file verification failed at $destination$suffix")
    }
}
return $digest
