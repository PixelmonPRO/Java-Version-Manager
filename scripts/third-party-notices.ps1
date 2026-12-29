#requires -Version 7.0
[CmdletBinding()]
param([Parameter(Mandatory)][string] $Output)

$ErrorActionPreference = 'Stop'
$Output = $ExecutionContext.SessionState.Path.GetUnresolvedProviderPathFromPSPath($Output)
$target = 'x86_64-pc-windows-msvc'
$temp = [IO.Path]::GetTempFileName()
Push-Location -LiteralPath (Join-Path $PSScriptRoot '..')
try {
    & "$PSScriptRoot/check-dependencies.ps1"
    $version = cargo about --version
    if ($LASTEXITCODE -ne 0 -or $version -ne 'cargo-about 0.9.3') {
        throw 'Install cargo-about with cargo install --locked --version 0.9.3 --features cli cargo-about'
    }
    cargo about generate --workspace --frozen --fail --config about.toml --output-file $temp about.hbs
    if ($LASTEXITCODE -ne 0) { throw 'Failed to generate Rust licence notices.' }
    $rust = [IO.File]::ReadAllText($temp).Replace("`r`n", "`n").TrimEnd()
    if (!$rust.Contains('Permission is hereby granted') -or !$rust.Contains('END OF TERMS AND CONDITIONS')) {
        throw 'Missing MIT or Apache licence text.'
    }
    $rust = $rust -replace '(?m)^Copyright \(c\) <year> <(?:owner|copyright holders)>\.? *$', 'See additional licence and copyright notices below.'
    $meta = cargo metadata --frozen --format-version 1 --filter-platform $target | ConvertFrom-Json
    if ($LASTEXITCODE -ne 0) { throw 'Cannot read locked Cargo metadata.' }
    # Metadata also includes inactive optional dependencies. Check the actual build graph.
    $tree = cargo tree --frozen --workspace --target $target --edges normal,build --prefix none --format '{p}'
    if ($LASTEXITCODE -ne 0 -or !$tree) { throw 'Cannot read the Windows dependency tree.' }
    $members = $meta.packages | Where-Object { $_.id -in $meta.workspace_members } | ForEach-Object { "$($_.name) $($_.version)" }
    $dependencies = $tree | Where-Object { $_ } | ForEach-Object {
        if ($_ -notmatch '^([\w-]+) v(\S+)') { throw "Unexpected cargo tree entry: $_" }
        "$($Matches[1]) $($Matches[2])"
    } | Sort-Object -Unique
    $listed = [regex]::Matches($rust, '(?m)^  ([\w-]+ \S+)  \S+') | ForEach-Object { $_.Groups[1].Value }
    foreach ($dependency in $dependencies) {
        if ($dependency -notin $members -and $dependency -notin $listed) {
            throw "Missing third-party notice for $dependency"
        }
    }

    function Get-CrateFile([string] $Name, [string] $File) {
        $packages = @($meta.packages | Where-Object { $_.name -eq $Name -and "$($_.name) $($_.version)" -in $dependencies })
        if ($packages.Count -ne 1) { throw "Review notices for $Name after dependency changes." }
        $path = Join-Path (Split-Path $packages[0].manifest_path) $File
        $text = Get-Content -LiteralPath $path -Raw -Encoding utf8
        if ([string]::IsNullOrWhiteSpace($text)) { throw "Empty notice for $Name in $File" }
        return $text.TrimEnd()
    }

    $assets = $meta.packages | Where-Object name -eq 'gpui-kit-assets'
    $lucide = (Get-CrateFile gpui-kit-assets lucide.json | ConvertFrom-Json).version
    $icons = Get-CrateFile gpui-kit-assets LICENSE-LUCIDE
    if (!$lucide -or $icons -notmatch 'Lucide Icons and Contributors' -or $icons -notmatch 'Feather project' -or
        $icons -notmatch 'Cole Bemis' -or !$icons.EndsWith('SOFTWARE.')) { throw 'Incomplete Lucide or Feather notice.' }

    # cargo-about falls back to SPDX templates for some multi-part and missing files.
    $qr = [regex]::Match((Get-CrateFile qrcodegen src/lib.rs), '(?s)^/\*.*?\*/').Value
    if (!$qr.Contains('Copyright (c) Project Nayuki') -or !$qr.Contains('Permission is hereby granted')) {
        throw 'Missing qrcodegen source licence.'
    }
    if ('taffy 0.15.1' -notin $dependencies -or 'seahash 4.1.0' -notin $dependencies) {
        throw 'Review upstream Taffy and SeaHash attributions after dependency changes.'
    }
    $java = [IO.File]::ReadAllText((Join-Path $PWD 'JAVA-DISTRIBUTIONS.txt')).TrimEnd()
    if (!$java.Contains('Java is a registered trademark of Oracle') -or !$java.Contains('правообладателям')) {
        throw 'Incomplete Java distribution notice.'
    }
    $notices = @(
        'Java Version Manager - third-party notices'
        'For the application itself see LICENSE, NOTICE and ADDITIONAL-TERMS.txt.'
        ''
        $java
        ''
        $rust
        ''
        "Lucide icons $lucide (gpui-kit-assets $($assets.version)) - ISC AND MIT - https://lucide.dev/license"
        $icons
        ''
        'Additional licence and copyright notices'
        'exr'
        (Get-CrateFile exr LICENSE.md)
        'sha1_smol'
        (Get-CrateFile sha1_smol LICENSE)
        (Get-CrateFile sha1_smol AUTHORS)
        'libm'
        (Get-CrateFile libm LICENSE.txt)
        'granit-parser'
        (Get-CrateFile granit-parser LICENSE)
        (Get-CrateFile granit-parser .licenses/ChenYuheng-Apache)
        (Get-CrateFile granit-parser .licenses/Ethiraric-Apache)
        'qrcodegen'
        $qr
        'rust-i18n-macro and rust-i18n-support'
        (Get-CrateFile rust-i18n LICENSE)
        'seahash - MIT - authors listed in Cargo.toml: ticki and Tom Almeida'
        'taffy - MIT - https://github.com/DioxusLabs/taffy/blob/0064bd54cbe38bf1d8bcd6ec6ab0704d45fb048a/LICENSE'
        'Copyright (c) 2018 Visly Inc.'
        'Copyright (c) 2026 Taffy Authors'
        ''
    )
    [void][IO.Directory]::CreateDirectory([IO.Path]::GetDirectoryName($Output))
    [IO.File]::WriteAllText($Output, ($notices -join "`n").Replace("`r`n", "`n"))
    Get-Item -LiteralPath $Output | Select-Object FullName, Length
} finally {
    Remove-Item -LiteralPath $temp -Force
    Pop-Location
}
