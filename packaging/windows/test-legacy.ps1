#requires -Version 7.0
using namespace System.IO
using namespace System.IO.Compression

$ErrorActionPreference = 'Stop'
$root = [Path]::GetFullPath((Join-Path $PSScriptRoot '../..'))
$fixture = Join-Path $root "target/legacy-test-$([guid]::NewGuid().ToString('N'))"
$files = @('src/config.json', 'src/lang/en-US.json', 'src/lang/ru-RU.json', 'src/set-java.bat',
    'src/set-java.ps1', 'src/setup.bat')
$guide = 'docs/legacy/README.md'
$licence = 'LICENSES/CC-BY-NC-4.0.txt'
$builder = Join-Path $fixture 'packaging/windows/legacy.ps1'

function Assert-LegacyFailure([string] $Expected) {
    try { & $builder } catch {
        if (!$_.Exception.Message.Contains($Expected)) { throw }
        "PASS rejected $Expected"
        return
    }
    throw "Expected failure for $Expected"
}

try {
    foreach ($path in $files + @($guide, $licence, 'scripts/ci/legacy-files.psd1',
        'packaging/windows/legacy.ps1', 'packaging/windows/save-portable.ps1')) {
        $destination = Join-Path $fixture $path
        [void][Directory]::CreateDirectory([Path]::GetDirectoryName($destination))
        [File]::Copy((Join-Path $root $path), $destination)
    }
    [File]::WriteAllText((Join-Path $fixture 'src/private.txt'), 'excluded')
    & $builder
    $zip = Join-Path $fixture 'target/legacy/java-manager.zip'
    $digest = (Get-FileHash -LiteralPath $zip).Hash.ToLowerInvariant()
    if ([File]::ReadAllText("$zip.sha256") -cne "$digest  java-manager.zip`n") { throw 'Wrong legacy SHA256 record' }
    $archive = [ZipFile]::OpenRead($zip)
    try {
        if (Compare-Object ($files + @('README.md', 'LICENSE', 'setup.bat')) $archive.Entries.FullName -CaseSensitive) {
            throw 'Unexpected legacy ZIP contents'
        }
    } finally { $archive.Dispose() }
    $unpacked = Join-Path $fixture 'unpacked'
    [ZipFile]::ExtractToDirectory($zip, $unpacked)
    foreach ($name in $files + @('setup.bat', 'LICENSE')) {
        $path = switch ($name) {
            'setup.bat' { 'src/setup.bat' }
            'LICENSE' { $licence }
            default { $name }
        }
        if ((Get-FileHash -LiteralPath (Join-Path $unpacked $name)).Hash -cne
            (Get-FileHash -LiteralPath (Join-Path $root $path)).Hash) { throw "Changed $path" }
    }
    $readme = Join-Path $fixture $guide
    $expected = [File]::ReadAllText($readme).Replace("(../../$licence)", '(LICENSE)')
    if (!$expected.Contains('(LICENSE)') -or [File]::ReadAllText((Join-Path $unpacked 'README.md')) -cne $expected) {
        throw 'Wrong legacy README'
    }
    & $builder -OutputDir legacy
    'PASS isolated legacy ZIP, repeat build, SHA256, licence, standalone README and exact file list'
    [File]::AppendAllText($readme, '[missing](../README.md)')
    Assert-LegacyFailure 'Unresolved link in legacy ZIP'
    [File]::WriteAllText($readme, 'missing')
    Assert-LegacyFailure 'Missing legacy licence link'
    [File]::Copy((Join-Path $root $guide), $readme, $true)
    [File]::AppendAllText($readme, 'changed')
    Assert-LegacyFailure 'Existing output differs'
    if ((Get-FileHash -LiteralPath $zip).Hash -ne $digest) { throw 'Existing legacy ZIP was replaced' }
} finally {
    if ([Directory]::Exists($fixture)) { [Directory]::Delete($fixture, $true) }
}
