<p align="center">
  <img src="assets/winux.png" alt="winux icon" width="96" />
</p>

<h1 align="center">winux — LinuxShell for Windows</h1>

<p align="center">
  <a href="https://github.com/pl4gu5/winux/actions/workflows/ci.yml"><img src="https://github.com/pl4gu5/winux/actions/workflows/ci.yml/badge.svg" alt="CI" /></a>
  <a href="https://github.com/pl4gu5/winux/releases/latest"><img src="https://img.shields.io/github/v/release/pl4gu5/winux?color=22c55e" alt="Latest Release" /></a>
  <a href="LICENSE"><img src="https://img.shields.io/badge/license-MIT-blue.svg" alt="MIT License" /></a>
  <img src="https://img.shields.io/badge/platform-Windows%2010%20%7C%2011-0078D6.svg" alt="Windows 10/11" />
  <img src="https://img.shields.io/badge/built%20with-Rust-orange.svg" alt="Built with Rust" />
</p>

A standalone, single-executable interactive shell for Windows 10/11 that runs standard Linux/Bash commands natively—no WSL, no Cygwin, no MSYS2, and no admin rights required for normal use.

```text
user@WIN-PC:~/projects$ ls -la
user@WIN-PC:~/projects$ cat app.log | grep -i error | wc -l
user@WIN-PC:~/projects$ rm -rf build/
user@WIN-PC:~/projects$ for f in *.txt; do echo "found: $f"; done
```

---

## Screenshots

### File & System Commands
![winux File and System Commands](docs/screenshots/demo-system-files.png)

### Streaming Pipes, Text Tools & Scripting
![winux Pipes, Text and Scripting](docs/screenshots/demo-pipes-scripting.png)

### Package Management (`apt` → `winget`/`scoop`) & Built-in Help
![winux apt and Built-in Help](docs/screenshots/demo-apt-help.png)

---

## Quick Start

