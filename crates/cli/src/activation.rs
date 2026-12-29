use super::selection::Search;
use clap::Subcommand;
use java_manager_core::{Installation, activate, pin};
use std::{
    ffi::OsString,
    io::{self, Write},
    path::PathBuf,
    process::{self, Command, ExitCode},
};

#[derive(Subcommand)]
pub(super) enum Activation {
    #[command(
        about = "Вывести команды для текущего сеанса PowerShell",
        visible_alias = "switch",
        long_flag = "switch"
    )]
    Use {
        #[command(flatten)]
        search: Search,
        #[arg(help = "Версия, имя, полный путь или #N из list")]
        selector: String,
    },
    #[command(about = "Выполнить команду с выбранной Java после --")]
    Run {
        #[command(flatten)]
        search: Search,
        #[arg(required_unless_present = "project", conflicts_with = "project")]
        selector: Option<String>,
        #[arg(long, value_name = "DIR", help = "Запустить в проекте с .java-version")]
        project: Option<PathBuf>,
        #[arg(last=true,required=true,num_args=1..)]
        command: Vec<OsString>,
    },
    #[command(about = "Записать локальный путь Java в .java-version")]
    Pin {
        #[command(flatten)]
        search: Search,
        selector: String,
        #[arg(long, default_value = ".")]
        project: PathBuf,
        #[arg(long, help = "Заменить существующий .java-version")]
        force: bool,
    },
    #[command(about = "Найти Java по .java-version")]
    Resolve {
        #[command(flatten)]
        search: Search,
        #[arg(long, default_value = ".")]
        project: PathBuf,
    },
    #[cfg(windows)]
    #[command(about = "Показать изменения переменных Windows текущего пользователя")]
    Settings {
        #[command(flatten)]
        search: Search,
        #[arg(required_unless_present = "restore", conflicts_with = "restore")]
        selector: Option<String>,
        #[arg(long, help = "Вернуть предыдущие значения")]
        restore: bool,
        #[arg(long, help = "Записать изменения в HKCU")]
        apply: bool,
    },
}

fn launch(
    item: &Installation,
    project: Option<PathBuf>,
    args: &[OsString],
) -> io::Result<ExitCode> {
    let (program, args) = args
        .split_first()
        .ok_or_else(|| io::Error::other("Нет команды"))?;
    let mut child = if let Some(tool) = ["java", "javac", "javaw"].iter().find(|tool| {
        program.eq_ignore_ascii_case(tool) || program.eq_ignore_ascii_case(format!("{tool}.exe"))
    }) {
        let executable = item.home.join("bin").join(format!("{tool}.exe"));
        if !executable.is_file() {
            return Err(io::Error::new(
                io::ErrorKind::NotFound,
                format!("Нет {}", executable.display()),
            ));
        }
        Command::new(executable)
    } else {
        Command::new(program)
    };
    if let Some(dir) = project {
        child.current_dir(dir);
    }
    activate(&mut child, &item.home)?;
    let status = child.args(args).status()?;
    let code = status.code().unwrap_or(1);
    u8::try_from(code).map_or_else(|_| process::exit(code), |value| Ok(ExitCode::from(value)))
}

impl Activation {
    pub(super) fn run(self, json: bool, out: &mut impl Write) -> io::Result<ExitCode> {
        let item = match self {
            Self::Use { search, selector } => {
                let item = search.select(&selector)?;
                if !json {
                    let home = item
                        .home
                        .to_string_lossy()
                        .encode_utf16()
                        .map(|n| n.to_string())
                        .collect::<Vec<_>>()
                        .join(",");
                    writeln!(out, "$env:JAVA_HOME = -join [char[]]({home})")?;
                    writeln!(out, "$env:JDK_HOME = $env:JAVA_HOME")?;
                    out.write_all(
                        br"& {
    $bin = $env:JAVA_HOME + '\bin'
    $dirs = @($env:Path -split ';' | Where-Object { $_ -ne $bin -and $_ -ne $env:JVM_SESSION_BIN })
    $env:Path = (@($bin) + $dirs) -join ';'
    $env:JVM_SESSION_BIN = $bin
}
",
                    )?;
                    return Ok(ExitCode::SUCCESS);
                }
                item
            }
            Self::Run {
                search,
                selector,
                project,
                command,
            } => {
                let selected = match (selector, project.as_deref()) {
                    (Some(value), None) => search.select(&value)?,
                    (None, Some(dir)) => search.resolve(dir)?,
                    _ => return Err(io::Error::other("Укажите Java или проект")),
                };
                return launch(&selected, project, &command);
            }
            Self::Pin {
                search,
                selector,
                project,
                force,
            } => {
                let selected = search.select(&selector)?;
                pin(&project, &selected.home, force)?;
                selected
            }
            Self::Resolve { search, project } => search.resolve(&project)?,
            #[cfg(windows)]
            Self::Settings {
                search,
                selector,
                restore: _,
                apply,
            } => {
                let item = selector.map(|v| search.select(&v)).transpose()?;
                let plan = super::settings::change(item.as_ref(), apply)?;
                if json {
                    super::json(out, &plan)?;
                } else {
                    writeln!(out, "{plan}")?;
                }
                return Ok(ExitCode::SUCCESS);
            }
        };
        if json {
            super::json(out, &item)?;
        } else {
            writeln!(out, "{}", item.home.display())?;
        }
        Ok(ExitCode::SUCCESS)
    }
}
