# Developing Java Version Manager

[Documentation](../README.md) · [Contributing](../../CONTRIBUTING.md) · [Сборка и выпуск на русском](../RELEASE.md)

## Architecture

The 2.x Cargo workspace produces two Windows executables. Both depend on the same Java selection and package libraries.

| Workspace member | Responsibility | Where to start |
| --- | --- | --- |
| [java-manager](../../crates/app/src/ui.rs) | Desktop window, keyboard actions, previews and progress | [Settings](../../crates/app/src/ui/settings.rs) · [Updates](../../crates/app/src/ui/updates.rs) |
| [set-java](../../crates/cli/src/main.rs) | Command parsing, text and JSON output, process exit status | [Command and project selection](../../crates/cli/src/activation.rs) · [IDE integration](../../crates/cli/src/ide.rs) |
| [java-manager-core](../../crates/core/src/lib.rs) | Local inventory, selection, environment diagnostics and translations | [Inventory](../../crates/core/src/inventory.rs) · [Selection](../../crates/core/src/selection.rs) |
| [java-manager-packages](../../crates/packages/src/lib.rs) | Catalog lookups, archive checks and managed installations | [Catalog](../../crates/packages/src/commands/catalog.rs) · [Archives](../../crates/packages/src/commands/archive.rs) · [Storage](../../crates/packages/src/commands/manage.rs) |

For a selection bug, compare the requested folder or version with the inventory first. If both interfaces select the same wrong path, trace the selector in core. For a package change, test the preview, the confirmed operation and the case where the target changes between them. Use disposable directories and synthetic test data.

The [PowerShell 1.x source](https://github.com/PixelmonPRO/Java-Version-Manager/tree/archive/1.x) is archived at v1.1.5. Keep `version.json` pinned to its release for existing clients. The [archive guide](../legacy/README.md) covers the old installer and licence.

## Build and test

Use Windows x64 with the Rust `x86_64-pc-windows-msvc` toolchain, C++ build tools, Windows SDK resource compiler and PowerShell 7.4 or later. Run these commands from the repository root.

```powershell
cargo build --workspace --locked
cargo fmt --all -- --check
cargo test --workspace --locked
cargo clippy --workspace --all-targets --all-features --locked
```

With Cargo’s default target directory, run `.\target\debug\set-java.exe --help` to check the command list. The desktop executable is `target\debug\java-manager.exe`. For manual tests involving saved preferences, use a separate Windows test account. The GUI stores settings in `%LOCALAPPDATA%\JavaVersionManager\settings.json`.

Before distributing a build, follow the [licence checks](../../CONTRIBUTING.md#licence-checks) and [Windows packaging procedure](../RELEASE.md). The latter covers the dependency tools, portable ZIP, source ZIP, Inno Setup installer and their checksums.

## Localization

Edit [the message catalogs](../../crates/core/locales/) in UTF-8. The [build script](../../crates/core/build.rs) uses `ru.json` as the reference for keys and function arguments. The other catalogs are `en`, `de`, `es`, `fr`, `pt-BR` and `zh-CN`.

1. For a wording fix, change the value in the affected language. For a new message, add the same unique key to all seven files.
2. Keep named parameters such as `{path}` exactly once per translation. Their order may change. Empty strings, duplicate keys and mismatched parameters fail the build.
3. Run `cargo test -p java-manager-core --locked` and rebuild the desktop app. Messages are compiled into the application.
4. Open **Settings** with **Ctrl+6**. On **General**, cycle languages with **Ctrl+G**. Check the changed message in context, including long paths and narrow windows. Verify **Match Windows** separately.

The display language leaves CLI output and JSON field names unchanged. See [language selection](../../crates/core/src/i18n.rs) and the [Russian settings guide](../SETTINGS.md#язык-интерфейса).
