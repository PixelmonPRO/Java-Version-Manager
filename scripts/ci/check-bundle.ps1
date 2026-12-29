#requires -Version 7.0
using namespace System.IO
using namespace System.IO.Compression

[CmdletBinding()]
param(
    [Parameter(Mandatory)][string] $Directory,
    [Parameter(Mandatory)][string] $Version
)

$ErrorActionPreference = 'Stop'
$legacy = $Version -cmatch '\A1\.(?:0|[1-9][0-9]*)\.(?:0|[1-9][0-9]*)\z'
if (!$legacy -and $Version -cnotmatch '\A2\.(?:0|[1-9][0-9]*)\.(?:0|[1-9][0-9]*)(?:-rc\.[1-9][0-9]*)?\z') {
    throw 'Expected stable 1.x, stable 2.x or candidate 2.x.'
}

$checkout = [Path]::GetFullPath((Join-Path $PSScriptRoot '../..'))
if ((Get-Item -LiteralPath $checkout -Force).Attributes -band [FileAttributes]::ReparsePoint) {
    throw 'Expected an ordinary checkout directory'
}

function Get-SourceFile([string] $Relative) {
    $path = $checkout
    foreach ($part in $Relative.Split('/')) {
        if ($part -cnotmatch '\A[a-zA-Z0-9_.-]+\z' -or $part.EndsWith('.')) { throw "Invalid source path $Relative" }
        $path = Join-Path $path $part
        $item = Get-Item -LiteralPath $path -Force -ErrorAction SilentlyContinue
        if (!$item -or $item.LinkType -or ($item.Attributes -band [FileAttributes]::ReparsePoint)) {
            throw "Missing or linked source path $Relative"
        }
    }
    if ($item -isnot [FileInfo]) { throw "Expected source file $Relative" }
    return $path
}

function Assert-Executable([string] $Name, [byte[]] $Bytes) {
    # Use a random local filename. Never run the program or extract an archive path.
    $file = [Path]::GetTempFileName()
    try {
        [File]::WriteAllBytes($file, $Bytes)
        $info = [Diagnostics.FileVersionInfo]::GetVersionInfo($file)
        if ($info.OriginalFilename -cne $Name -or $info.ProductName -cne 'Java Version Manager' -or
            $info.FileVersion -cne $Version -or $info.ProductVersion -cne $Version -or
            $info.IsPreRelease -ne $Version.Contains('-')) {
            throw "Incorrect version information in $Name"
        }
    } finally {
        [File]::Delete($file)
    }
}

function Read-BundleArchive([string] $Path, [string] $Root, [string[]] $Names) {
    $remaining = [Collections.Generic.HashSet[string]]::new($Names, [StringComparer]::Ordinal)
    $archive = [ZipFile]::OpenRead($Path)
    $hashes = @{}
    try {
        foreach ($entry in $archive.Entries) {
            $name = $entry.FullName
            if (!$name.StartsWith($Root, [StringComparison]::Ordinal) -or
                !$remaining.Remove($name.Substring($Root.Length)) -or $entry.ExternalAttributes -ne 0) {
                throw "Unexpected or duplicate entry in $Path"
            }
            $key = $name.Substring($Root.Length)
            $limit = if ($key.EndsWith('.exe')) { 128MB } else { 16MB }
            if ($entry.Length -le 0 -or $entry.Length -gt $limit) { throw "Invalid length for $key" }
            $bytes = [byte[]]::new($entry.Length)
            $stream = $entry.Open()
            try {
                $offset = 0
                while ($offset -lt $bytes.Length) {
                    $read = $stream.Read($bytes, $offset, $bytes.Length - $offset)
                    if (!$read) { throw "Truncated entry $key" }
                    $offset += $read
                }
                if ($stream.ReadByte() -ne -1) { throw "Invalid length for $key" }
            } finally {
                $stream.Dispose()
            }
            $hashes[$key] = (Get-FileHash -InputStream ([MemoryStream]::new($bytes))).Hash
            if ($key.EndsWith('.exe')) { Assert-Executable $key $bytes }
            if ($key -cin 'START-EN.txt', 'START-RU.txt' -and
                ![Text.Encoding]::UTF8.GetString($bytes).Contains($windows)) {
                throw "Wrong release in $key"
            }
            if ($key -ceq 'Cargo.toml') {
                $package = [regex]::Match([Text.Encoding]::UTF8.GetString($bytes),
                    '(?ms)^\[workspace\.package\]\s*$(.*?)(?=^\[|\z)').Groups[1].Value
                if ($package -cnotmatch '(?m)^version\s*=\s*"([^"]+)"\s*$' -or $Matches[1] -cne $Version) {
                    throw 'Wrong source workspace version'
                }
            }
        }
        if ($remaining.Count) { throw "Missing entries in $Path" }
    } finally {
        $archive.Dispose()
    }
    return $hashes
}

