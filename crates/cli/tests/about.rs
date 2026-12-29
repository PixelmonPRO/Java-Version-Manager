//! Public console and JSON contracts for the CLI's legal notices.

use java_manager_core::legal::{ATTRIBUTION, CONTACT, PROJECT, WALLETS};
use serde_json::{Value, json};
use std::{error::Error, process::Command};

type Result = std::result::Result<(), Box<dyn Error>>;
const CLI: &str = env!("CARGO_BIN_EXE_set-java");

#[test]
fn version_keeps_script_header_and_about_adds_donation_addresses() -> Result {
    for arg in ["--version", "-V", "about"] {
        let output = Command::new(CLI).arg(arg).output()?;
        assert!(output.status.success(), "{output:?}");
        assert_eq!(output.stderr, b"");
        let text = String::from_utf8(output.stdout)?;
        if arg != "about" {
            assert_eq!(
                text.lines().next(),
                Some(concat!("set-java ", env!("CARGO_PKG_VERSION")))
            );
        }
        for field in [
            ATTRIBUTION,
            "AGPL-3.0-only",
            PROJECT,
            CONTACT,
            "без каких-либо гарантий",
        ] {
            assert!(text.contains(field), "{arg} missing {field}");
        }
        for wallet in WALLETS {
            assert_eq!(text.contains(wallet.address), arg == "about", "{arg}");
        }
        assert_eq!(text.contains("JDK, JRE"), arg == "about");
        assert_eq!(text.contains("Oracle"), arg == "about");
    }
    Ok(())
}

#[test]
fn json_flags_in_either_position_produce_one_document_with_the_right_scope() -> Result {
    for arg in ["--version", "-V", "about"] {
        for args in [["--json", arg], [arg, "--json"]] {
            let output = Command::new(CLI).args(args).output()?;
            assert!(output.status.success(), "{output:?}");
            assert_eq!(output.stderr, b"");
            let document: Value = serde_json::from_slice(&output.stdout)?;
            let command = if arg == "about" { "about" } else { "--version" };
            assert_eq!(document.get("command"), Some(&json!(command)));
            assert_eq!(document.get("name"), Some(&json!("Java Version Manager")));
            assert_eq!(
                document.get("version"),
                Some(&json!(env!("CARGO_PKG_VERSION")))
            );
            assert_eq!(document.get("license"), Some(&json!("AGPL-3.0-only")));
            assert_eq!(document.get("attribution"), Some(&json!(ATTRIBUTION)));
            assert_eq!(document.get("source"), Some(&json!(PROJECT)));
            assert_eq!(document.get("contact"), Some(&json!(CONTACT)));
            assert_eq!(document.get("language"), Some(&json!("ru")));
            let notice = document
                .get("notice")
                .and_then(Value::as_str)
                .ok_or("missing notice")?;
            assert!(notice.contains("без каких-либо гарантий"));
            if arg == "about" {
                let java = document
                    .get("java_distributions")
                    .and_then(Value::as_str)
                    .ok_or("missing Java rights notice")?;
                assert!(java.contains("правообладателям") && java.contains("Oracle"));
            } else {
                assert!(document.get("java_distributions").is_none());
            }
            let wallets = (arg == "about")
                .then(|| json!(WALLETS.map(|w| json!({"network":w.network,"address":w.address}))));
            assert_eq!(document.get("wallets"), wallets.as_ref());
        }
    }
    Ok(())
}

#[test]
fn extra_arguments_are_usage_errors_for_both_notices() -> Result {
    for args in [
        ["--version", "extra"],
        ["-V", "--root"],
        ["about", "--version"],
        ["about", "--apply"],
        ["about", "extra"],
    ] {
        let output = Command::new(CLI).args(args).output()?;
        assert_eq!(output.status.code(), Some(2), "{args:?}");
        assert_eq!(output.stdout, b"");
    }
    Ok(())
}
