//! Verified Windows Java packages with reversible changes.
use clap::{Args, Subcommand, ValueEnum};
use java_manager_core::i18n::text;
use serde::{Deserialize, Serialize};
use std::{
    io::{self, Write},
    path::PathBuf,
    process::ExitCode,
};

/// Operations on Windows Java distributions.
#[derive(Debug, Subcommand)]
pub enum PackageCommand {
    /// Найти доступную сборку Windows x64 и SHA-256.
    Catalog(Selection),
    /// Установить Java в отдельный каталог.
    Install(Deployment),
    /// Заменить управляемую сборку с сохранением предыдущей.
    Update(Deployment),
    /// Переместить управляемую установку в резерв.
    Remove(Target),
    /// Восстановить удалённую установку.
    Restore(Target),
    /// Вернуть предыдущую сборку после обновления.
    Rollback(Target),
}

/// Installation identity and explicit opt-in.
#[derive(Debug, Args)]
pub struct Target {
    /// Имя установки, например work-21.
    id: String,
    /// Родительский каталог управляемых установок.
    #[arg(long)]
    root: Option<PathBuf>,
    /// Выполнить операцию. По умолчанию показывается план.
    #[arg(long)]
    apply: bool,
}

/// Package and destination.
#[derive(Debug, Args)]
pub struct Deployment {
    #[command(flatten)]
    target: Target,
    #[command(flatten)]
    selection: Selection,
    /// Локальный ZIP вместо загрузки из сети.
    #[arg(long, requires = "sha256")]
    archive: Option<PathBuf>,
    /// SHA-256 из доверенного источника.
    #[arg(long, requires = "archive")]
    sha256: Option<String>,
    #[arg(skip)]
    approved: Option<(String, String)>,
    #[arg(skip)]
    progress: Option<InstallProgress>,
}

/// Windows x64 release requirements.
#[derive(Clone, Debug, Args, Serialize, Deserialize, PartialEq, Eq, Hash)]
pub struct Selection {
    /// Основная версия Java.
    #[arg(long,default_value="21",value_parser=clap::value_parser!(u16).range(8..))]
    version: u16,
    /// Поставщик сборки.
    #[arg(long, value_enum, default_value = "temurin")]
    vendor: Vendor,
    /// Комплект разработчика или среда выполнения.
    #[arg(long, value_enum, default_value = "jdk")]
    kind: Kind,
    /// Выбрать пакет с `JavaFX`.
    #[arg(long)]
    fx: bool,
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq, Hash, ValueEnum)]
#[serde(rename_all = "kebab-case")]
enum Vendor {
    Temurin,
    Zulu,
    Corretto,
    Liberica,
    Graalvm,
    GraalvmCe,
    ProJava,
    #[value(skip)]
    Imported,
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq, Hash, ValueEnum)]
#[serde(rename_all = "lowercase")]
enum Kind {
    Jdk,
    Jre,
}

/// Execute a command. JSON mode includes operation failures in the report.
///
/// # Errors
/// Returns an error for plain-text operation failures or any report write failure.
pub fn run(command: PackageCommand, json: bool, out: &mut impl Write) -> io::Result<ExitCode> {
    let result = match command {
        PackageCommand::Catalog(selection) => selection
            .lookup()
            .map(|package| serde_json::json!({"packages":[package]})),
        PackageCommand::Install(d) => d.deploy(false),
        PackageCommand::Update(d) => d.deploy(true),
        PackageCommand::Remove(t) => t.transfer(manage::Transfer::Remove),
        PackageCommand::Restore(t) => t.transfer(manage::Transfer::Restore),
        PackageCommand::Rollback(t) => t.transfer(manage::Transfer::Rollback),
    };
    let (status, report) = match result {
        Ok(report) => (ExitCode::SUCCESS, report),
        Err(error) if !json => return Err(error),
        Err(error) => (
            ExitCode::from(3),
            serde_json::json!({"error":error.to_string()}),
        ),
    };
    if json {
        writeln!(out, "{report}")?;
    } else if let Some(p) = report.pointer("/packages/0") {
        writeln!(
            out,
            "{} {} · {} · Windows x64\n{}\nSHA-256: {}",
            field(p, "vendor"),
            field(p, "version"),
            field(p, "kind"),
            field(p, "url"),
            field(p, "sha256")
        )?;
    } else {
        let mode = if report.get("applied") == Some(&serde_json::Value::Bool(true)) {
            text::done()
        } else {
            text::apply_plan()
        };
        writeln!(
            out,
            "{mode}\n{} → {}",
            field(&report, "action"),
            field(&report, "to")
        )?;
        if report.get("source").is_some() {
            writeln!(
                out,
                "{}\nSHA-256: {}",
                field(&report, "source"),
                field(&report, "sha256")
            )?;
        }
    }
    Ok(status)
}

