# Contributing to Java Version Manager

## Report a problem or propose a change

Search [existing issues](https://github.com/PixelmonPRO/Java-Version-Manager/issues) first. Use the [bug report or feature request form](https://github.com/PixelmonPRO/Java-Version-Manager/issues/new/choose) for public discussion. For a possible vulnerability, follow the [private reporting instructions](SECURITY.md).

For a bug, include the exact manager version, Windows version, steps, expected result and observed result. Distinguish the desktop app, CLI and PowerShell 1.x. Replace personal paths with examples such as `D:\Java\jdk-21` and review screenshots before sharing them. For a feature, describe the task and how you would check the outcome.

## Prepare a pull request

- Follow the [code of conduct](CODE_OF_CONDUCT.md) and review the [contributor licence agreement](#contributor-licence-agreement).
- Keep the change focused. The [development guide](docs/guides/development.md) covers the Windows toolchain, Rust workspace, formatting, tests, Clippy and localization. [PowerShell 1.x](https://github.com/PixelmonPRO/Java-Version-Manager/tree/archive/1.x) is archived. Changes to `main` should target 2.x.
- For a fix, include a test that reproduces the issue when practical. For visible changes, check the affected languages, light and dark themes, and keyboard navigation.
- Describe the outcome and any compatibility impact. List commands and manual checks with their results. Identify anything untested and link the relevant issue.

## Licence checks

Run `reuse lint` and `pwsh -NoProfile -File scripts/check-licences.ps1`. Add `-Exe target/release/set-java.exe` to the second command to compare CLI output with the project documents. Record file-specific exceptions in [REUSE.toml](REUSE.toml).

When changing a dependency, check the locked graph with cargo-deny and regenerate the Windows notices with cargo-about. See the [Windows build instructions](docs/RELEASE.md) for versions and packaging checks. Identify any third-party material and its licence separately. [Java distributions](JAVA-DISTRIBUTIONS.txt) have their own terms.

## Contributor licence agreement

Read the [manager licence](LICENSE), [additional terms](ADDITIONAL-TERMS.txt) and [individual contributor agreement](CLA.md). For your first contribution under your own rights, post the exact signature comment from CLA.md in the pull request. The maintainer verifies the signature before accepting contributions.

If another party holds rights in the work, obtain permission or arrange an [entity agreement](CLA-ENTITY.md) before submitting it. Follow the agreement’s email instructions for the signed document and list of contributors. Keep signed forms out of public threads.

Send licensing questions to [articuno.develop@gmail.com](mailto:articuno.develop@gmail.com).
