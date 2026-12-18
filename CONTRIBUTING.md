# Contributing to winux

Thanks for your interest in contributing to **winux**!

## Development Setup
- Windows 10 or 11
- [Rust](https://rustup.rs/) (MSVC toolchain)
- Optional: .NET Framework 4.x `csc.exe` (preinstalled on Windows 10/11) and Windows SDK `rc.exe` to build the standalone installer with the embedded icon

```powershell
git clone https://github.com/pl4gu5/winux.git
cd winux
cargo test
```

## Project Layout
- `src/parser/` — tokenizer, AST, recursive-descent parser
- `src/exec/` — evaluator, streaming pipelines, 3-tier dispatcher, background jobs
- `src/builtins/` — one file per Tier 1 shell built-in
- `src/commands/` — one file per Tier 2 native command (`fs/`, `text/`, `path_util/`, `sys/`, `archive/`, `net/`)
- `config/` — default `mappings.toml` and `winuxrc.example`
- `installer/` — standalone WinForms installer (`WinuxInstaller.cs`)
- `scripts/` — `install.ps1` and `build-release.ps1`
- `assets/` — custom application icon (`winux.ico`, `winux.png`, `winux.rc`)
- `docs/` — screenshots and `commands.txt` cheatsheet
- `tests/` — parser, path/env/mapping, command, and CLI integration tests

## Adding a New Command
1. Create a new file under the matching category in `src/commands/<category>/<cmd>.rs` implementing:
   ```rust
   pub fn run(args: &[String], ctx: &mut CommandContext<'_>) -> i32
   ```
2. Support `--help` with Linux-style usage output and follow Linux exit codes and error wording.
3. If the command reads stdin with no file arguments, guard with `ctx.is_bare_interactive_stdin()` so running it bare at the prompt prints usage instead of blocking.
4. Register the command in `src/commands/<category>/mod.rs` and `REGISTRY` inside `src/commands/mod.rs`.
5. Add unit/integration tests under `tests/commands_tests.rs`.
6. Update the compatibility table in `README.md` (and `docs/commands.txt` if applicable).

## Building the Release Artifacts
```powershell
powershell -ExecutionPolicy Bypass -File scripts\build-release.ps1 -Version 0.1.0
```
Outputs land in `dist/winux-setup.exe` and `dist/winux-v0.1.0-source.zip`.

## Pull Request Checklist
- `cargo test` passes with zero errors or warnings
- New commands include `--help` and tests
- Changes stay modular and keep documented Bash deviations accurate
