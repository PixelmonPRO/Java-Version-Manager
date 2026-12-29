#requires -Version 7.0
[CmdletBinding(SupportsShouldProcess)]
param([Parameter(Mandatory)][ValidateSet('Local','CI','Published')][string] $Stage)

$ErrorActionPreference = 'Stop'
$root = (Resolve-Path -LiteralPath (Join-Path $PSScriptRoot '..')).Path
$cargo = Get-Content -Raw -LiteralPath (Join-Path $root 'Cargo.toml')
if ($cargo -cnotmatch '(?m)^version\s*=\s*"(2\.\d+\.\d+(?:-rc\.\d+)?)"\s*$') {
    throw 'Expected a 2.x workspace version'
}
$version = $Matches[1]
$repo = 'PixelmonPRO/Java-Version-Manager'
$base = "https://github.com/$repo"
$shields = 'https://img.shields.io'
$release = if ($Stage -eq 'Published') {
    "  <a href=""$base/releases""><img alt=""Windows x64 · 2.x"" src=""$shields/github/v/release/${repo}?filter=v2.*&amp;label=Windows%20x64&amp;color=13836f""></a>"
} else {
    "  <a href=""CHANGELOG.md""><img alt=""Windows x64 · $version"" src=""$shields/badge/Windows_x64-$($version.Replace('-', '--'))-13836f""></a>"
}
$ci = if ($Stage -eq 'Local') {
    '  <a href=".github/workflows/ci.yml"><img alt="Windows CI" src="https://img.shields.io/badge/Windows_CI-workflow-375d82"></a>'
} else {
    "  <a href=""$base/actions/workflows/ci.yml""><img alt=""Windows CI"" src=""$base/actions/workflows/ci.yml/badge.svg?branch=main""></a>"
}

# Validate both documents before writing either one.
$changes = foreach ($name in 'README.md', 'README.ru.md') {
    $path = Join-Path $root $name
    $file = Get-Item -LiteralPath $path
    if ($file.LinkType -or $file.PSIsContainer) { throw "Expected an ordinary file at $path" }
    $text = [IO.File]::ReadAllText($path)
    foreach ($row in @(@('Windows x64 · ', $release), @('Windows CI', $ci))) {
        $pattern = '(?m)^  <a href="[^"]+"><img alt="' + [regex]::Escape($row[0]) + '[^"]*" src="[^"]+"></a>(?=\r?$)'
        if ([regex]::Matches($text, $pattern).Count -ne 1) { throw "Check the badge markup in $name" }
        $text = [regex]::Replace($text, $pattern, $row[1])
    }
    [pscustomobject]@{ Path = $path; Text = $text }
}
foreach ($item in $changes) {
    if ($PSCmdlet.ShouldProcess($item.Path, "Select $Stage badges")) {
        [IO.File]::WriteAllText($item.Path, $item.Text)
    }
}
