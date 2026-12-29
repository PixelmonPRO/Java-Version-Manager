#requires -Version 7.0
using namespace System.IO

$ErrorActionPreference = 'Stop'
$test = Join-Path $PSScriptRoot 'check-build-hashes.ps1'
$temp = [Directory]::CreateDirectory((Join-Path ([Path]::GetTempPath()) ([guid]::NewGuid()))).FullName

function Assert-Failure([string] $Reason, [scriptblock] $Run) {
    try { & $Run } catch {
        if (!$_.Exception.Message.Contains($Reason)) { throw }
        "PASS rejected $Reason"
        return
    }
    throw "Expected refusal for $Reason"
}

try {
    $win = Join-Path $temp 'Java-Version-Manager-2.0.0-windows-x64.zip'
    $src = Join-Path $temp 'Java-Version-Manager-2.0.0-source.zip'
    [File]::WriteAllText($win, 'first Windows build')
    [File]::WriteAllText($src, 'first source build')
    $expected = @{
        Version = '2.0.0'
        Directory = $temp
        WindowsHash = (Get-FileHash -LiteralPath $win).Hash.ToLowerInvariant()
        SourceHash = (Get-FileHash -LiteralPath $src).Hash
    }
    & $test @expected
    $legacy = Join-Path $temp 'java-manager.zip'
    [File]::WriteAllText($legacy, 'legacy build')
    $hash = (Get-FileHash -LiteralPath $legacy).Hash
    & $test -Directory $temp -Version '1.1.5' -LegacyHash $hash
    Assert-Failure 'Expected a stable 1.x version' { & $test -Directory $temp -Version '2.0.0' -LegacyHash $hash }
    [File]::AppendAllText($legacy, 'changed')
    Assert-Failure 'Build SHA-256 mismatch' { & $test -Directory $temp -Version '1.1.5' -LegacyHash $hash }
    Assert-Failure 'Build SHA-256 mismatch' {
        & $test -Version '2.0.0' -Directory $temp -SourceHash $expected.WindowsHash -WindowsHash $expected.SourceHash
    }
    Assert-Failure 'Expected a regular build output' {
        & $test -Version '2.0.1' -Directory $temp -SourceHash $expected.SourceHash -WindowsHash $expected.WindowsHash
    }
    foreach ($file in $win, $src) {
        $original = [File]::ReadAllBytes($file)
        [File]::WriteAllText($file, 'second build')
        $hash = (Get-FileHash -LiteralPath $file).Hash.ToLowerInvariant()
        [File]::WriteAllText("$file.sha256", "$hash  $([Path]::GetFileName($file))`n")
        Assert-Failure 'Build SHA-256 mismatch' { & $test @expected }
        [File]::WriteAllBytes($file, $original)
        [File]::Delete("$file.sha256")
    }
    [File]::Delete($src)
    Assert-Failure 'Expected a regular build output' { & $test @expected }
    [void](New-Item -ItemType HardLink -Path $src -Target $win)
    Assert-Failure 'Expected a regular build output' { & $test @expected }
    "PASS build job digests are independent of downloaded sidecars"
} finally {
    [Directory]::Delete($temp, $true)
}