fn field<'a>(value: &'a serde_json::Value, name: &str) -> &'a str {
    value
        .get(name)
        .and_then(serde_json::Value::as_str)
        .unwrap_or_default()
}
/// Preview of a verified online package with its destination and immutable source.
#[derive(Debug)]
pub struct InstallPlan {
    deployment: Deployment,
    destination: PathBuf,
    url: String,
    checksum: String,
}

impl Selection {
    /// Build a Windows selection using the same identifiers as the CLI.
    ///
    /// # Errors
    /// Rejects unknown vendors, package kinds and versions below Java 8.
    pub fn windows(vendor: &str, version: u16, kind: &str, fx: bool) -> io::Result<Self> {
        if version < 8 {
            return Err(io::Error::new(
                io::ErrorKind::InvalidInput,
                text::java_min(),
            ));
        }
        Ok(Self {
            version,
            vendor: Vendor::from_str(vendor, false).map_err(io::Error::other)?,
            kind: Kind::from_str(kind, false).map_err(io::Error::other)?,
            fx,
        })
    }

    /// Prepare an installation in the default managed directory without writing files.
    ///
    /// # Errors
    /// Fails when the target is unavailable or the catalog cannot verify the requested build.
    pub fn preview_install(&self, id: String) -> io::Result<InstallPlan> {
        let deployment = Deployment {
            target: Target {
                id,
                root: None,
                apply: false,
            },
            selection: self.clone(),
            archive: None,
            sha256: None,
            approved: None,
            progress: None,
        };
        deployment.preview()
    }
}
impl InstallPlan {
    /// Directory to be created.
    #[must_use]
    pub fn destination(&self) -> &std::path::Path {
        &self.destination
    }
    /// Download URL returned by the catalog.
    #[must_use]
    pub fn url(&self) -> &str {
        &self.url
    }
    /// SHA-256 to verify before unpacking.
    #[must_use]
    pub fn checksum(&self) -> &str {
        &self.checksum
    }
    /// Download and install the exact approved archive.
    ///
    /// # Errors
    /// Propagates verification, network and file system failures.
    pub fn install(self) -> io::Result<PathBuf> {
        self.deployment.deploy(false)?;
        Ok(self.destination)
    }

    /// Install the approved archive and publish progress to the supplied handle.
    ///
    /// # Errors
    /// Propagates the same failures as [`Self::install`].
    pub fn install_with_progress(mut self, progress: InstallProgress) -> io::Result<PathBuf> {
        self.deployment.progress = Some(progress);
        self.install()
    }
}
mod archive;
mod catalog;
mod manager_release;
mod progress;
pub use manager_release::{
    ManagerRelease, ManagerUpdate, apply_manager_update, manager_started, manager_update,
};
pub use progress::{InstallProgress, InstallStage};
mod manage;
pub use manage::storage::{StorageAction, StoragePlan, is_managed_home, removed_java};
pub use manage::updates::{ExternalJava, ExternalStatus, ManagedJava, UpdatePlan, managed_java};

#[cfg(test)]
mod preview_tests;
