use super::Cli;
use clap::Parser;
use std::{env, ffi::OsString};

#[derive(Parser)]
#[command(about = "Каталог или план установки Java в формате команд v1")]
struct Request {
    #[arg(value_parser=clap::value_parser!(u16).range(8..))]
    version: u16,
    #[arg(long,default_value="temurin",value_parser=provider)]
    provider: String,
    #[arg(long)]
    json: bool,
}

fn provider(value: &str) -> Result<String, String> {
    [
        ("Eclipse Adoptium (Temurin)", "temurin"),
        ("Azul Zulu", "zulu"),
        ("Amazon Corretto", "corretto"),
        ("BellSoft Liberica", "liberica"),
        ("Oracle GraalVM (for JDK 17+)", "graalvm"),
        ("GraalVM Community (Legacy)", "graalvm-ce"),
        ("PRO-Java", "pro-java"),
    ]
    .into_iter()
    .find(|(label, id)| value.eq_ignore_ascii_case(label) || value.eq_ignore_ascii_case(id))
    .map(|(_, id)| id.to_owned())
    .ok_or_else(|| format!("Неизвестный поставщик Java: {value}"))
}

impl Cli {
    pub(super) fn parse_compatible() -> Self {
        let mut args: Vec<_> = env::args_os().collect();
        let Some((index, flag)) = args
            .iter_mut()
            .enumerate()
            .skip(1)
            .find(|(_, arg)| *arg != "--json")
        else {
            return Self::parse_from(args);
        };
        let Some(action) = flag.to_str().map(str::to_ascii_lowercase) else {
            return Self::parse_from(args);
        };
        match action.as_str() {
            "-switch" | "--switch" => {
                *flag = OsString::from("legacy-switch");
                Self::parse_from(args)
            }
            "-list" | "--list" | "-install" | "--install" => {
                args.remove(index);
                for arg in args.iter_mut().skip(1) {
                    if arg.eq_ignore_ascii_case("-provider")
                        || arg.eq_ignore_ascii_case("--provider")
                    {
                        *arg = OsString::from("--provider");
                    }
                }
                let req = Request::parse_from(args);
                let version = req.version.to_string();
                let id = format!("{}-{version}", req.provider);
                let mut command = vec!["set-java"];
                if action.ends_with("install") {
                    command.extend(["install", &id]);
                } else {
                    command.push("catalog");
                }
                command.extend(["--vendor", &req.provider, "--version", &version]);
                if req.json {
                    command.push("--json");
                }
                Self::parse_from(command)
            }
            _ => Self::parse_from(args),
        }
    }
}
