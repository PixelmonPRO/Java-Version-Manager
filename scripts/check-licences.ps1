#requires -Version 7.0
[CmdletBinding()]
param([ValidateNotNullOrEmpty()][string] $Exe)

$ErrorActionPreference = 'Stop'
if ($Exe) { $Exe = (Resolve-Path -LiteralPath $Exe).ProviderPath }
$spdx = 'AGPL-3.0-only'
$author = 'Java Version Manager - Copyright (C) 2026 Articuno'
$source = 'https://github.com/PixelmonPRO/Java-Version-Manager'

Push-Location -LiteralPath (Join-Path $PSScriptRoot '..')
try {
    $reference = (Get-Content -Raw -LiteralPath "LICENSES/$spdx.txt").Replace("`r`n", "`n")
    if (!$reference.Contains('GNU AFFERO GENERAL PUBLIC LICENSE') -or
        !$reference.Contains('END OF TERMS AND CONDITIONS') -or
        !$reference.Equals((Get-Content -Raw -LiteralPath LICENSE).Replace("`r`n", "`n"))) {
        throw "LICENSE must match LICENSES/$spdx.txt"
    }
    # The original PowerShell 1.x LICENSE, with CRLF normalized to LF.
    $legacy = (Get-Content -Raw -LiteralPath LICENSES/CC-BY-NC-4.0.txt).Replace("`r`n", "`n")
    $stream = [IO.MemoryStream]::new([Text.Encoding]::UTF8.GetBytes($legacy))
    try { $hash = (Get-FileHash -InputStream $stream -Algorithm SHA256).Hash }
    finally { $stream.Dispose() }
    if ($hash -ne 'A28F162974DC8D094B278CDEB477B1F60B3248840B1C6F822F7F930FBAF8A07E') {
        throw 'LICENSES/CC-BY-NC-4.0.txt differs from the legacy 1.x licence'
    }

    $notice = Get-Content -LiteralPath NOTICE
    $terms = (Get-Content -LiteralPath ADDITIONAL-TERMS.txt -Raw).Replace("`r`n", "`n")
    if ($notice[0] -cne $author -or $notice[1] -cne $source -or
        !($notice -cmatch 'AGPL-3\.0-only') -or !($notice -cmatch 'ADDITIONAL-TERMS\.txt') -or
        !($notice -cmatch 'LICENSES/CC-BY-NC-4\.0\.txt')) { throw 'Incorrect attribution, source or licence references in NOTICE' }
    if (!$terms.Contains("      $author`n      $source`n") -or
        !$terms.Contains('section 7, paragraph b') -or !$terms.Contains('section 7, paragraph e')) {
        throw 'Check attribution, source and section 7 terms in ADDITIONAL-TERMS.txt'
    }
    $meta = cargo metadata --locked --offline --no-deps --format-version 1 | ConvertFrom-Json
    if ($LASTEXITCODE -ne 0 -or !$meta.workspace_members) { throw 'Cannot read workspace metadata' }
    foreach ($id in $meta.workspace_members) {
        $member = $meta.packages | Where-Object id -CEQ $id
        if ($member.license -cne $spdx -or $member.repository -cne $source) {
            throw "Expected $spdx and $source for $id"
        }
    }
    "OK: LICENSE, legacy CC-BY-NC-4.0, NOTICE, ADDITIONAL-TERMS.txt, $spdx and repository for $($meta.workspace_members.Count) workspace members"
    if (!$Exe) { return }

    $version = ($meta.packages | Where-Object name -CEQ 'set-java').version
    foreach ($command in 'about', '--version') {
        $info = & $Exe $command --json | ConvertFrom-Json
        if ($LASTEXITCODE -ne 0 -or !$version -or $info.command -cne $command -or
            $info.version -cne $version -or $info.license -cne $spdx -or
            $info.attribution -cne $author -or $info.source -cne $source -or !$info.notice) {
            throw "Incorrect version or licence information in $command --json"
        }
        if ($command -eq 'about') { $wallets = $info.wallets }
    }
    $about = & $Exe about
    if ($LASTEXITCODE -ne 0 -or $author -cnotin $about -or "Исходный код: $source" -cnotin $about -or
        "$spdx · $($info.notice)" -cnotin $about) { throw 'Incorrect legal information in about' }
    $rows = @(Get-Content -LiteralPath DONATE.md | Where-Object { $_ -cmatch '^\|\s*[A-Z0-9]+\s*\|' })
    $shown = @($about -cmatch '^\s+[A-Z0-9]+\s+\S+\s*$')
    if ($rows.Count -ne 6 -or $wallets.Count -ne 6 -or $shown.Count -ne 6) {
        throw 'Expected six donation rows in DONATE.md, about and about --json'
    }
    for ($i = 0; $i -lt $rows.Count; $i++) {
        if ($rows[$i] -cnotmatch '^\|\s*([A-Z0-9]+)\s*\|[^|]+\|\s*`([^\s`]+)`\s*\|\s*$') {
            throw "Malformed donation row in DONATE.md: $($rows[$i])"
        }
        $network, $address = $Matches[1], $Matches[2]
        if ($wallets[$i].network -cne $network -or $wallets[$i].address -cne $address -or
            ($shown[$i].Trim() -replace '\s+', ' ') -cne "$network $address") {
            throw "Donation mismatch at row $($i + 1) ($network) between DONATE.md and about"
        }
    }
    "OK: set-java $version about, about --json, --version --json and six ordered DONATE.md network/address pairs"
} finally {
    Pop-Location
}
