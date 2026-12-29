#requires -Version 7.0
using namespace System.IO

$ErrorActionPreference = 'Stop'
if (-not $IsWindows) { throw 'Run the portable package tests on Windows.' }

$name = 'sample.zip'
$save = Join-Path $PSScriptRoot 'save-portable.ps1'
$root = Join-Path ([Path]::GetTempPath()) ("portable-test-" + [guid]::NewGuid().ToString('N'))
[void][Directory]::CreateDirectory($root)
try {
    $sample = Join-Path $root $name
    [Compression.ZipFile]::Open($sample, 'Create').Dispose()
    $hash = (Get-FileHash -LiteralPath $sample).Hash.ToLowerInvariant()
    [File]::WriteAllText("$sample.sha256", "$hash  $name`n", [Text.Encoding]::ASCII)
    $stamp = [datetime]::new(2001, 1, 1, 0, 0, 0, [DateTimeKind]::Utc)

    foreach ($initial in 'empty', 'zip', 'checksum', 'both') {
        $output = [Directory]::CreateDirectory((Join-Path $root $initial)).FullName
        $dest = Join-Path $output $name
        if ($initial -in 'zip', 'both') { [File]::Copy($sample, $dest) }
        if ($initial -in 'checksum', 'both') { [File]::Copy("$sample.sha256", "$dest.sha256") }
        foreach ($run in 1, 2) {
            $existing = Get-ChildItem -LiteralPath $output -File
            foreach ($file in $existing) { $file.LastWriteTimeUtc = $stamp }
            $stage = [Directory]::CreateDirectory((Join-Path $output "stage$run")).FullName
            $zip = Join-Path $stage $name
            [File]::Copy($sample, $zip)

            $digest = & $save -Zip $zip -OutputDirectory $output

            if ($digest -cne $hash -or (Get-FileHash -LiteralPath $dest).Hash -ne $hash -or
                (Get-FileHash -LiteralPath "$dest.sha256").Hash -ne (Get-FileHash -LiteralPath "$sample.sha256").Hash) {
                throw "Wrong pair after $initial run $run"
            }
            foreach ($file in $existing) {
                if ([File]::GetLastWriteTimeUtc($file.FullName) -ne $stamp) { throw "Replaced $file" }
            }
            "PASS $initial run $run, both hashes verified, existing files preserved"
        }
    }

    foreach ($case in 'foreign', 'foreign-with-peer', 'directory', 'hardlink', 'junction') {
        foreach ($suffix in '', '.sha256') {
            $output = [Directory]::CreateDirectory((Join-Path $root "$case$suffix")).FullName
            $dest = Join-Path $output $name
            $blocked = "$dest$suffix"
            $peer = if ($suffix) { $dest } else { "$dest.sha256" }
            $stage = [Directory]::CreateDirectory((Join-Path $output 'stage')).FullName
            $zip = Join-Path $stage $name
            [File]::Copy($sample, $zip)
            switch ($case) {
                'foreign' { [File]::WriteAllText($blocked, 'foreign') }
                'foreign-with-peer' {
                    [File]::WriteAllText($blocked, 'foreign')
                    [File]::Copy((Join-Path $root ([Path]::GetFileName($peer))), $peer)
                }
                'directory' { [void][Directory]::CreateDirectory($blocked) }
                'hardlink' { New-Item -ItemType HardLink -Path $blocked -Target "$sample$suffix" | Out-Null }
                'junction' { New-Item -ItemType Junction -Path $blocked -Target $stage | Out-Null }
            }
            $before = Get-Item -LiteralPath $blocked
            $peerHash = if ([File]::Exists($peer)) { (Get-FileHash -LiteralPath $peer).Hash }

            try {
                & $save -Zip $zip -OutputDirectory $output
                throw "Accepted $case at $blocked"
            } catch [IOException] {
                if (!$_.Exception.Message.Contains($blocked)) { throw }
            }

            $after = Get-Item -LiteralPath $blocked
            if ($after.LinkType -ne $before.LinkType -or $after.PSIsContainer -ne $before.PSIsContainer -or
                ($case -like 'foreign*' -and [File]::ReadAllText($blocked) -cne 'foreign')) {
                throw "Changed $blocked"
            }
            if ($peerHash) {
                if ((Get-FileHash -LiteralPath $peer).Hash -ne $peerHash) { throw "Changed $peer" }
            } elseif (Test-Path -LiteralPath $peer) { throw "Unexpected file at $peer" }
            "PASS $case at $name$suffix, refused and preserved both paths"
        }
    }
} finally {
    if ([Path]::GetDirectoryName([Path]::GetFullPath($root)) -eq [Path]::GetFullPath([Path]::GetTempPath()).TrimEnd('\')) {
        Remove-Item -LiteralPath $root -Recurse -Force
    }
}
