#requires -Version 7.0
using namespace System.IO

$ErrorActionPreference = 'Stop'
$root = [Path]::GetFullPath((Join-Path $PSScriptRoot '..'))
$fixture = Join-Path $root "target/docs-test-$([guid]::NewGuid().ToString('N'))"
$checker = Join-Path $fixture 'scripts/check-docs.ps1'

function Set-TestFile([string] $Path, [string] $Value) {
    $file = Join-Path $fixture $Path
    [void][Directory]::CreateDirectory([Path]::GetDirectoryName($file))
    [File]::WriteAllText($file, $Value)
}

function Assert-DocsFailure([string] $Path, [string] $Value, [string] $Expected) {
    $original = [File]::ReadAllText((Join-Path $fixture $Path))
    Set-TestFile $Path $Value
    try { & $checker } catch {
        if (!$_.Exception.Message.Contains($Expected)) { throw }
        "PASS rejected $Path ($Expected)"
        return
    } finally { Set-TestFile $Path $original }
    throw "Expected failure for $Path ($Expected)"
}

try {
    Set-TestFile 'scripts/check-docs.ps1' ([File]::ReadAllText((Join-Path $PSScriptRoot 'check-docs.ps1')))
    Set-TestFile 'Cargo.toml' "[workspace.package]`nversion = `"2.0.0`""
    foreach ($path in 'README.md', 'README.ru.md', 'CHANGELOG.md', 'packaging/windows/START-RU.txt',
        'packaging/windows/START-EN.txt', 'docs/SETTINGS.md', 'docs/IDE.md', 'docs/ACTIVATION.md',
        'docs/PACKAGES.md', 'docs/RUST-MIGRATION.md', 'docs/UPDATES.md', 'docs/RELEASE.md') {
        Set-TestFile $path '# 2.0.0'
    }
    Set-TestFile 'version.json' '{"latestVersion":"1.1.5","downloadUrl":"https://github.com/PixelmonPRO/Java-Version-Manager/releases/download/v1.1.5/java-manager.zip"}'
    Set-TestFile 'docs/legacy/README.md' '[CC BY-NC 4.0](../../LICENSES/CC-BY-NC-4.0.txt)'
    Set-TestFile 'LICENSES/CC-BY-NC-4.0.txt' 'test'
    Set-TestFile 'docs/guides/example.md' '# Язык окна'
    $heading = "# Java Version Manager 2.0.0 · Windows x64`n`n"
    $example = @'
Authenticode
& {
$zip = 'Java-Version-Manager-2.0.0-windows-x64.zip'
"SHA-256 OK  $zip"
}
'@
    Set-TestFile 'docs/guides/getting-started.md' $example
    Set-TestFile 'packaging/windows/START-RU.txt' $example
    Set-TestFile 'packaging/windows/START-EN.txt' $example
    Set-TestFile 'docs/releases/2.0.0.md' $example
    Set-TestFile 'docs/README.md' ($heading + '[Settings](guides/example.md#язык-окна) <img src="images/test.png">')
    Set-TestFile 'docs/images/test.png' 'test'
    Set-TestFile 'crates/app/assets/README.md' '`[example](missing)`'
    Set-TestFile 'target/tmp/README.md' '[ignored](missing)'
    & $checker
    Assert-DocsFailure 'docs/README.md' "# Java Version Manager 2.0.0-rc.1`n`n2.0.0" 'Version 2.0.0 missing in docs/README.md heading'
    Assert-DocsFailure 'docs/guides/getting-started.md' ("For 2.0.0`n" + $example.Replace('2.0.0', '2.0.0-rc.1')) 'Expected Java-Version-Manager-2.0.0-windows-x64.zip'
    Assert-DocsFailure 'packaging/windows/START-RU.txt' ($example.Replace('Authenticode','')) 'Missing signing information'
    Assert-DocsFailure 'packaging/windows/START-EN.txt' ($example.Replace('SHA-256 OK', 'OK')) 'Checksum example differs'
    Assert-DocsFailure 'docs/releases/2.0.0.md' ($example.Replace('SHA-256 OK', 'No verification')) 'Checksum example differs'
    Assert-DocsFailure 'docs/guides/getting-started.md' ($example.Replace('"SHA-256 OK', "(`n`"SHA-256 OK")) 'Invalid PowerShell example'
    Assert-DocsFailure 'docs/README.md' ($heading + '<img src="absent.png">') 'absent.png'
    Assert-DocsFailure 'docs/guides/example.md' "# Язык окна`n`n![example](missing.png)" 'missing.png'
    Assert-DocsFailure 'docs/README.md' ($heading + '[example](guides/example.md#missing)') 'Missing anchor'
    Assert-DocsFailure 'docs/IDE.md' '[repo](../README.md)' 'Offline link'
    Assert-DocsFailure 'version.json' '{"latestVersion":"2.0.0","downloadUrl":"https://github.com/PixelmonPRO/Java-Version-Manager/releases/download/v1.1.5/java-manager.zip"}' 'Expected version.json'
    Assert-DocsFailure 'version.json' '{"latestVersion":"1.1.5","downloadUrl":"https://github.com/PixelmonPRO/Java-Version-Manager/releases/latest/download/java-manager.zip"}' 'Expected version.json'
    Assert-DocsFailure 'docs/legacy/README.md' '[repo](../../README.md)' 'Missing legacy licence link'
    foreach ($path in 'README.md', 'README.ru.md', 'packaging/windows/START-RU.txt', 'packaging/windows/START-EN.txt') {
        Assert-DocsFailure $path '12.0.0' 'Version 2.0.0 missing'
    }
    foreach ($path in 'Cargo.toml', 'README.md', 'README.ru.md', 'CHANGELOG.md', 'packaging/windows/START-RU.txt',
        'packaging/windows/START-EN.txt', 'docs/README.md', 'docs/guides/getting-started.md') {
        $text = [File]::ReadAllText((Join-Path $fixture $path))
        Set-TestFile $path ($text.Replace('2.0.0', '2.0.0-rc.2'))
    }
    & $checker
    Assert-DocsFailure 'docs/README.md' $heading 'Version 2.0.0-rc.2 missing in docs/README.md heading'
    Assert-DocsFailure 'docs/guides/getting-started.md' $example 'Expected Java-Version-Manager-2.0.0-rc.2-windows-x64.zip'
} finally {
    if ([Directory]::Exists($fixture)) { [Directory]::Delete($fixture, $true) }
}
