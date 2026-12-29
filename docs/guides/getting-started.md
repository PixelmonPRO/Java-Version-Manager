# Try a JDK on Windows x64

[Documentation](../README.md) · [Первый запуск на русском](../../packaging/windows/START-RU.txt)

Start with a separate terminal. Closing it ends the session and leaves the Java selection in your other windows unchanged.

## Choose an installer or portable ZIP

For an official release, you can also check the file against the build workflow and the published release using [GitHub CLI](https://cli.github.com/manual/gh_attestation_verify). Run these commands in the download folder after publication. Substitute the portable ZIP name if needed. Stop if verification fails.

```powershell
$repo = 'PixelmonPRO/Java-Version-Manager'
$file = 'Java-Version-Manager-2.0.0-setup-x64.exe'
gh attestation verify $file --repo $repo --source-ref refs/tags/v2.0.0 --signer-workflow "$repo/.github/workflows/build.yml"
gh release verify-asset v2.0.0 $file --repo $repo
```

The executables have no Authenticode signature. Get the Windows x64 installer or ZIP with its matching `.sha256` file from a source you trust. SHA-256 checks that the archive matches the checksum. It cannot identify the publisher. If SmartScreen warns you, stop and check the source.

Before extracting or running anything, open Windows PowerShell 5.1 or PowerShell 7 in the folder containing both files. For the portable ZIP, paste the entire block. For the installer, first replace the filename on the `$zip` line with `Java-Version-Manager-2.0.0-setup-x64.exe`.

```powershell
& {
$zip = 'Java-Version-Manager-2.0.0-windows-x64.zip'
$line = Get-Content -LiteralPath "$zip.sha256" -Raw -ErrorAction Stop
$hash = (Get-FileHash -LiteralPath $zip -Algorithm SHA256 -ErrorAction Stop).Hash
$name = [regex]::Escape($zip)
if (!$line -or !$hash -or $line -cnotmatch "\A(?i:$hash)  $name(\r?\n)?\z") {
    throw 'SHA-256 or filename mismatch'
}
"SHA-256 OK  $zip"
}
```

**Continue only if you see `SHA-256 OK` followed by the full download name.** If either file is missing or the name or checksum differs, stop and download both files again from a trusted source.

**Installer.** Choose an empty folder for the current Windows account. The Start menu shortcut is selected by default. Desktop and command prompt shortcuts are optional. Setup leaves Java installations and environment variables untouched. Run it again to repair program files or run a newer installer to upgrade. Remove it from **Settings → Apps → Installed apps** in Windows. Your settings and JDKs are kept.

**Portable.** Extract the whole ZIP into a new folder only you can write to. Keep Java Version Manager 1.x for PowerShell in its own folder. Extraction leaves your PATH unchanged.

## Open a terminal

1. Open `java-manager.exe`. To change the display language, press **Ctrl+6** and select **English** on the General tab.
2. Press **Ctrl+1** to open **Installed**. Search with **Ctrl+F** or rescan with **F5**. If the list is empty, [add a search folder or find a new build](troubleshooting.md#missing-java).
3. Select a trusted JDK and check its path. Press **Ctrl+Enter** in the list to open a new terminal.
4. Run `java -version` in that terminal. Compare the version with the selected row. For a JDK, also check `javac -version`.

## Choose the scope

| Scope | Action | What persists |
| --- | --- | --- |
| One command | Use `run` as shown below | Only the child process and its descendants get the selection. |
| One terminal | **Ctrl+Enter** in Installed | The terminal and its children keep the selection until closed. |
| One project | **Ctrl+3**, choose the folder and review the JDK before saving | The project’s `.java-version` stores a local path. Check it before sharing. |
| Windows account | **Ctrl+E** for environment variables or **Ctrl+P** for user PATH only | The confirmed change affects future sessions. [Check PATH order and recovery options](troubleshooting.md#wrong-version). |

In a change preview, **Ctrl+Enter** confirms the plan. Press **Esc** to leave it unchanged.

## Run from PowerShell

Open PowerShell in the folder containing `set-java.exe`. For a default installation, run `Set-Location -LiteralPath "$env:LOCALAPPDATA\Programs\Java Version Manager"`. Using the explicit path avoids picking up an older wrapper.

```powershell
.\set-java.exe list
.\set-java.exe doctor
```

`list` finds local installations. `doctor` checks the current environment and returns 0 if it finds no issues. If it returns 1, read the findings and check `JAVA_HOME` and `PATH` in this PowerShell window.

If exactly one trusted Java 21 installation matches, try

```powershell
.\set-java.exe run 21 -- java -version
```

If several match, replace `21` with a quoted installation path such as `'D:\Java\jdk-21'`. For a project with a `.java-version` file, replace the example folder below with a trusted project. Check the path returned by the first command before running the second. The CLI command `pin` writes the project file immediately.

```powershell
.\set-java.exe resolve --project 'D:\Work\demo' --json
.\set-java.exe run --project 'D:\Work\demo' -- java -version
```

## Preview a restore or installation

Use the first command to review the previous Windows user settings. It needs a backup created by the manager. The second command displays the installation options. The third requests a Temurin JDK 21 plan from the catalog and shows the destination.

```powershell
.\set-java.exe settings --restore
.\set-java.exe install --help
.\set-java.exe install work --vendor temurin --version 21 --kind jdk
```

These commands do not save environment variables or install a package. Only add `--apply` to a restore or install command after reviewing its plan. A successful restore consumes the backup. Restoring user variables cannot override an earlier system PATH entry.

[Command reference in Russian](../ACTIVATION.md) · [Troubleshooting and FAQ](troubleshooting.md)
