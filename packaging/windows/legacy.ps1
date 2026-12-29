#requires -Version 7.0
using namespace System.IO
using namespace System.IO.Compression

[CmdletBinding()]
param(
    [ValidatePattern('\A[a-zA-Z0-9_-]+\z')]
    [string] $OutputDir = 'legacy'
)

$ErrorActionPreference = 'Stop'
$root = [Path]::GetFullPath((Join-Path $PSScriptRoot '../..'))
$files = Import-PowerShellDataFile -LiteralPath (Join-Path $root 'scripts/ci/legacy-files.psd1')
[string[]] $entries = $files.Keys
[Array]::Sort($entries, [StringComparer]::Ordinal)

function Assert-Directory([string] $Path) {
    $item = Get-Item -LiteralPath $Path -Force
    if ($item -isnot [DirectoryInfo] -or ($item.Attributes -band [FileAttributes]::ReparsePoint)) {
        throw "Expected an unlinked directory at $Path"
    }
}

foreach ($path in '.', 'docs', 'docs/legacy', 'LICENSES', 'src', 'src/lang') {
    Assert-Directory (Join-Path $root $path)
}
$target = Join-Path $root 'target'
$output = Join-Path $target $OutputDir
foreach ($dir in $target, $output) {
    [void][Directory]::CreateDirectory($dir)
    Assert-Directory $dir
}
$stage = [Directory]::CreateDirectory((Join-Path $output ([guid]::NewGuid().ToString('N')))).FullName
try {
    $zip = Join-Path $stage 'java-manager.zip'
    $archive = [ZipFile]::Open($zip, 'Create')
    try {
        foreach ($name in $entries) {
            $item = Get-Item -LiteralPath (Join-Path $root $files[$name]) -Force
            if ($item -isnot [FileInfo] -or ($item.Attributes -band [FileAttributes]::ReparsePoint) -or $item.LinkType) {
                throw "Expected an unlinked file at $item"
            }
            $bytes = [File]::ReadAllBytes($item.FullName)
            if (!$bytes.Length) { throw "Empty file at $item" }
            if ($name -ceq 'README.md') {
                $text = [Text.Encoding]::UTF8.GetString($bytes)
                $link = '(../../LICENSES/CC-BY-NC-4.0.txt)'
                if (!$text.Contains($link)) { throw 'Missing legacy licence link' }
                $text = $text.Replace($link, '(LICENSE)')
                $html = (ConvertFrom-Markdown -InputObject $text).Html
                foreach ($targetLink in [regex]::Matches($html, '(?i)\b(?:href|src|srcset)=["'']([^"'']+)')) {
                    if ($targetLink.Groups[1].Value -cnotmatch '^(?:LICENSE$|#|https://)') {
                        throw "Unresolved link in legacy ZIP: $($targetLink.Groups[1].Value)"
                    }
                }
                $bytes = [Text.Encoding]::UTF8.GetBytes($text)
            }
            $entry = $archive.CreateEntry($name)
            $entry.LastWriteTime = [DateTimeOffset]::new(2000, 1, 1, 0, 0, 0, [TimeSpan]::Zero)
            $stream = $entry.Open()
            try { $stream.Write($bytes, 0, $bytes.Length) } finally { $stream.Dispose() }
        }
    } finally {
        $archive.Dispose()
    }
    $digest = & (Join-Path $PSScriptRoot 'save-portable.ps1') -Zip $zip -OutputDirectory $output
    "$digest  java-manager.zip"
} finally {
    [Directory]::Delete($stage, $true)
}