$prefix = "Java-Version-Manager-$Version"
$windows = "$prefix-windows-x64.zip"
$source = "$prefix-source.zip"
$folder = Get-Item -LiteralPath $Directory -Force
if ($folder -isnot [DirectoryInfo] -or ($folder.Attributes -band [FileAttributes]::ReparsePoint)) {
    throw 'Expected an ordinary bundle directory'
}
$files = @(Get-ChildItem -LiteralPath $folder.FullName -Force)
$archives = if ($legacy) { 'java-manager.zip' } else { $windows, $source }
[string[]] $expected = foreach ($name in $archives) { $name; "$name.sha256" }
$names = [Collections.Generic.HashSet[string]]::new($expected, [StringComparer]::Ordinal)
if ($files.Count -ne $expected.Count -or !$names.SetEquals([string[]]$files.Name)) {
    throw 'Expected only release ZIP files and their checksums'
}
foreach ($file in $files) {
    if ($file -isnot [FileInfo] -or $file.LinkType -or ($file.Attributes -band [FileAttributes]::ReparsePoint)) {
        throw "Expected an ordinary file for $($file.Name)"
    }
}
foreach ($name in $archives) {
    $path = Join-Path $folder.FullName $name
    $hash = (Get-FileHash -LiteralPath $path).Hash.ToLowerInvariant()
    $record = "$hash  $name`n"
    if ([FileInfo]::new("$path.sha256").Length -ne $record.Length -or
        !$record.Equals([Text.Encoding]::ASCII.GetString([File]::ReadAllBytes("$path.sha256")))) {
        throw "Checksum mismatch for $name"
    }
}

if ($legacy) {
    $metadata = Get-Content -LiteralPath (Get-SourceFile 'version.json') -Raw | ConvertFrom-Json
    if ($metadata.latestVersion -cne $Version) { throw 'Tag differs from version.json.' }
    $files = Import-PowerShellDataFile -LiteralPath (Get-SourceFile 'scripts/ci/legacy-files.psd1')
    $hashes = Read-BundleArchive (Join-Path $folder.FullName 'java-manager.zip') '' @($files.Keys)
    foreach ($name in $files.Keys) {
        $path = Get-SourceFile $files[$name]
        if ($name -ceq 'README.md') {
            $text = [Text.Encoding]::UTF8.GetString([File]::ReadAllBytes($path))
            $text = $text.Replace('(../../LICENSES/CC-BY-NC-4.0.txt)', '(LICENSE)')
            $hash = (Get-FileHash -InputStream ([MemoryStream]::new([Text.Encoding]::UTF8.GetBytes($text)))).Hash
        } else {
            $hash = (Get-FileHash -LiteralPath $path).Hash
        }
        if ($hashes[$name] -cne $hash) { throw "Legacy content mismatch for $name" }
    }
    "PASS $Version legacy bundle, $($files.Count) files"
    return
}

$manifest = Import-PowerShellDataFile -LiteralPath (Get-SourceFile 'scripts/ci/source-files.psd1')
$paths = foreach ($dir in $manifest.Keys) {
    foreach ($name in $manifest[$dir].Split(' ')) {
        if ($dir) { "$dir/$name" } else { $name }
    }
}
$portable = Import-PowerShellDataFile -LiteralPath (Get-SourceFile 'scripts/ci/portable-files.psd1')
$src = Read-BundleArchive (Join-Path $folder.FullName $source) "$prefix/" $paths
$win = Read-BundleArchive (Join-Path $folder.FullName $windows) '' (@($portable.Keys) + 'THIRD-PARTY-NOTICES.txt')
foreach ($key in $portable.Keys) {
    if (!$key.EndsWith('.exe') -and $win[$key] -cne $src[$portable[$key]]) {
        throw "Bundle content mismatch for $key"
    }
}
foreach ($key in $paths) {
    if ($src[$key] -cne (Get-FileHash -LiteralPath (Get-SourceFile $key)).Hash) {
        throw "Source checkout mismatch for $key"
    }
}
"PASS $Version bundle, $($src.Count) source files and $($win.Count) portable files"
