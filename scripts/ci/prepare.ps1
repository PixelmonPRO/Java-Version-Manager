#requires -Version 7.4
param([switch] $Package)

$ErrorActionPreference = 'Stop'
$PSNativeCommandUseErrorActionPreference = $true
cargo install --locked --version 0.22.3 cargo-deny
if ($Package) {
    rustup component add rustfmt clippy
    cargo install --locked --version 0.9.3 --features cli cargo-about
}
cargo fetch --locked
