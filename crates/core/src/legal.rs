//! Public notices and author details shared by the desktop app and CLI.

/// Author credited by the project.
pub const AUTHOR: &str = "Articuno";
/// Public contact address.
pub const CONTACT: &str = "articuno.develop@gmail.com";
/// Source repository.
pub const PROJECT: &str = env!("CARGO_PKG_REPOSITORY");
/// Attribution required by the additional terms.
pub const ATTRIBUTION: &str = "Java Version Manager - Copyright (C) 2026 Articuno";
/// SPDX identifier for this release.
pub const LICENCE: &str = env!("CARGO_PKG_LICENSE");
/// Unabridged licence distributed with this release.
pub const LICENCE_TEXT: &str = include_str!("../../../LICENSE");
/// Project-specific additional terms under section 7.
pub const TERMS_TEXT: &str = include_str!("../../../ADDITIONAL-TERMS.txt");

/// Licence and warranty notice in the interface language.
pub const NOTICE: &str = "Java Version Manager можно распространять и изменять по GNU Affero General Public License версии 3 (только этой версии) с дополнительными условиями по разделу 7. Программа предоставляется без каких-либо гарантий, включая гарантию пригодности для определённой цели.";
/// Plain-language summary of the additional terms.
pub const TERMS_SUMMARY: &str = "При распространении сохраняйте указание авторства и ссылку на проект. Лицензия не даёт прав на название и логотип Java Version Manager.";

/// A public donation address and its network restrictions.
#[derive(Clone, Copy, Debug)]
pub struct Wallet {
    /// Short network identifier used by the CLI.
    pub network: &'static str,
    /// Supported currency and network guidance for the user.
    pub purpose: &'static str,
    /// Address to copy or encode in a QR code.
    pub address: &'static str,
}

/// Author’s addresses in the same order as the public donation guide.
pub const WALLETS: [Wallet; 6] = [
    Wallet {
        network: "BTC",
        purpose: "Bitcoin",
        address: "bc1qcsedqnyv0hesr949tz4fjyc6wpqnkfhv5jktgm",
    },
    Wallet {
        network: "ERC20",
        purpose: "Только основная сеть Ethereum: ETH и USDT (ERC-20)",
        address: "0x9679862304Ef35B7870Fd1c80E5994b483D76804",
    },
    Wallet {
        network: "XCH",
        purpose: "Chia (XCH)",
        address: "xch1e85yu5amrzf9fz90j00n9lmelqpf73340dtv9w2fyvva20d5jl3sqjghhh",
    },
    Wallet {
        network: "TRC20",
        purpose: "USDT в сети TRON (TRC-20)",
        address: "TDLV6ay3FzQQ9nognYkwQNXf5nfsWy5ows",
    },
    Wallet {
        network: "SOL",
        purpose: "Solana",
        address: "D6byV4R7nPFUPatzEPGnbUpwHUkNo4KkjeZh54apzvXz",
    },
    Wallet {
        network: "TON",
        purpose: "Toncoin (TON)",
        address: "UQDB9CjbyXLuZlDV_L6ZsX0CgMVdfwl2zy0IpaOcSJJwL1cX",
    },
];
