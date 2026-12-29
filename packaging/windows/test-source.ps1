#requires -Version 7.0
using namespace System.IO
using namespace System.IO.Compression

$ErrorActionPreference = 'Stop'
if (-not $IsWindows) { throw 'Run the source package tests on Windows.' }

function Assert-SourceFailure([string] $Expected) {
    try {
        & $builder
    } catch {
        if ($_.Exception.Message -notlike "*$Expected*") { throw }
        "PASS rejected $Expected"
        return
    }
    throw "Expected failure for $Expected"
}

$name = "source-test-$([guid]::NewGuid().ToString('N'))"
$directory = [Path]::GetFullPath((Join-Path $PSScriptRoot "../../target/$name"))
& (Join-Path $PSScriptRoot 'source.ps1') -OutputDir $name
try {
    $zip = Get-ChildItem -LiteralPath $directory -Filter '*-source.zip' -File
    $digest = (Get-FileHash -LiteralPath $zip.FullName).Hash.ToLowerInvariant()
    if ([File]::ReadAllText("$($zip.FullName).sha256") -cne "$digest  $($zip.Name)`n") {
        throw 'Wrong SHA256 record'
    }
    $prefix = $zip.Name -creplace '-source\.zip$', ''
    $archive = [ZipFile]::OpenRead($zip.FullName)
    try {
        $previous = ''
        foreach ($entry in $archive.Entries) {
            if (!$entry.FullName.StartsWith("$prefix/", [StringComparison]::Ordinal) -or
                [StringComparer]::Ordinal.Compare($previous, $entry.FullName) -ge 0 -or
                $entry.LastWriteTime.DateTime -ne [datetime]::new(2000, 1, 1)) {
                throw "Unexpected name, order or timestamp for $($entry.FullName)"
            }
            if ($entry.FullName.StartsWith("$prefix/src/", [StringComparison]::OrdinalIgnoreCase) -or
                $entry.FullName -in "$prefix/.github/workflows/legacy-release.yml", "$prefix/packaging/windows/legacy.ps1",
                    "$prefix/packaging/windows/test-legacy.ps1", "$prefix/scripts/ci/legacy-files.psd1") {
                throw "Archived PowerShell implementation in source ZIP: $($entry.FullName)"
            }
            $previous = $entry.FullName
        }
        foreach ($path in 'Cargo.lock', 'version.json', 'docs/RELEASE.md',
            'docs/images/manager.png', '.github/workflows/build.yml', '.github/workflows/release.yml',
            'README.md', 'README.ru.md', 'docs/README.md', 'docs/legacy/README.md', 'crates/app/assets/java-manager.svg',
            'scripts/check-docs.ps1', 'scripts/test-docs.ps1', 'packaging/windows/verify.ps1',
            'packaging/windows/authenticode.ps1', 'packaging/windows/test-authenticode.ps1',
            'scripts/ci/source-files.psd1', 'scripts/ci/portable-files.psd1', 'scripts/ci/check-bundle.ps1',
            'scripts/ci/check-build-hashes.ps1', 'scripts/ci/test-build-hashes.ps1', 'scripts/ci/test-release.ps1',
            'packaging/windows/manager.rc', 'packaging/windows/resources.rs') {
            if (!$archive.GetEntry("$prefix/$path")) { throw "Missing $path" }
        }
        if (@($archive.Entries | Where-Object FullName -like "$prefix/crates/core/locales/*").Count -ne 7) {
            throw 'Expected exactly seven locales'
        }
        'PASS checksum, root, ordered entries, timestamps and required release files'
    } finally {
        $archive.Dispose()
    }
    [ZipFile]::ExtractToDirectory($zip.FullName, $directory)
    $root = Join-Path $directory $prefix
    $builder = Join-Path $root 'packaging/windows/source.ps1'
    if (Test-Path -LiteralPath (Join-Path $root '.git')) { throw 'Unexpected Git metadata' }
    & (Join-Path $root 'scripts/check-docs.ps1')
    foreach ($path in '.git/config', '.local/report', '.env', 'target/debug/test.exe', 'settings.json',
        'src/setup.bat', 'src/set-java.ps1', 'src/config.json', 'scripts/local.txt', 'scripts/local.py', 'crates/core/locales/private.json',
        'docs/private.md', 'docs/images/private.png', 'crates/app/src/draft.rs', 'src/secret.key', 'packaging/windows/private.ps1') {
        $file = Join-Path $root $path
        [void][Directory]::CreateDirectory([Path]::GetDirectoryName($file))
        [File]::WriteAllText($file, 'excluded')
    }
    $output = [Directory]::CreateDirectory((Join-Path $root 'target/candidate')).FullName
    $portable = Join-Path $output "$prefix-portable.zip"
    [File]::WriteAllText($portable, 'preserved')
    & $builder
    [Directory]::Delete((Join-Path $root '.git'), $true)
    & $builder
    $rebuilt = Join-Path $output $zip.Name
    if ((Get-FileHash -LiteralPath $rebuilt).Hash -ne $digest -or [File]::ReadAllText($portable) -cne 'preserved') {
        throw 'Source round trip changed the ZIP or portable output'
    }
    'PASS reproducible source ZIP without Git, excluded files ignored, portable preserved'

    $readme = Join-Path $root 'README.md'
    [File]::AppendAllText($readme, 'changed')
    Assert-SourceFailure 'Existing output differs'
    if ((Get-FileHash -LiteralPath $rebuilt).Hash -ne $digest) { throw 'Existing ZIP was replaced' }
    [void](New-Item -ItemType HardLink -Path (Join-Path $root 'linked.txt') -Target $readme)
    Assert-SourceFailure 'unlinked source file'
    [File]::Delete((Join-Path $root 'linked.txt'))

    $images = Join-Path $root 'docs/images'
    $moved = Join-Path $root 'images'
    [Directory]::Move($images, $moved)
    [void](New-Item -ItemType Junction -Path $images -Target $moved)
    try {
        Assert-SourceFailure 'unlinked directory'
    } finally {
        [Directory]::Delete($images)
    }
} finally {
    [Directory]::Delete($directory, $true)
}