### Download Prebuilt Release (Easiest)
Download from the **[Latest GitHub Release](https://github.com/pl4gu5/winux/releases/latest)**:
- **`winux-setup.exe`** — standalone GUI installer (no admin rights required) with custom icon, user `PATH` setup, Windows Terminal profile, Desktop/Start Menu shortcuts, starter `~/.winuxrc`, and automatic `winget` check/install for `apt`. (Supports silent install via `winux-setup.exe --silent`.)
- **`winux-v0.1.0-source.zip`** — clean source archive.

### Clone & Build from Source
```powershell
git clone https://github.com/pl4gu5/winux.git
cd winux
cargo build --release
```
The standalone single-file executable is produced at `target\release\winux.exe` (~4.5 MB, no runtime required).

### Install (PATH + `winget` + Windows Terminal Profile)
```powershell
powershell -ExecutionPolicy Bypass -File scripts\install.ps1 -CreateRc
```

What `install.ps1` does:
- Copies `winux.exe` to `%LOCALAPPDATA%\Programs\winux` (override with `-InstallDir <path>`)
- Adds it to your user `PATH`
- Copies default `config\mappings.toml` to `~/.config/winux/mappings.toml`
- Checks for **`winget`** (Microsoft App Installer) and installs it automatically from `https://aka.ms/getwinget` if missing (so `apt` works out of the box)
- Optionally creates a starter `~/.winuxrc` with common aliases (`-CreateRc`)
- Optionally registers a **`winux`** profile in Windows Terminal (skip with `-SkipTerminalProfile`)

### Usage Modes
- `winux` — interactive REPL (`user@host:~/dir$`) with history, tab completion, colors, Ctrl+C/D/L
- `winux -c "cmd1 | cmd2"` — execute a command string and exit
- `winux script.sh arg1 arg2` — execute a `.sh` script file
- Pipe stdin into `winux` to execute non-interactively

---

## Architecture

1. **REPL (`src/repl.rs`, `src/completion.rs`)**: `rustyline`-powered prompt showing `user@host:~/dir$` (green/red `$` for last exit code), persistent history (`~/.winux_history`), tab completion (built-ins, native commands, aliases, functions, mapped commands, `PATH` executables, and Linux-style paths), multiline compound-block continuation, `Ctrl+C`, `Ctrl+D`, and `Ctrl+L`.
2. **Parser (`src/parser/`)**: Lexer + recursive-descent parser supporting single/double quotes, backslash escapes (while preserving Windows backslashes in unquoted paths like `C:\Users\me`), `$VAR`/`${VAR}`/`${VAR:-default}`/`${#VAR}`/`$?`/`$$`/`$#`/`$0..$9`/`$@`, `$(...)` and backtick command substitution, unquoted-only globbing (`*`, `?`, `[a-z]`, `[!a-z]`), operators (`|`, `>`, `>>`, `<`, `2>`, `2>>`, `2>&1`, `&>`, `<<<`, `&&`, `||`, `;`, `&`), and scripting (`if/elif/else/fi`, `for`, `while`, `until`, functions).
3. **Streaming Execution Engine (`src/exec/`)**: Real OS pipes (`std::io::pipe`) connecting worker threads for in-process commands and child processes so large files and `tail -f` stream with backpressure without buffering full output. Broken pipes stop upstream producers cleanly.
4. **Three-Tier Dispatcher**:
   - **Tier 1 (Built-ins)**: run in-process on the shell thread (`cd`, `pwd`, `export`, `unset`, `alias`, `unalias`, `source`, `.`, `exit`, `history`, `echo`, `type`, `which`, `set`, `env`, `jobs`, `fg`, `bg`, `test`, `[`, `true`, `false`, `return`, `break`, `continue`, `shift`).
   - **Tier 2 (Native Commands)**: one module per command under `src/commands/` reproducing Linux flags, `--help`, exit codes, and error wording (never shelling out to `cmd`).
   - **Tier 2b (Data-driven Mapping Table)**: `config/mappings.toml` (overridable/extensible via `~/.config/winux/mappings.toml` or `.json`) maps simple cases with explicit flag translation (`ifconfig` → `ipconfig`, `ip`, `traceroute` → `tracert`, `nslookup`, `netstat`, `open`, `xdg-open`, `pbcopy`, `arp`, `route`).
   - **Tier 3 (PATH Fallback)**: executes Windows `.exe`/`.cmd`/`.bat`/`.ps1` found via `PATHEXT` (translating `/c/...` and `~/...` args without mangling Windows flags like `/s` or `/c`). Prints `bash: <cmd>: command not found` (exit code 127) on miss.
5. **Path & Env Layer (`src/path.rs`, `src/env.rs`)**: Accepts `/c/...`, `/mnt/c/...`, `~/...`, and `C:\...`; displays Linux paths in prompt and `pwd`; exposes `$HOME`, `$USER`, `$HOSTNAME`, `$PWD`, `$OLDPWD`, and `:`-separated `$PATH` (translated back to `;`-separated Windows paths for external children).
6. **Terminal (`src/terminal.rs`)**: Enables Windows virtual terminal processing (ANSI colors) and UTF-8 code page `65001` at startup, installs a `Ctrl+C` console handler, and invokes UAC (`ShellExecuteW("runas")`) for `sudo`.

---

## Configuration

- **`~/.winuxrc`** — sourced at startup for aliases, exports, functions, and shell options. See [`config/winuxrc.example`](config/winuxrc.example).
- **`~/.config/winux/mappings.toml`** (or `.json`) — extend or override Windows command/flag mappings. See [`config/mappings.toml`](config/mappings.toml).
- **`NO_COLOR`** — disables ANSI colors automatically when set or when stdout is not a TTY.

---

## Command Compatibility Table

Status legend: **Implemented** (native, common flags + `--help`), **Partial** (practical subset or Windows-emulated), **Mapped** (delegated via `mappings.toml`), **Not supported**.

### Built-ins (Tier 1)
| Command | Status | Notes |
|---|---|---|
| `cd`, `pwd` | Implemented | Supports `~`, `-` (`$OLDPWD`), `/c/...`, `/mnt/c/...`, `C:\...` |
| `export`, `unset`, `env`, `set` | Implemented | Supports `-e`, `-x`, `-u`, `-n`, `-i`, `-u NAME`, positional args |
| `alias`, `unalias` | Implemented | Full expansion including chained/complex aliases |
| `source` / `.` | Implemented | Supports positional arguments and `return` |
| `exit`, `return`, `break`, `continue`, `shift` | Implemented | Numeric exit codes (`$?`) |
| `echo` | Implemented | `-n`, `-e`, `-E`, escape sequences (`\n`, `\t`, `\xNN`, `\0NNN`, `\c`) |
| `history` | Implemented | `-c`, optional count `N`; persisted in `~/.winux_history` |
| `type`, `which` | Implemented | Checks alias → function → built-in → native → mapped → `PATH` |
| `jobs`, `fg`, `bg` | Partial | Tracks thread/process background jobs (`&`); no POSIX `Ctrl+Z` suspend |
| `test` / `[` | Implemented | `-e`, `-f`, `-d`, `-L`, `-r`, `-w`, `-x`, `-s`, `-z`, `-n`, `=`, `!=`, `-eq/-ne/-lt/-le/-gt/-ge`, `!`, `-a`, `-o` |
| `true`, `false` | Implemented | Exit codes `0` and `1` |

### File & Directory Commands
| Command | Status | Flags / Notes |
|---|---|---|
| `ls` | Implemented | `-l -a -A -h -R -t -S -r -1 -d --color[=WHEN]` |
| `cat` | Implemented | `-n -b -s -E -T -A`; streaming binary-safe pass-through |
| `cp` | Implemented | `-r/-R -v -f -n` |
| `mv` | Implemented | `-v -f -n`; cross-drive copy+delete fallback |
| `rm` | Implemented | `-r/-R -f -v -d`; guards against deleting `/` or `C:\` |
| `mkdir`, `rmdir` | Implemented | `-p -v` |
| `touch` | Implemented | `-c`; updates mtime on existing files |
| `find` | Implemented | `-name -iname -type -size -mtime -maxdepth -mindepth -delete -exec ... ; -print` |
| `stat` | Implemented | Default Linux-style output + `-c`/`--format` (`%s %n %F %a %A %Y %X`) |
| `ln` | Partial | Hard links + `-s` symlinks (Windows Developer Mode/admin required for `-s`), `-f -v` |
| `du` | Implemented | `-h -s -c -a -d/--max-depth` |
| `df` | Implemented | `-h -T` (via `sysinfo`) |
| `chmod` | Partial | Toggles Windows read-only attribute (`+w`/`-w`, octal `444`/`644`/`755`); `-R -v` |
| `chown` | Partial | Runs `icacls /setowner` (`-R -v`); NTFS ownership changes typically require `sudo` |
| `file`, `rename`, `mount` | Implemented | Magic-byte type detection, `rename` (`expr rep file` & `s/pat/rep/`), `mount` lists drives |
| `basename`, `dirname`, `realpath` | Implemented | Suffix stripping, forward-slash normalization, canonical paths |

### Text Processing Commands
| Command | Status | Flags / Notes |
|---|---|---|
| `grep` | Implemented | `-i -r/-R -n -v -c -E -F -l -w -o -q -e --color[=WHEN]`; streaming |
| `head` | Implemented | `-n -c -q -v`, legacy `-N`; streaming |
| `tail` | Implemented | `-n` (incl. `+N`), `-c`, `-f`/`-F` (live follow + truncate detection), `-q -v` |
| `wc` | Implemented | `-l -w -c -m`; multi-file totals |
| `sort` | Implemented | `-r -n -u -f -k -t` |
| `uniq` | Implemented | `-c -d -u -i` |
| `cut` | Implemented | `-d -f -c -s` (lists & ranges like `1,3-5`) |
| `tr` | Implemented | `-d -s -c`, ranges (`a-z`), classes (`[:upper:]`, `[:lower:]`, `[:digit:]`, etc.) |
| `sed` | Partial | `-n -i -e -E`: `s/pat/rep/[gip]`, `/pat/d`, `/pat/p`, `Nd`, `Np` |
| `awk` | Partial | `-F`, `BEGIN`/`END`, `/regex/`, `{print $1, $2, $0, NR, NF, "lit"}` |
| `diff` | Implemented | `-u` (default unified), `-q`, `-i`, ANSI colors when TTY |
| `tee` | Implemented | `-a`; streaming |
| `xargs` | Implemented | `-n -I -0 -r` |
| `printf` | Implemented | `%s %d %i %u %x %X %o %f %c %%` with width/precision and escape sequences |

### System, Process, Archive & Network Commands
| Command | Status | Flags / Notes |
|---|---|---|
| `date` | Implemented | `-u`, `+FORMAT` (strftime) |
| `whoami`, `hostname` | Implemented | Native env/system lookup |
| `uname` | Implemented | `-a -s -n -r -v -m -o` |
| `clear` | Implemented | ANSI clear screen + scrollback |
| `sleep` | Implemented | Supports `s`/`m`/`h`/`d` suffixes, interruptible by `Ctrl+C` |
| `ps` | Implemented | Default + `-e`/`-A`/`-f`/`aux` via `sysinfo` |
| `top` | Partial | Simplified snapshot/loop view (`-b`, `-n N`) |
| `kill` | Implemented | `-l`, `-9`/PID termination via `sysinfo` |
| `free` | Implemented | `-h -m -g` |
| `sudo` | Partial | Triggers Windows UAC (`ShellExecuteW("runas")`); opens elevated console |
| `man`, `help` | Implemented | Lists commands or prints `<cmd> --help` |
| `nano`, `vim`, `vi`, `gedit` | Implemented | Launches installed `nano`/`vim`/`nvim`/`vi`/`gedit`, else `notepad.exe` |
| `apt`, `apt-get` | Implemented | Windows package manager shim: `winget` with automatic `scoop` fallback + Linux name mapping |
| `tar` | Implemented | `-c -x -t -z -f -C -v` (`.tar`, `.tar.gz`, `.tgz`) |
| `zip`, `unzip` | Implemented | `zip -r -q`; `unzip -l -d -q` |
| `curl` | Partial | `-s -i -I -L -o -X -H -d` (pure-Rust HTTP/HTTPS via `ureq`) |
| `wget` | Partial | `-O -q` (basic HTTP/HTTPS downloader) |
| `ping` | Mapped/Wrapped | Translates `-c` → `-n`, `-W` → `-w`, `-s` → `-l` for `ping.exe` |
| `ifconfig`, `ip` | Mapped | `mappings.toml` → `ipconfig` |
| `traceroute`, `nslookup`, `netstat`, `arp`, `route` | Mapped | `mappings.toml` → Windows equivalents |
| `open`, `xdg-open`, `pbcopy` | Mapped | `cmd /c start`, `clip` |

### Not Supported (by design)
- Kernel/Unix-only tools: `fork`, `strace`, `systemctl`, `mount`, `iptables`, `cron`, `chroot`, `dd`, `fdisk`, `lsof`, `apt`/`yum`
- Full POSIX job suspension (`Ctrl+Z` / `SIGTSTP`)
- Advanced Bash features: arrays, associative arrays, `[[ ... ]]`, `case ... esac`, arithmetic `$((...))`, here-documents (`<<EOF`), process substitution (`<(...)`), `trap`

---

## Documented Deviations from Real Bash

1. **No `fork()`/`exec()`**: Subshells `(...)`, command substitutions `$(...)`, and pipeline stages run on OS threads with cloned `ShellState` rather than forked processes.
2. **File permissions & ownership**: Windows NTFS ACLs do not map cleanly to Unix `rwx`/UID/GID bits. `chmod` toggles the read-only attribute and warns; `chown` prints a warning and exits `0`.
3. **Symbolic links**: `ln -s` requires Windows Developer Mode or administrator rights (otherwise prints a clear error explaining how to enable it).
4. **Case-insensitivity**: NTFS is case-insensitive by default; globbing and tab completion match case-insensitively. (`find -name` stays case-sensitive while `-iname` is case-insensitive.)
5. **Windows backslashes**: Unescaped backslashes before ordinary characters (e.g. `C:\Users\me`) are preserved so Windows paths work seamlessly without double-escaping.
6. **`sudo`**: Windows UAC cannot elevate a child process inline inside an un-elevated terminal; `sudo` launches a new elevated window via `ShellExecuteW("runas")`.
7. **Command subsets**: `sed`, `awk`, `tar`, `curl`, `wget`, and `top` implement the practical everyday subsets rather than full GNU feature parity.

---

### `apt` → `winget` (with `scoop` fallback)
`winux` includes a Linux-style `apt` / `apt-get` shim backed by **`winget`** (with automatic fallback to **`scoop`** if installed):
```bash
apt install nano jq ripgrep      # installs native Windows builds via winget/scoop
apt search ffmpeg
apt update
apt upgrade -y
apt list --upgradable
apt remove nano
```
Common Linux package names (like `nano`, `vim`, `neovim`, `jq`, `ripgrep`, `fd`, `bat`, `fzf`, `htop`, `ffmpeg`, `python3`, `nodejs`, `build-essential`, `7zip`, etc.) are automatically mapped to exact `winget` IDs and `scoop` package names.

---

## Full Command Reference File

See [`docs/commands.txt`](docs/commands.txt) for a complete plain-text cheatsheet comparing Linux commands to their Windows CMD, PowerShell, and `winux` equivalents.

---

## Testing

```powershell
cargo test
```

Tests live under `tests/`:
- `parser_tests.rs` — tokenizer, quotes, escapes, operators, variables, `$(...)`, AST & control flow
- `path_tests.rs` — `/c/` & `/mnt/c/` ↔ `C:\`, `~`, prompt formatting, external arg heuristics, globs, `$PATH` roundtrip, `mappings.toml`
- `commands_tests.rs` — file, text, pipeline, path, system, archive (`tar.gz`/`zip`), scripting, exit codes, redirections, permission warnings
- `integration_tests.rs` — end-to-end execution of `winux.exe -c`, `.sh` scripts, exit code `127`, `--version`/`--help`

Every push to `main` also runs a **clean-machine verification job** on a fresh `windows-latest` GitHub Actions runner (no repo checkout, no Rust toolchain) that installs `winux-setup.exe --silent`, checks all installed files/shortcuts/`PATH`/registry entries, exercises the command matrix, and verifies clean uninstallation.

---

## Contributing, Changelog & License

- [CONTRIBUTING.md](CONTRIBUTING.md) — development setup, adding new commands, PR checklist
- [CHANGELOG.md](CHANGELOG.md) — version history
- [SECURITY.md](SECURITY.md) — vulnerability reporting policy
- [LICENSE](LICENSE) — MIT License © 2026 Mohamed A. Rahman (pl4gu5)
