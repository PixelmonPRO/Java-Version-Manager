#requires -Version 7.0
using namespace System.IO
using namespace System.IO.Compression

[CmdletBinding()]
param(
    [ValidatePattern('\A[a-zA-Z0-9_-]+\z')]
    [string] $OutputDir = 'candidate'
)

$ErrorActionPreference = 'Stop'
if (-not $IsWindows) { throw 'Run this script on Windows.' }
$root = [Path]::GetFullPath((Join-Path $PSScriptRoot '../..'))

$manifest = Import-PowerShellDataFile -LiteralPath (Join-Path $root 'scripts/ci/source-files.psd1')

function Assert-SourceDirectory([string] $Path) {
    $item = Get-Item -LiteralPath $Path -Force
    if ($item -isnot [DirectoryInfo] -or ($item.Attributes -band [FileAttributes]::ReparsePoint)) {
        throw "Expected an unlinked directory at $Path"
    }
}

Assert-SourceDirectory $root
[string[]] $paths = foreach ($folder in $manifest.Keys) {
    $directory = $root
    if ($folder) {
        foreach ($part in $folder.Split('/')) {
            $directory = Join-Path $directory $part
            Assert-SourceDirectory $directory
        }
    }
    foreach ($name in $manifest[$folder].Split(' ')) {
        $item = Get-Item -LiteralPath (Join-Path $directory $name) -Force
        if ($item -isnot [FileInfo] -or ($item.Attributes -band [FileAttributes]::ReparsePoint) -or $item.LinkType) {
            throw "Expected an unlinked source file at $directory/$name"
        }
        if ($folder) { "$folder/$name" } else { $name }
    }
}
[Array]::Sort($paths, [StringComparer]::Ordinal)

$toml = [File]::ReadAllText((Join-Path $root 'Cargo.toml'))
$package = [regex]::Match($toml, '(?ms)^\[workspace\.package\]\s*$(.*?)(?=^\[|\z)').Groups[1].Value
if ($package -cnotmatch '(?m)^version\s*=\s*"([0-9]+\.[0-9]+\.[0-9]+(?:-[A-Za-z0-9.-]+)?(?:\+[A-Za-z0-9.-]+)?)"\s*$') {
    throw 'Missing or invalid workspace.package version in Cargo.toml'
}
$prefix = "Java-Version-Manager-$($Matches[1])"
$target = Join-Path $root 'target'
$output = Join-Path $target $OutputDir
foreach ($dir in $target, $output) {
    if (!(Test-Path -LiteralPath $dir)) { [void][Directory]::CreateDirectory($dir) }
    Assert-SourceDirectory $dir
}
$stage = [Directory]::CreateDirectory((Join-Path $output ([guid]::NewGuid().ToString('N')))).FullName
try {
    $zip = Join-Path $stage "$prefix-source.zip"
    $stamp = [DateTimeOffset]::new(2000, 1, 1, 0, 0, 0, [TimeSpan]::Zero)
    $archive = [ZipFile]::Open($zip, 'Create')
    try {
        foreach ($path in $paths) {
            $entry = $archive.CreateEntry("$prefix/$path")
            $entry.LastWriteTime = $stamp
            $stream = $entry.Open()
            try {
                $source = [File]::OpenRead((Join-Path $root $path))
                try { $source.CopyTo($stream) } finally { $source.Dispose() }
            } finally {
                $stream.Dispose()
            }
        }
    } finally {
        $archive.Dispose()
    }

    $archive = [ZipFile]::OpenRead($zip)
    try {
        if ($archive.Entries.Count -ne $paths.Count) { throw 'Unexpected source file count' }
        for ($i = 0; $i -lt $paths.Count; $i++) {
            $path = $paths[$i]
            $entry = $archive.Entries[$i]
            if ($entry.FullName -cne "$prefix/$path") { throw "Wrong source entry for $path" }
            $stream = $entry.Open()
            try {
                $actual = (Get-FileHash -InputStream $stream).Hash
            } finally {
                $stream.Dispose()
            }
            if ($actual -ne (Get-FileHash -LiteralPath (Join-Path $root $path)).Hash) {
                throw "Source content mismatch for $path"
            }
        }
    } finally {
        $archive.Dispose()
    }
    $digest = & (Join-Path $PSScriptRoot 'save-portable.ps1') -Zip $zip -OutputDirectory $output
    "$digest  $prefix-source.zip ($($paths.Count) verified files)"
} finally {
    [Directory]::Delete($stage, $true)
}
