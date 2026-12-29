//! Command-line interface for Java Version Manager.

/// Version and legal notices.
pub mod about;
/// Session and project commands.
pub mod activation;
/// `JetBrains` SDK table synchronization.
pub mod ide;
mod legacy;

/// Java selection shared by CLI commands.
pub mod selection;
#[cfg(windows)]
/// Transactional user environment settings.
pub mod settings;

use std::io::{self, Write};
use std::process::ExitCode;

use clap::{Parser, Subcommand};
use java_manager_core::{Environment, Finding, Inventory, Kind};
use serde::Serialize;

#[derive(Parser)]
#[command(about = "Java Version Manager · поиск, установка, выбор и диагностика Java в Windows")]
struct Cli {
    /// Вывести результат в JSON.
    #[arg(long, global = true)]
    json: bool,
    #[command(subcommand)]
    command: Command,
}

#[derive(Subcommand)]
enum Command {
    #[command(flatten)]
    Info(about::Info),
    /// Найти локальные JDK и JRE, не запуская их.
    List(selection::Search),
    #[command(hide = true)]
    LegacySwitch {
        selector: String,
        #[command(flatten)]
        search: selection::Search,
    },
    /// Проверить SDK `JetBrains` и при явном согласии изменить одну таблицу.
    Ide(ide::Args),
    #[command(flatten)]
    Activation(activation::Activation),
    #[command(flatten)]
    Packages(java_manager_packages::PackageCommand),
    /// Проверить `JAVA_HOME` и порядок java.exe и javac.exe в PATH.
    Doctor,
}

#[derive(Serialize)]
struct Report {
    environment: Environment,
    findings: Vec<Finding>,
}

fn listing(out: &mut impl Write, inventory: &Inventory) -> io::Result<()> {
    writeln!(out, "Установок Java: {}", inventory.installations.len())?;
    for (number, item) in (1..).zip(&inventory.installations) {
        let kind = match item.kind {
            Kind::Jdk => "JDK",
            Kind::Jre => "JRE",
        };
        let version = item.version.as_deref().unwrap_or("?");
        let arch = item.arch.as_deref().unwrap_or("?");
        let vendor = item.vendor.as_deref().unwrap_or("?");
        writeln!(out, "#{number}  {kind}  {version:15}  {arch:8}  {vendor}")?;
        if let Some(provider) = &item.provider {
            writeln!(out, "     Источник v1: {provider}")?;
        }
        writeln!(out, "     {}", item.home.display())?;
    }
    for warning in &inventory.warnings {
        writeln!(out, "! {warning}")?;
    }
    Ok(())
}

fn diagnosis(out: &mut impl Write, report: &Report) -> io::Result<()> {
    let env = &report.environment;
    for (scope, home) in [
        ("процесс", &env.process_home),
        ("пользователь", &env.user_home),
        ("система", &env.machine_home),
    ] {
        if let Some(value) = home {
            writeln!(out, "JAVA_HOME ({scope}): {}", value.display())?;
        } else {
            writeln!(out, "JAVA_HOME ({scope}): не задан")?;
        }
    }
    for (name, files) in [("java.exe", &env.java), ("javac.exe", &env.javac)] {
        writeln!(out, "{name} в PATH:")?;
        if files.is_empty() {
            writeln!(out, "  не найден")?;
        }
        for (index, file) in files.iter().enumerate() {
            let label = if index == 0 {
                "выбран"
            } else {
                "далее"
            };
            writeln!(out, "  {label}  {}", file.display())?;
        }
    }
    if report.findings.is_empty() {
        writeln!(out, "Конфликтов в окружении процесса не обнаружено.")?;
    }
    for issue in &report.findings {
        let message = match issue {
            Finding::HomeMissing => "У процесса не задан JAVA_HOME.",
            Finding::HomeInvalid => "В JAVA_HOME процесса отсутствует bin\\java.exe.",
            Finding::JavaMissing => "В PATH нет java.exe.",
            Finding::JavaMismatch => {
                "Первый java.exe в PATH отличается от Java в JAVA_HOME процесса."
            }
            Finding::CompilerMismatch => {
                "Первый javac.exe в PATH относится к другой установке Java."
            }
        };
        writeln!(out, "! {message}")?;
    }
    Ok(())
}

fn json(out: &mut impl Write, data: &impl Serialize) -> io::Result<()> {
    serde_json::to_writer(&mut *out, data).map_err(io::Error::other)?;
    writeln!(out)
}

fn run(cli: Cli, out: &mut impl Write) -> io::Result<ExitCode> {
    match cli.command {
        Command::Info(info) => info.run(cli.json, out),
        Command::LegacySwitch { selector, search } => {
            let item = search.select(&selector)?;
            if cli.json {
                json(out, &item)?;
            } else {
                writeln!(out, "SELECTED_JDK_PATH={}", item.home.display())?;
            }
            Ok(ExitCode::SUCCESS)
        }
        Command::Activation(command) => command.run(cli.json, out),
        Command::Packages(command) => java_manager_packages::run(command, cli.json, out),
        Command::Ide(args) => args.run(cli.json, out),
        Command::List(search) => {
            let inventory = search.inventory()?;
            if cli.json {
                json(out, &inventory)?;
            } else {
                listing(out, &inventory)?;
            }
            Ok(ExitCode::SUCCESS)
        }
        Command::Doctor => {
            let environment = Environment::capture()?;
            let findings = environment.findings();
            let report = Report {
                environment,
                findings,
            };
            if cli.json {
                json(out, &report)?;
            } else {
                diagnosis(out, &report)?;
            }
            Ok(if report.findings.is_empty() {
                ExitCode::SUCCESS
            } else {
                ExitCode::FAILURE
            })
        }
    }
}

fn main() -> io::Result<ExitCode> {
    let cli = Cli::parse_compatible();
    let machine_readable = cli.json;
    let mut out = io::stdout().lock();
    match run(cli, &mut out) {
        Ok(status) => Ok(status),
        Err(e) if e.kind() == io::ErrorKind::BrokenPipe => Ok(ExitCode::SUCCESS),
        Err(e) => {
            if machine_readable {
                json(&mut out, &serde_json::json!({"error": e.to_string()}))?;
            } else {
                writeln!(io::stderr().lock(), "Ошибка: {e}")?;
            }
            Ok(ExitCode::from(3))
        }
    }
}
