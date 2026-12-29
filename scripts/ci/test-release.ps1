#requires -Version 7.4
using namespace System.IO
using namespace System.IO.Compression

param([string] $AssetDirectory, [string] $InstallerDirectory)

$ErrorActionPreference = 'Stop'
$check = Join-Path $PSScriptRoot 'check-release.ps1'
$temp = [Directory]::CreateDirectory((Join-Path ([Path]::GetTempPath()) ([guid]::NewGuid()))).FullName
$previous = @{}
foreach ($key in 'GITHUB_REF', 'GITHUB_REF_NAME', 'GITHUB_REPOSITORY', 'GITHUB_SHA', 'JVM_WINDOWS_SHA256', 'JVM_SOURCE_SHA256', 'JVM_LEGACY_SHA256', 'JVM_SETUP_SHA256') {
    $previous[$key] = [Environment]::GetEnvironmentVariable($key)
}

function Assert-Rejected([string] $Message, [scriptblock] $Run) {
    try { & $Run } catch {
        if (!$_.Exception.Message.Contains($Message)) { throw }
        "PASS rejected $env:GITHUB_REF ($Message)"
        return
    }
    throw "Expected rejection: $Message"
}

function Set-Checksum([string] $Path) {
    $hash = (Get-FileHash -LiteralPath $Path).Hash.ToLowerInvariant()
    [File]::WriteAllText("$Path.sha256", "$hash  $([Path]::GetFileName($Path))`n")
    if ($Path.EndsWith('java-manager.zip')) { $env:JVM_LEGACY_SHA256 = $hash }
    if ($Path.EndsWith('-source.zip')) { $env:JVM_SOURCE_SHA256 = $hash }
    if ($Path.EndsWith('-windows-x64.zip')) { $env:JVM_WINDOWS_SHA256 = $hash }
}

function Assert-LocalFailure([string] $Message) {
    $before = $requests.Count
    Assert-Rejected $Message $run
    if ($requests.Count -ne $before) { throw 'GitHub called before local checks passed' }
    "PASS no GitHub calls on rejection ($Message)"
}

function Assert-ChangedEntry([string] $Zip, [string] $Name, [string] $Content, [string] $Message, [switch] $Duplicate) {
    "Testing $Zip entry $Name (duplicate=$Duplicate) with recomputed SHA-256"
    $copy = Join-Path $assets $Zip
    $archive = [ZipFile]::Open($copy, 'Update')
    try {
        $entry = $archive.GetEntry($Name)
        if ($entry -and !$Duplicate) { $entry.Delete() }
        $stream = $archive.CreateEntry($Name).Open()
        try { $stream.Write([Text.Encoding]::UTF8.GetBytes($Content)) } finally { $stream.Dispose() }
    } finally {
        $archive.Dispose()
    }
    Set-Checksum $copy
    Assert-LocalFailure $Message
    Copy-Item -LiteralPath (Join-Path $original $Zip) -Destination $copy -Force
    Set-Checksum $copy
}

# Only this local callback receives release arguments.
$requests = [Collections.Generic.List[object]]::new()
$mock = {
    $requests.Add($args)
    if ($args[0] -eq 'api') {
        if ($args -contains '--paginate') {
            if ($scenario -eq 'duplicate') { return $env:GITHUB_REF_NAME }
            return 'v0.0.1'
        }
        if ($scenario -eq 'deleted') { throw 'Missing tag' }
        if ($scenario -eq 'moved') { return 'another-commit' }
        if ($scenario -eq 'failed') {
            & (Join-Path $PSHOME 'pwsh.exe') -NoProfile -NonInteractive -Command 'Write-Output test-commit; exit 7'
            return
        }
        return $env:GITHUB_SHA
    }
    $calls.Add($args)
}

