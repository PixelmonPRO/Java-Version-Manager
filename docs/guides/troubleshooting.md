# Troubleshooting and FAQ

[Documentation](../README.md) · [Справка на русском](../README.md#пользователям)

## Missing Java

**Installed is empty.** Clear the search and check the filters. Press **Ctrl+6**, add the Java folder under **Folders**, then return to **Installed** with **Ctrl+1** and press **F5**. In PowerShell, check a specific folder from the extracted manager directory. Replace this example with your own path.

```powershell
.\set-java.exe list --root 'D:\Java' --json
```

**I need a new JDK.** Press **Ctrl+4**, choose a vendor, version and JDK, then press **Enter** to search online. Check the source, checksum and destination before confirming. Wait for verification and extraction after the download reaches 100%. If verification fails, stop and recheck the build and source. [Catalog and packages in Russian](../PACKAGES.md)

**Java works but the compiler is missing.** Check that you selected a JDK. A JRE can run Java applications without supplying `javac.exe`. Some shells may find a compiler from a different installation later on PATH.

## Wrong version

**JAVA_HOME looks right, but java reports another version.** Run `.\set-java.exe doctor` from the manager folder in the affected shell. Compare the first `java.exe` and `javac.exe` on PATH with the expected JDK. The **Diagnostics** tab (**Ctrl+2**) shows the manager’s view of the environment.

Existing processes keep their old environment. After changing your Windows user variables, sign out and back in, then check again. System PATH entries can still take precedence. For a single task, [open a terminal with the chosen Java](getting-started.md#open-a-terminal).

**My IDE still uses a different JDK.** Check the project SDK and the build tool’s Java settings. To inspect IntelliJ IDEA SDK tables, run `.\set-java.exe ide` without `--apply`. Close the IDE and pause settings sync before writing a specific table. [SDK tables and backups in Russian](../IDE.md)

## Recovery

| What changed? | Where to look |
| --- | --- |
| User environment | **Ctrl+7** previews the last backup. If the variables changed again outside the manager, review the differences before making further changes. |
| Managed package update | **Ctrl+5**, select the package and press **R** to review rollback to the previous build when available. |
| Managed installation moved to Trash | **Ctrl+8**, select the copy and press **Enter** to review restoration. **Delete** starts permanent deletion. Once confirmed, the manager cannot restore that copy. |

An external installation stays in place when imported. The imported copy does not receive online package updates. To try a newer build, install a separate copy from the catalog. [Update checks in Russian](../UPDATES.md)

## How do I update the manager itself?

Close the app and [verify the download](getting-started.md#choose-an-installer-or-portable-zip). If you used Setup, run the new installer and keep the same installation folder. Run the same version again to repair missing files.

For a portable copy, extract the ZIP into a separate folder. Keep the previous folder until you have tested the new build. Both 2.x builds use the same user data. Opening the previous executable leaves changes to JDKs, projects and Windows settings in place.

## What can I share in a bug report?

Include the manager version, Windows version, steps and the shortest useful error message. Replace personal paths with examples such as `D:\Java\jdk-21`. Check screenshots, `.java-version` and copied storage reports for private information. Keep complete environment dumps and settings files local.

[Report an ordinary bug](../../CONTRIBUTING.md) · [Report a security issue privately](../../SECURITY.md)
