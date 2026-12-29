mod files;
mod sdk;
mod xml;

use java_manager_core::Inventory;
use serde::Serialize;
use std::{
    io::{self, Write},
    path::PathBuf,
    process::ExitCode,
};

#[derive(clap::Args)]
pub(super) struct Args {
    /// Один существующий jdk.table.xml, иначе поиск в APPDATA.
    #[arg(long, value_name = "FILE")]
    table: Option<PathBuf>,
    /// Каталог JDK или каталог с установками. Можно повторять.
    #[arg(long, value_name = "DIR")]
    root: Vec<PathBuf>,
    /// Убрать Java SDK с отсутствующим локальным каталогом.
    #[arg(long)]
    cleanup: bool,
    /// Вернуть копию при совпадении текущей таблицы с результатом записи.
    #[arg(long,requires="table",conflicts_with_all=["root","cleanup"],value_name="BACKUP")]
    restore: Option<PathBuf>,
    /// Записать изменения. Сначала закройте IDE.
    #[arg(long, requires = "table")]
    apply: bool,
}

#[derive(Default, Serialize)]
struct Report {
    table: PathBuf,
    add: Vec<String>,
    stale: Vec<String>,
    conflicts: Vec<String>,
    cleanup: bool,
    restore: Option<PathBuf>,
    backup: Option<PathBuf>,
    changed: bool,
    error: Option<String>,
}

impl Args {
    fn plan(&self, inventory: &Inventory, report: &mut Report) -> io::Result<()> {
        let before = files::table(&report.table)?;
        let after = if let Some(copy) = &self.restore {
            xml::validate(&before)?;
            let original = files::restore(&report.table, &before, copy)?;
            xml::validate(&original)?;
            original
        } else {
            xml::update(&before, inventory, report)?
        };
        report.changed = before != after;
        if self.apply && report.changed && report.conflicts.is_empty() {
            report.backup = Some(files::replace(&report.table, &before, &after)?);
        }
        Ok(())
    }

    fn reports(&self) -> io::Result<Vec<Report>> {
        let tables = match &self.table {
            Some(file) => vec![file.clone()],
            None => files::discover()?,
        };
        let inventory = if self.restore.is_some() {
            Inventory::default()
        } else {
            if self.root.iter().any(|p| !files::local(p)) {
                return Err(io::Error::other("Нужен абсолютный локальный путь JDK"));
            }
            java_manager_core::discover(&self.root, None)?
        };
        let mut reports = Vec::new();
        for table in tables {
            let mut report = Report {
                table,
                cleanup: self.cleanup,
                restore: self.restore.clone(),
                ..Report::default()
            };
            if let Err(err) = self.plan(&inventory, &mut report) {
                report.error = Some(err.to_string());
            }
            reports.push(report);
        }
        Ok(reports)
    }

    pub(super) fn run(&self, json: bool, out: &mut impl Write) -> io::Result<ExitCode> {
        let reports = match self.reports() {
            Ok(reports) => reports,
            Err(err) if json => {
                super::json(out, &serde_json::json!({"error":err.to_string()}))?;
                return Ok(ExitCode::from(3));
            }
            Err(err) => return Err(err),
        };
        if json {
            super::json(out, &reports)?;
        } else {
            if reports.is_empty() {
                writeln!(out, "Таблицы JetBrains не найдены.")?;
            }
            for report in &reports {
                report.print(out)?;
            }
        }
        Ok(
            if reports
                .iter()
                .any(|r| r.error.is_some() || !r.conflicts.is_empty())
            {
                ExitCode::from(3)
            } else {
                ExitCode::SUCCESS
            },
        )
    }
}

impl Report {
    fn print(&self, out: &mut impl Write) -> io::Result<()> {
        writeln!(out, "{}", self.table.display())?;
        for home in &self.add {
            writeln!(out, "+ {home}")?;
        }
        for home in &self.stale {
            let action = if self.cleanup {
                "Удаление"
            } else {
                "Отсутствует"
            };
            writeln!(out, "{action}: {home}")?;
        }
        for conflict in &self.conflicts {
            writeln!(out, "Конфликт: {conflict}")?;
        }
        if let Some(source) = &self.restore {
            writeln!(out, "Восстановление из {}", source.display())?;
        }
        if let Some(error) = &self.error {
            writeln!(out, "Ошибка: {error}")?;
        }
        if let Some(copy) = &self.backup {
            writeln!(out, "Записано. Резервная копия: {}", copy.display())
        } else {
            writeln!(out, "Без записи.")
        }
    }
}
