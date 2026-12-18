# Changelog

All notable changes to **winux** are documented in this file.

The format follows [Keep a Changelog](https://keepachangelog.com/en/1.1.0/), and this project adheres to [Semantic Versioning](https://semver.org/spec/v2.0.0.html).

## [0.1.0] - 2026-12-18

### Added
- Standalone interactive Linux/Bash-style shell for Windows 10/11 written in Rust (`winux.exe`, no WSL required).
- REPL powered by `rustyline` with `user@host:~/dir$` prompt, persistent history (`~/.winux_history`), tab completion, ANSI colors, UTF-8 (`65001`), and `Ctrl+C`/`Ctrl+D`/`Ctrl+L`.
- Lexer & parser supporting quotes, escapes, `$VAR`/`${VAR}`/`${VAR:-default}`/`${#VAR}`, `$(...)`, backticks, unquoted globbing, redirections (`<`, `>`, `>>`, `2>`, `2>>`, `2>&1`, `&>`, `<<<`), `&&`, `||`, `;`, `&`, and scripting (`if/elif/else/fi`, `for`, `while`, `until`, functions, `.sh` scripts).
- Streaming OS pipelines (`std::io::pipe`) with worker threads and broken-pipe handling.
- 3-tier command dispatcher: built-ins, native modular Rust commands, TOML/JSON mapping table (`config/mappings.toml`), and Windows `PATH` fallback.
- File & directory commands: `ls`, `cat`, `cp`, `mv`, `rm`, `mkdir`, `rmdir`, `touch`, `find`, `stat`, `ln`, `du`, `df`, `file`, `mount`, `rename`, `chmod`, `chown`.
- Text commands: `grep`, `head`, `tail` (with live `-f`), `wc`, `sort`, `uniq`, `cut`, `tr`, `sed`, `awk`, `diff`, `tee`, `xargs`, `printf`.
- Path utilities: `basename`, `dirname`, `realpath`.
- System, process, archive & network commands: `date`, `whoami`, `hostname`, `uname`, `clear`, `sleep`, `kill`, `ps`, `top`, `free`, `sudo` (UAC), `man`/`help`, `nano`/`vim`/`vi`/`gedit` (Notepad fallback), `tar`, `zip`, `unzip`, `curl`, `wget`, `ping`.
- Package manager shim: `apt` / `apt-get` backed by `winget` with automatic `scoop` fallback and Linux package alias map.
- Custom multi-resolution application icon (`assets/winux.ico`) embedded into both `winux.exe` and `winux-setup.exe`.
- Standalone WinForms GUI installer (`winux-setup.exe`) with PATH setup, Windows Terminal profile, shortcuts, `winget` auto-install, starter `~/.winuxrc`, silent mode (`--silent`), and per-user uninstaller.
- GitHub Actions CI workflow with automated tests, installer build, and clean-machine Windows verification.

### Fixed
- Prompt cursor offset on Windows by moving ANSI coloring into `Highlighter::highlight_prompt`.
- Arrow keys printing `[D[C[A...` by disabling `ENABLE_VIRTUAL_TERMINAL_INPUT` on stdin.
- `os error 193` when launching `code` by checking `PATHEXT` extensions before extensionless files (avoiding POSIX shell scripts like VS Code's `bin/code`) and running `.cmd`/`.bat` scripts via `cmd.exe /C`.
- Bare interactive commands (`tail`, `wc`, `head`, `sort`, `uniq`, `tee`, `xargs`, `cat`, `tr`) now print `--help` usage immediately instead of blocking on stdin EOF.
- Removed noisy unconditional warning banners from `chmod` and `chown`; `chown` now delegates to `icacls /setowner`.
