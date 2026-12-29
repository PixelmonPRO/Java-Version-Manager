#requires -Version 7.0
using namespace System.IO

$ErrorActionPreference = 'Stop'
$root = [Path]::GetFullPath((Join-Path $PSScriptRoot '..'))
$toml = [File]::ReadAllText((Join-Path $root 'Cargo.toml'))
$package = [regex]::Match($toml, '(?ms)^\[workspace\.package\]\s*$(.*?)(?=^\[|\z)').Groups[1].Value
if ($package -cnotmatch '(?m)^version\s*=\s*"(2\.\d+\.\d+(?:-rc\.\d+)?)"\s*$') {
    throw 'Missing workspace 2.x version'
}
$version = $Matches[1]
foreach ($doc in 'README.md', 'README.ru.md', 'CHANGELOG.md', 'packaging/windows/START-RU.txt', 'packaging/windows/START-EN.txt') {
    if ([File]::ReadAllText((Join-Path $root $doc)) -cnotmatch "(?<![\d.])$([regex]::Escape($version))(?![\d.]|-rc)") {
        throw "Version $version missing in $doc"
    }
}

$heading = Get-Content -LiteralPath (Join-Path $root 'docs/README.md') -TotalCount 1
if ($heading -cnotmatch "^# Java Version Manager $([regex]::Escape($version))(?=\s|$)") {
    throw "Version $version missing in docs/README.md heading"
}
$archive = "Java-Version-Manager-$version-windows-x64.zip"
$guides = @('docs/guides/getting-started.md', 'packaging/windows/START-EN.txt', 'packaging/windows/START-RU.txt')
if (!$version.Contains('-')) { $guides += "docs/releases/$version.md" }
$reference = $null
foreach ($doc in $guides) {
    $guide = [File]::ReadAllText((Join-Path $root $doc)).Replace("`r`n", "`n")
    if ($guide -cnotmatch ('(?m)^\$zip\s*=\s*[''"]' + [regex]::Escape($archive) + '[''"]\s*$')) {
        throw "Expected $archive in $doc"
    }
    if (!$guide.Contains('Authenticode')) { throw "Missing signing information in $doc" }
    # Check parity and syntax without executing text from the documentation.
    $blocks = [regex]::Matches($guide, '(?ms)^& \{\n\$zip = .*?^"SHA-256 OK  \$zip"\n\}$')
    if ($blocks.Count -ne 1 -or ($reference -and $blocks[0].Value -cne $reference)) {
        throw "Checksum example differs in $doc"
    }
    if (!$reference) {
        $reference = $blocks[0].Value
        $tokens = $errors = $null
        [void][Management.Automation.Language.Parser]::ParseInput($reference, [ref] $tokens, [ref] $errors)
        if ($errors.Count) { throw "Invalid PowerShell example in $doc" }
    }
}

$portable = @('CHANGELOG.md', 'docs/SETTINGS.md', 'docs/IDE.md', 'docs/ACTIVATION.md',
    'docs/PACKAGES.md', 'docs/RUST-MIGRATION.md', 'docs/UPDATES.md')
$updates = Get-Content -LiteralPath (Join-Path $root 'version.json') -Raw | ConvertFrom-Json
if ($updates.latestVersion -cne '1.1.5' -or
    $updates.downloadUrl -cne 'https://github.com/PixelmonPRO/Java-Version-Manager/releases/download/v1.1.5/java-manager.zip') {
    throw 'Expected version.json to point to the archived PowerShell 1.1.5 release'
}
$legacy = 'docs/legacy/README.md'
$licence = 'LICENSES/CC-BY-NC-4.0.txt'
if (![File]::ReadAllText((Join-Path $root $legacy)).Contains("(../../$licence)")) {
    throw 'Missing legacy licence link'
}

# Render first so code examples are ignored and reference links are resolved.
$pages = @{}
$anchors = @{}
foreach ($folder in '.', 'docs', 'docs/legacy', 'docs/guides', 'docs/releases', '.github', 'crates/app/assets') {
    if (!(Test-Path -LiteralPath (Join-Path $root $folder))) { continue }
    foreach ($file in Get-ChildItem -LiteralPath (Join-Path $root $folder) -File -Filter '*.md') {
        $doc = [Path]::GetRelativePath($root, $file.FullName).Replace('\','/')
        $html = (ConvertFrom-Markdown -LiteralPath $file.FullName).Html
        $pages[$doc] = $html
        $ids = [Collections.Generic.HashSet[string]]::new([StringComparer]::Ordinal)
        foreach ($heading in [regex]::Matches($html, '(?is)<h[1-6]\b[^>]*>(.*?)</h[1-6]>')) {
            $label = [Net.WebUtility]::HtmlDecode(($heading.Groups[1].Value -replace '<[^>]+>', ''))
            $slug = ($label.Trim().ToLowerInvariant() -replace '[^\p{L}\p{M}\p{N}_ -]', '').Replace(' ', '-')
            $stem = $slug
            $index = 0
            while (!$ids.Add($slug)) {
                $index++
                $slug = "$stem-$index"
            }
        }
        foreach ($tag in [regex]::Matches($html, '(?i)<a\s+[^>]*?(?:id|name)=["'']([^"'']+)')) {
            [void]$ids.Add($tag.Groups[1].Value)
        }
        $anchors[$doc] = $ids
    }
}
foreach ($doc in $portable + @('docs/README.md', 'docs/RELEASE.md', $legacy)) {
    if (!$pages.ContainsKey($doc)) { throw "Missing $doc" }
}
$links = 0
foreach ($doc in $pages.Keys) {
    $base = [Path]::GetDirectoryName((Join-Path $root $doc))
    foreach ($link in [regex]::Matches($pages[$doc], '(?i)<(?:a|img|source)\s+[^>]*?\b(?:href|src|srcset)\s*=\s*(?:"([^"]*)"|''([^'']*)''|([^\s>]+))')) {
        $href = [Net.WebUtility]::HtmlDecode($link.Groups[1].Value + $link.Groups[2].Value + $link.Groups[3].Value)
        if ($href -match '^(https?://|mailto:)') { continue }
        $parts = $href.Split('#', 2)
        $name = [Uri]::UnescapeDataString($parts[0].Split('?')[0])
        if ([Path]::IsPathRooted($name) -or $name.Contains(':')) { throw "Non-relative link in $doc -> $href" }
        $relative = $doc
        if ($name) {
            $path = [Path]::GetFullPath($name, $base)
            $relative = [Path]::GetRelativePath($root, $path).Replace('\','/')
            if ($relative -match '^\.\.(/|$)' -or !(Test-Path -LiteralPath $path)) { throw "Missing or outside repository in $doc -> $href" }
        }
        if (($doc -cin $portable -and $relative -cnotin $portable) -or
            ($doc -ceq $legacy -and $relative -cnotin @($licence, $legacy))) {
            throw "Offline link outside documentation set in $doc -> $href"
        }
        if ($parts[1] -and $relative.EndsWith('.md') -and !$anchors[$relative].Contains([Uri]::UnescapeDataString($parts[1]))) {
            throw "Missing anchor in $doc -> $href"
        }
        $links++
    }
}
"PASS $version, $($pages.Count) Markdown files, $links local links, portable and legacy documentation"
