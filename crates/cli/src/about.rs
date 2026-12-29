use java_manager_core::i18n::text;
use java_manager_core::legal::{
    ATTRIBUTION, CONTACT, LICENCE, NOTICE, PROJECT, TERMS_SUMMARY, WALLETS,
};
use serde::Serialize;
use std::{
    io::{self, Write},
    process::ExitCode,
};

const NAME: &str = "Java Version Manager";
const VERSION: &str = env!("CARGO_PKG_VERSION");

#[derive(clap::Subcommand)]
pub(super) enum Info {
    #[command(about = "О программе, лицензии и поддержке автора")]
    About,
    #[command(
        short_flag = 'V',
        long_flag = "version",
        about = "Показать версию и лицензию"
    )]
    Version,
}

#[derive(Serialize)]
struct Address {
    network: &'static str,
    address: &'static str,
}

#[derive(Serialize)]
struct Document {
    command: &'static str,
    name: &'static str,
    version: &'static str,
    attribution: &'static str,
    license: &'static str,
    notice: &'static str,
    source: &'static str,
    contact: &'static str,
    language: &'static str,
    #[serde(skip_serializing_if = "Option::is_none")]
    java_distributions: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    wallets: Option<[Address; WALLETS.len()]>,
}

impl Info {
    pub(super) fn run(self, json: bool, out: &mut impl Write) -> io::Result<ExitCode> {
        let (command, name) = match self {
            Self::About => ("about", NAME),
            Self::Version => ("--version", env!("CARGO_PKG_NAME")),
        };
        if json {
            let document = Document {
                command,
                name: NAME,
                version: VERSION,
                attribution: ATTRIBUTION,
                license: LICENCE,
                notice: NOTICE,
                source: PROJECT,
                contact: CONTACT,
                language: "ru",
                java_distributions: matches!(self, Self::About)
                    .then(|| format!("{} {}", text::java_rights(), text::java_trademarks())),
                wallets: matches!(self, Self::About).then(|| {
                    WALLETS.map(|wallet| Address {
                        network: wallet.network,
                        address: wallet.address,
                    })
                }),
            };
            super::json(out, &document)?;
        } else {
            writeln!(out, "{name} {VERSION}")?;
            writeln!(out, "{ATTRIBUTION}")?;
            writeln!(out, "{LICENCE} · {NOTICE}")?;
            writeln!(out, "{TERMS_SUMMARY}")?;
            writeln!(out, "Исходный код: {PROJECT}")?;
            writeln!(out, "Связь с автором: {CONTACT}")?;
            if matches!(self, Self::About) {
                writeln!(
                    out,
                    "\n{}\n{}\n{}",
                    text::java_distributions(),
                    text::java_rights(),
                    text::java_trademarks()
                )?;
                writeln!(
                    out,
                    "\nПоддержать автора (перед отправкой проверьте сеть и адрес):"
                )?;
                for wallet in WALLETS {
                    writeln!(out, "  {:<6} {}", wallet.network, wallet.address)?;
                }
                writeln!(
                    out,
                    "\nКоманда about работает локально и не отправляет данные в сеть."
                )?;
            }
        }
        Ok(ExitCode::SUCCESS)
    }
}