if ($AssetDirectory) { $AssetDirectory = (Get-Item -LiteralPath $AssetDirectory).FullName }
if ($InstallerDirectory) { $InstallerDirectory = (Get-Item -LiteralPath $InstallerDirectory).FullName }
Push-Location (Join-Path $PSScriptRoot '../..')
try {
    $legacyOutput = "legacy-release-$([guid]::NewGuid().ToString('N'))"
    $legacyDirectory = Join-Path $PWD "target/$legacyOutput"
    & ./packaging/windows/legacy.ps1 -OutputDir $legacyOutput
    $env:GITHUB_REPOSITORY = 'local/example'
    $env:GITHUB_SHA = 'test-commit'
    $legacy = (Get-Content version.json -Raw | ConvertFrom-Json).latestVersion
    $meta = cargo metadata --locked --offline --no-deps --format-version 1 | ConvertFrom-Json
    if ($LASTEXITCODE -or !$meta.packages) { throw 'Missing workspace metadata' }
    $current = $meta.packages[0].version
    foreach ($major in '1', '2') {
        if ($major -eq '1') {
            $version = $legacy
            $names = @('java-manager.zip')
        } else {
            $version = $current -creplace '-rc\.[1-9][0-9]*$', ''
            $names = @("Java-Version-Manager-$version-windows-x64.zip", "Java-Version-Manager-$version-source.zip")
        }
        $tag = "v$version"
        $env:GITHUB_REF_NAME = $tag
        $env:GITHUB_REF = "refs/heads/$tag"
        Assert-Rejected 'Expected a stable' { & $check -Major $major }
        $candidate = $major -eq '2' -and $current -cne $version
        $env:GITHUB_REF_NAME = if ($candidate) { "v$current" } else { "$tag-rc.1" }
        $env:GITHUB_REF = "refs/tags/$env:GITHUB_REF_NAME"
        Assert-Rejected 'Expected a stable' { & $check -Major $major -AssetDirectory $temp -GitHub $mock }
        Assert-Rejected 'Expected a stable' { & $check -Major $major }
        $env:GITHUB_REF_NAME = $tag
        $env:GITHUB_REF = "refs/tags/$tag"
        Assert-Rejected 'does not match' { & $check -Major (3 - [int]$major) }
        $env:GITHUB_REF_NAME = "v$major.99999.99999"
        Assert-Rejected 'does not match' { & $check -Major $major }
        $env:GITHUB_REF = "refs/tags/$env:GITHUB_REF_NAME"
        Assert-Rejected 'Tag differs' { & $check -Major $major }
        $env:GITHUB_REF_NAME = $tag
        $env:GITHUB_REF = "refs/tags/$tag"
        if ($candidate) {
            Assert-Rejected 'Tag differs' { & $check -Major $major }
        } else {
            & $check -Major $major
        }

        $assets = [Directory]::CreateDirectory((Join-Path $temp $major)).FullName
        $original = if ($major -eq '1') { $legacyDirectory } else { $AssetDirectory }
        $expected = foreach ($name in $names) {
            $path = Join-Path $assets $name
            if ($original) {
                Copy-Item -LiteralPath (Join-Path $original $name) -Destination $path
            } else {
                $archive = [ZipFile]::Open($path, 'Create')
                try { [void]$archive.CreateEntry('../extra.txt') } finally { $archive.Dispose() }
            }
            Set-Checksum $path
            $path
            "$path.sha256"
        }
        $calls = [Collections.Generic.List[object]]::new()
        $run = { & $check -Major $major -AssetDirectory $assets -GitHub $mock }
        $scenario = 'ok'
        if ($major -eq '2' -and $InstallerDirectory -and !$candidate) {
            $setup = (Get-Item -LiteralPath (Join-Path $InstallerDirectory "Java-Version-Manager-$version-setup-x64.exe")).FullName
            $expected += @($setup, "$setup.sha256")
            $run = { & $check -Major 2 -AssetDirectory $assets -InstallerDirectory $InstallerDirectory -GitHub $mock }
            $env:JVM_SETUP_SHA256 = '0' * 64
            Assert-LocalFailure 'Installer build SHA-256 mismatch'
            $env:JVM_SETUP_SHA256 = (Get-FileHash -LiteralPath $setup).Hash
        }
        if ($major -eq '1') {
            Assert-ChangedEntry $names[0] '../extra.txt' 'extra' 'Unexpected or duplicate entry'
            Assert-ChangedEntry $names[0] 'LICENSE' 'changed' 'Legacy content mismatch'
            [File]::AppendAllText("$path.sha256", "`n")
            Assert-LocalFailure 'Checksum mismatch'
            Set-Checksum $path
        } else {
            Push-Location $temp
            try {
                $notes = [Directory]::CreateDirectory("$temp/docs/releases").FullName
                Assert-LocalFailure 'invalid release notes'
                foreach ($body in ' ', "# Java Version Manager 2.0.999 · Windows x64`nNotes") {
                    [File]::WriteAllText("$notes/$version.md", $body)
                    Assert-LocalFailure 'invalid release notes'
                }
            } finally { Pop-Location }
            if ($candidate) { continue }

            $extra = Join-Path $assets 'extra'
            [File]::WriteAllText($extra, 'extra')
            Assert-LocalFailure 'Expected only release ZIP'
            [File]::Delete($extra)
            [File]::Delete("$path.sha256")
            Assert-LocalFailure 'Expected only release ZIP'
            Set-Checksum $path
            [File]::AppendAllText("$path.sha256", "`n")
            Assert-LocalFailure 'Checksum mismatch'
            Set-Checksum $path
            $env:JVM_SOURCE_SHA256 = '0' * 64
            Assert-LocalFailure 'Build SHA-256 mismatch'
            Set-Checksum $path
            if (!$original) {
                Assert-LocalFailure 'Unexpected or duplicate entry'
                continue
            }

            $prefix = "Java-Version-Manager-$version"
            Assert-ChangedEntry $names[1] "$prefix/../extra.txt" 'extra' 'Unexpected or duplicate entry'
            Assert-ChangedEntry $names[1] "$prefix/README.md" 'copy' 'Unexpected or duplicate entry' -Duplicate
            foreach ($file in 'README.md', 'scripts/ci/source-files.psd1', 'scripts/ci/portable-files.psd1',
                             'docs/RELEASE.md', 'scripts/check-docs.ps1', 'scripts/ci/check-bundle.ps1',
                             'scripts/ci/test-release.ps1', 'scripts/test-docs.ps1') {
                Assert-ChangedEntry $names[1] "$prefix/$file" 'changed' 'Source checkout mismatch'
            }
            Assert-ChangedEntry $names[1] "$prefix/Cargo.toml" "[workspace.package]`nversion = `"2.0.999`"" 'Wrong source workspace version'
            Assert-ChangedEntry $names[0] 'START-RU.txt' "changed $($names[0])" 'Bundle content mismatch'
            foreach ($exe in 'java-manager.exe', 'set-java.exe') {
                Assert-ChangedEntry $names[0] $exe 'fixture' 'Incorrect version information'
            }
        }
        & $run
        $call = $calls[0]
        if ($calls.Count -ne 1 -or ($call[0..2] -join ' ') -cne "release create $tag" -or
            $call -cnotcontains '--verify-tag' -or
            (Compare-Object $expected @($call -cmatch '\.(zip|exe)(\.sha256)?$') -CaseSensitive)) { throw 'Wrong release arguments' }
        if ($major -eq '2') {
            if ($call -cnotcontains '--draft' -or $call -cnotcontains '--latest=false' -or
                $call -cnotcontains '--notes-file' -or $call -cnotcontains "docs/releases/$version.md") {
                throw 'Expected a draft with versioned notes'
            }
        } elseif ($call -contains '--draft' -or $call -cnotcontains '--latest') { throw 'Expected stable release' }
        "PASS mock $($call -join ' ')"
        $scenario = 'duplicate'
        Assert-Rejected 'already exists' $run
        $scenario = 'moved'
        Assert-Rejected 'Tag moved' $run
        $scenario = 'deleted'
        Assert-Rejected 'Missing tag' $run
        $scenario = 'failed'
        $previousExitCode = $LASTEXITCODE
        try {
            & $run
            throw 'Accepted a failed native command'
        } catch [System.Management.Automation.NativeCommandExitException] {
            if ($_.Exception.ExitCode -ne 7) { throw }
            # Actions exits with LASTEXITCODE even when the expected exception was caught.
            $global:LASTEXITCODE = $previousExitCode
            "PASS rejected native command with matching tag and exit code 7"
        }
        [File]::AppendAllText($path, 'changed')
        Assert-LocalFailure 'Build SHA-256 mismatch'
        if ($calls.Count -ne 1) { throw 'Unexpected release attempt' }
    }
} finally {
    Pop-Location
    foreach ($key in $previous.Keys) { [Environment]::SetEnvironmentVariable($key, $previous[$key]) }
    [Directory]::Delete($temp, $true)
    if ([Directory]::Exists($legacyDirectory)) { [Directory]::Delete($legacyDirectory, $true) }
}
