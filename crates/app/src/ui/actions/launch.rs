use crate::ui::settings::Terminal;
use java_manager_core::i18n::text;
use std::{io, path::Path};
#[cfg(windows)]
use std::{path::PathBuf, process::Command};

#[cfg(windows)]
fn windows_root() -> io::Result<PathBuf> {
    std::env::var_os("SystemRoot")
        .map(PathBuf::from)
        .ok_or_else(|| io::Error::new(io::ErrorKind::NotFound, text::no_system_root()))
}

#[cfg(windows)]
pub(super) fn advanced_settings() -> io::Result<()> {
    Command::new(windows_root()?.join("System32/SystemPropertiesAdvanced.exe"))
        .spawn()
        .map(|_| ())
}

#[cfg(not(windows))]
pub(super) fn advanced_settings() -> io::Result<()> {
    Err(io::Error::new(
        io::ErrorKind::Unsupported,
        text::windows_required(),
    ))
}

#[cfg(windows)]
pub(super) fn launch(home: &Path, terminal: Option<Terminal>) -> io::Result<String> {
    use std::os::windows::process::CommandExt as _;
    const CREATE_NO_WINDOW: u32 = 0x0800_0000;
    let windows = windows_root()?;
    if !home.is_dir() {
        return Err(io::Error::new(io::ErrorKind::NotFound, text::folder_gone()));
    }
    if let Some(terminal) = terminal {
        let mut command = Command::new(windows.join("System32").join("cmd.exe"));
        java_manager_core::activate(&mut command, home)?;

        // Keep native separators above: cmd interprets /cmd.exe as a /C switch.
        // START allocates console handles independently of the GUI's redirected streams.
        command
            .raw_arg(match terminal {
                Terminal::Cmd => r#"/D /S /C "start "Java Version Manager" /wait "%SystemRoot%\System32\cmd.exe" /D""#,
                Terminal::PowerShell => r#"/D /S /C "start "Java Version Manager" /wait "%SystemRoot%\System32\WindowsPowerShell\v1.0\powershell.exe" -NoLogo -NoProfile -NoExit""#,
            })
            .creation_flags(CREATE_NO_WINDOW)
            .spawn()?;
        Ok(text::terminal_selected().into())
    } else {
        Command::new(windows.join("explorer.exe"))
            .arg(home)
            .spawn()?;
        Ok(text::folder_opened().into())
    }
}

#[cfg(not(windows))]
pub(super) fn launch(_: &Path, _: Option<Terminal>) -> io::Result<String> {
    Err(io::Error::new(
        io::ErrorKind::Unsupported,
        text::windows_required(),
    ))
}
