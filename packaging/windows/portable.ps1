#requires -Version 7.4
using namespace System.IO
using namespace System.IO.Compression

[CmdletBinding()]
param(
    # Compatibility switch. Cargo checks freshness and rebuilds stale targets in both modes.
    [switch] $SkipBuild,
    [ValidatePattern('\A[0-9a-fA-F]{40}\z')][string] $CertificateThumbprint,
    # A single directory name under target.
    [ValidatePattern('^[a-zA-Z0-9_-]+$')]
    [string] $OutputDir = 'portable'
)

$ErrorActionPreference = 'Stop'
if (-not $IsWindows) { throw 'Run this script on Windows.' }
$signing = @{}
if ($PSBoundParameters.ContainsKey('CertificateThumbprint')) {
    $signing.CertificateThumbprint = $CertificateThumbprint
    & "$PSScriptRoot/authenticode.ps1" -CheckCertificate @signing
}

function Test-EmbeddedLocalPath([byte[]] $Bytes, [string[]] $Prefixes) {
    foreach ($encoding in [Text.Encoding]::UTF8, [Text.Encoding]::Unicode) {
        # UTF-16LE strings in a binary can begin on either byte alignment.
        $alignments = $encoding.GetByteCount('A')
        for ($offset = 0; $offset -lt $alignments -and $offset -lt $Bytes.Length; $offset++) {
            $content = $encoding.GetString($Bytes, $offset, $Bytes.Length - $offset).Replace('\','/')
            foreach ($prefix in $Prefixes) {
                if ($prefix -and $content.Contains($prefix.Replace('\','/'), [StringComparison]::OrdinalIgnoreCase)) {
                    return $true
                }
            }
        }
    }
    return $false
}

function Test-ReleaseExecutable([string] $Path) {
    $reader = [BinaryReader]::new([File]::OpenRead($Path))
    try {
        if ($reader.ReadUInt16() -ne 0x5A4D) { throw "Missing MZ header in $Path" }
        $reader.BaseStream.Position = 0x3C
        $reader.BaseStream.Position = $reader.ReadUInt32()
        if ($reader.ReadUInt32() -ne 0x4550 -or $reader.ReadUInt16() -ne 0x8664) {
            throw "Expected a Windows x64 executable in $Path"
        }
    } finally {
        $reader.Dispose()
    }
}

Push-Location -LiteralPath (Join-Path $PSScriptRoot '../..')
try {
    $compiler = rustc -vV
    if ($LASTEXITCODE -ne 0 -or 'host: x86_64-pc-windows-msvc' -cnotin $compiler) {
        throw 'The licence graph requires a native x86_64-pc-windows-msvc Rust toolchain.'
    }
    $metadata = cargo metadata --locked --offline --format-version 1 --no-deps | ConvertFrom-Json
    if ($LASTEXITCODE -ne 0) { throw 'Cannot read locked Cargo metadata.' }
    $packages = @($metadata.packages | Where-Object { $_.name -in 'set-java', 'java-manager' })
    $version = $packages[0].version
    if ($packages.Count -ne 2 -or !$version -or $version -cne $packages[1].version) {
        throw 'Expected matching set-java and java-manager versions.'
    }
    $target = Join-Path $PWD 'target'
    if ($metadata.target_directory -ne $target) { throw 'Use the workspace target directory.' }
    $output = Join-Path $target $OutputDir
    $release = Join-Path $target 'release'
    foreach ($dir in $target, $release, $output) {
        if ((Test-Path -LiteralPath $dir) -and
            ((Get-Item -Force -LiteralPath $dir).Attributes -band [FileAttributes]::ReparsePoint)) {
            throw "Refusing linked output directory $dir"
        }
    }

    if ($SkipBuild) {
        Write-Output '-SkipBuild: Cargo will reuse current release artifacts and rebuild stale targets.'
    }
    $flags = @("--remap-path-prefix=$env:USERPROFILE=/user", "--remap-path-prefix=$($env:USERPROFILE.Replace('\','/'))=/user",
               "--remap-path-prefix=$PWD=/workspace", "--remap-path-prefix=$($PWD.Path.Replace('\','/'))=/workspace")
    if ($env:CARGO_HOME) {
        $flags += @("--remap-path-prefix=$env:CARGO_HOME=/cargo", "--remap-path-prefix=$($env:CARGO_HOME.Replace('\','/'))=/cargo")
    }
    $previousFlags = $env:CARGO_ENCODED_RUSTFLAGS
    $previousCl = $env:CL
    try {
        $env:CARGO_ENCODED_RUSTFLAGS = $flags -join [char]31
        $cargoRoot = if ($env:CARGO_HOME) { $env:CARGO_HOME } else { Join-Path $env:USERPROFILE '.cargo' }
        $cargoRoot = [Path]::GetFullPath($cargoRoot).TrimEnd('\')
        $env:CL = "$previousCl /experimental:deterministic `"/pathmap:$cargoRoot=/cargo`" `"/pathmap:$PWD=/workspace`""
        $messages = cargo build --locked --workspace --release --message-format=json-render-diagnostics
        if ($LASTEXITCODE -ne 0) { throw 'Release build failed.' }
        # A configured build.target can leave stale files in the native release directory.
        $artifacts = $messages | ForEach-Object { $_ | ConvertFrom-Json } |
            Where-Object { $_.reason -eq 'compiler-artifact' -and $_.executable }
        foreach ($package in $packages) {
            $expected = Join-Path $release "$($package.name).exe"
            $built = @($artifacts | Where-Object { $_.package_id -ceq $package.id -and $_.target.name -ceq $package.name })
            if ($built.Count -ne 1 -or $built[0].executable -ne $expected) {
                throw "Expected Cargo to produce $expected. Check build.target and CARGO_BUILD_TARGET."
            }
        }
    } finally {
        $env:CARGO_ENCODED_RUSTFLAGS = $previousFlags
        $env:CL = $previousCl
    }

    $files = Import-PowerShellDataFile -LiteralPath (Join-Path $PWD 'scripts/ci/portable-files.psd1')
    $name = "Java-Version-Manager-$version-windows-x64.zip"
    foreach ($guide in 'START-EN.txt', 'START-RU.txt') {
        $text = [File]::ReadAllText((Join-Path $PWD $files[$guide]))
        if (!$text.Contains($name)) { throw "Check the version and ZIP name in $guide." }
    }
    $temp = Join-Path $output ([guid]::NewGuid().ToString('N'))
    $zip = Join-Path $temp $name
    $check = Join-Path $temp 'portable check'
    [void][Directory]::CreateDirectory($temp)
    try {
        $notices = Join-Path $temp 'THIRD-PARTY-NOTICES.txt'
        & ./scripts/third-party-notices.ps1 -Output $notices | Out-Null
        $files['THIRD-PARTY-NOTICES.txt'] = $notices
        if ($CertificateThumbprint) {
            foreach ($exe in 'java-manager.exe', 'set-java.exe') {
                $copy = Join-Path $temp $exe
                Copy-Item -LiteralPath $files[$exe] -Destination $copy
                & "$PSScriptRoot/authenticode.ps1" -Sign -Path $copy @signing
                $files[$exe] = $copy
            }
        }
        [string[]] $entries = $files.Keys
        [Array]::Sort($entries, [StringComparer]::Ordinal)
        $archive = [ZipFile]::Open($zip, 'Create')
        try {
            foreach ($key in $entries) {
                $source = Get-Item -LiteralPath $files[$key] -Force
                if (!$source.Length -or ($source.Attributes -band [FileAttributes]::ReparsePoint)) {
                    throw "Expected a non-empty regular file for $key"
                }
                $entry = $archive.CreateEntry($key)
                $entry.LastWriteTime = [DateTimeOffset]::new(2000, 1, 1, 0, 0, 0, [TimeSpan]::Zero)
                $stream = $entry.Open()
                try {
                    $stream.Write([File]::ReadAllBytes($source.FullName))
                } finally {
                    $stream.Dispose()
                }
            }
        } finally {
            $archive.Dispose()
        }
        $archive = [ZipFile]::OpenRead($zip)
        try {
            if (Compare-Object $entries $archive.Entries.FullName -CaseSensitive -SyncWindow 0) {
                throw 'Unexpected ZIP contents.'
            }
            [ZipFileExtensions]::ExtractToDirectory($archive, $check)
        } finally {
            $archive.Dispose()
        }

        foreach ($key in $entries) {
            $path = Join-Path $check $key
            if ((Get-FileHash -LiteralPath $path).Hash -ne (Get-FileHash -LiteralPath $files[$key]).Hash) {
                throw "ZIP verification failed for $key"
            }
            if ($key.EndsWith('.exe')) {
                Test-ReleaseExecutable $path
                & "$PSScriptRoot/authenticode.ps1" -Path $path @signing
            }
            $prefixes = @($env:USERPROFILE, $PWD.Path, $env:CARGO_HOME)
            if (Test-EmbeddedLocalPath ([File]::ReadAllBytes($path)) $prefixes) {
                throw "Local build path found in $key"
            }
        }
        Write-Output "Verified ZIP entries and hashes: $($entries -join ', ')"
        foreach ($base in 'java-manager', 'set-java') {
            $info = (Get-Item -LiteralPath (Join-Path $check "$base.exe")).VersionInfo
            if ($info.ProductName -cne 'Java Version Manager' -or $info.CompanyName -cne 'Articuno' -or
                $info.OriginalFilename -cne "$base.exe" -or $info.InternalName -cne $base -or
                $info.FileVersion -cne $version -or $info.ProductVersion -cne $version -or
                $info.IsPreRelease -ne $version.Contains('-')) {
                throw "Incorrect version information in $base.exe"
            }
            Write-Output "Verified $base.exe Windows version $version and prerelease flag $($info.IsPreRelease)"
        }
        $cli = Join-Path $check 'set-java.exe'
        & ./scripts/check-licences.ps1 -Exe $cli
        foreach ($program in 'set-java.exe', 'jav.cmd', 'javas.cmd') {
            $entryPoint = Join-Path $check $program
            $reported = @(& $entryPoint --version)
            if ($LASTEXITCODE -ne 0 -or $reported[0] -cne "set-java $version" -or
                $reported[1] -cne 'Java Version Manager - Copyright (C) 2026 Articuno' -or
                !($reported -cmatch '^AGPL-3\.0-only\b') -or
                !($reported -cmatch ([regex]::Escape($packages[0].repository) + '$'))) {
                throw "Invalid $program version or licence notice."
            }
            Write-Output "$program --version => $reported"
            $json = (& $entryPoint about --json) -join "`n"
            if ($LASTEXITCODE -ne 0) { throw "$program about --json failed." }
            if ($program -eq 'set-java.exe') {
                $about = $json | ConvertFrom-Json
                if ($about.command -cne 'about' -or $about.version -cne $version -or $about.license -cne 'AGPL-3.0-only') {
                    throw 'Invalid set-java about --json response.'
                }
                $expectedJson = $json
            } elseif ($json -cne $expectedJson) {
                throw "$program about --json differs from set-java.exe."
            }
            & {
                # A usage error is expected here. Keep native error handling unchanged for other commands.
                $PSNativeCommandUseErrorActionPreference = $false
                $invalid = @(& $entryPoint about extra 2>&1)
                if ($LASTEXITCODE -ne 2) { throw "$program about extra returned $LASTEXITCODE instead of 2. $invalid" }
            }
            Write-Output "Verified $program about --json and about extra (exit 2)."
        }
        $help = & $cli --help
        if ($LASTEXITCODE -ne 0 -or !($help -match '^\s+list\s')) { throw 'CLI help failed.' }
        $list = & $cli list --json | ConvertFrom-Json
        if ($LASTEXITCODE -ne 0 -or $list.installations -isnot [array]) { throw 'CLI inventory failed.' }
        Write-Output "Verified --help and list --json, installations: $($list.installations.Count)"

        $digest = & "$PSScriptRoot/save-portable.ps1" -Zip $zip -OutputDirectory $output
        # F1 also opens this file when the GUI runs directly from target/release.
        [File]::Move($notices, (Join-Path $release 'THIRD-PARTY-NOTICES.txt'), $true)
        Write-Output "target/$OutputDir/$name"
        Write-Output "target/$OutputDir/$name.sha256"
        Write-Output "SHA256 $digest"
    } finally {
        if ([Path]::GetDirectoryName([Path]::GetFullPath($temp)) -eq $output) {
            Remove-Item -LiteralPath $temp -Recurse -Force
        }
    }
} finally {
    Pop-Location
}
