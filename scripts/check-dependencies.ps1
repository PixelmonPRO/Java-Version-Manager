#requires -Version 7.0
[CmdletBinding()]
param()

$ErrorActionPreference = 'Stop'
Push-Location -LiteralPath (Join-Path $PSScriptRoot '..')
try {
    cargo deny --locked --offline check licenses
    if ($LASTEXITCODE -ne 0) { throw 'Dependency licence policy failed. Requires cargo-deny (tested with 0.22.3).' }
} finally {
    Pop-Location
}
