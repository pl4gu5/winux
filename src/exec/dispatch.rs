use std::collections::BTreeMap;
use std::io::{self, Read, Write};
use std::path::{Path, PathBuf};
use std::process::{Command as ProcCommand, Stdio};
use std::sync::atomic::AtomicBool;
use std::sync::Arc;

use crate::builtins;
use crate::commands::{self, CommandContext};
use crate::env::{env_for_child, linux_path_to_windows};
use crate::mappings::MappingTable;
use crate::path::translate_arg_for_external;
use crate::state::ShellState;

/// Looks up an executable name on the Windows PATH using PATHEXT.
pub fn find_on_path(cmd: &str, env: &BTreeMap<String, String>, cwd: &Path, home: &str) -> Option<PathBuf> {
    // If the command contains a slash or drive letter, check directly
    if cmd.contains('/') || cmd.contains('\\') || (cmd.len() >= 2 && cmd.as_bytes()[1] == b':') {
        let p = crate::path::to_windows_path(cmd, cwd, home);
        if p.is_file() {
            return Some(p);
        }
        for ext in pathext_list(env) {
            let candidate = PathBuf::from(format!("{}{}", p.to_string_lossy(), ext));
            if candidate.is_file() {
                return Some(candidate);
            }
        }
        return None;
    }

    let path_var = crate::env::get_env(env, "PATH").unwrap_or("");
    let win_path = linux_path_to_windows(path_var, cwd, home);
    let exts = pathext_list(env);

    for dir in win_path.split(';').filter(|d| !d.is_empty()) {
        let dir_path = Path::new(dir);
        let lower = cmd.to_lowercase();
        let has_known_ext = exts.iter().any(|e| lower.ends_with(&e.to_lowercase()));

        if has_known_ext {
            let exact = dir_path.join(cmd);
            if exact.is_file() {
                return Some(exact);
            }
        } else {
            // Check PATHEXT extensions FIRST on Windows!
            // This prevents picking extensionless POSIX shell scripts (e.g. VS Code's `bin/code`)
            // over the real Windows launcher (`bin/code.cmd`), which causes os error 193.
            for ext in &exts {
                let candidate = dir_path.join(format!("{}{}", cmd, ext));
                if candidate.is_file() {
                    return Some(candidate);
                }
            }
            // Only accept an extensionless file if it actually starts with MZ (PE executable)
            let exact = dir_path.join(cmd);
            if exact.is_file() && is_pe_binary(&exact) {
                return Some(exact);
            }
        }
    }
    None
}

fn is_pe_binary(path: &Path) -> bool {
    use std::io::Read;
    if let Ok(mut f) = std::fs::File::open(path) {
        let mut magic = [0u8; 2];
        if f.read_exact(&mut magic).is_ok() {
            return magic == *b"MZ";
        }
    }
    false
}

pub fn pathext_list(env: &BTreeMap<String, String>) -> Vec<String> {
    let raw = crate::env::get_env(env, "PATHEXT")
        .unwrap_or(".COM;.EXE;.BAT;.CMD;.VBS;.JS;.WSF;.MSC;.PS1");
    raw.split(';')
        .filter(|s| !s.is_empty())
        .map(|s| s.to_string())
        .collect()
}

/// Checks command type in tier order for `type` and `which`.
pub enum CommandKind {
    Alias(String),
    Function,
    Builtin,
    Native,
    Mapped(String),
    External(PathBuf),
}

pub fn classify_command(name: &str, state: &ShellState) -> Option<CommandKind> {
    if let Some(val) = state.aliases.get(name) {
        return Some(CommandKind::Alias(val.clone()));
    }
    if state.functions.contains_key(name) {
        return Some(CommandKind::Function);
    }
    if builtins::is_builtin(name) {
        return Some(CommandKind::Builtin);
    }
    if commands::is_native(name) {
        return Some(CommandKind::Native);
    }
    if let Some(mapping) = state.mappings.get(name) {
        return Some(CommandKind::Mapped(mapping.target.clone()));
    }
    if let Some(path) = find_on_path(name, &state.env, &state.cwd, &state.home_linux()) {
        return Some(CommandKind::External(path));
    }
    None
}

/// Runs a Tier 2 native command, Tier 2b mapped command, or Tier 3 external Windows command.
/// Used by pipeline threads as well as `find -exec` / `xargs`.
pub fn run_non_builtin(
    cmd: &str,
    args: &[String],
    ctx: &mut CommandContext<'_>,
) -> i32 {
    // Tier 2: Native Rust implementation
    if let Some(func) = commands::lookup(cmd) {
        return func(args, ctx);
    }

    // Special case: test / [ builtin-style evaluator also callable from pipelines
    if cmd == "test" || cmd == "[" {
        let home = ctx.home_linux();
        return crate::builtins::test_cmd::run_test(cmd, args, ctx.stderr, &ctx.cwd, &home);
    }
    if cmd == "true" {
        return 0;
    }
    if cmd == "false" {
        return 1;
    }
    if cmd == "echo" {
        return crate::builtins::echo::run_echo(args, ctx.stdout);
    }
    if cmd == "pwd" {
        return crate::builtins::pwd::run_pwd(args, &ctx.cwd, ctx.stdout, ctx.stderr);
    }
    if cmd == "env" {
        return crate::builtins::env::run_env(args, &ctx.env, ctx.stdout, ctx.stderr);
    }

    // Tier 2b: Data-driven command mapping table
    if let Some((target, mapped_args)) = ctx.mappings.translate_args(cmd, args) {
        if args.iter().any(|a| a == "--help") {
            if let Some(m) = ctx.mappings.get(cmd) {
                let _ = writeln!(ctx.stdout, "Usage: {} [OPTIONS]...", cmd);
                if !m.description.is_empty() {
                    let _ = writeln!(ctx.stdout, "{}", m.description);
                }
                let _ = writeln!(ctx.stdout, "Mapped via mappings.toml to Windows command: {}", m.target);
                return 0;
            }
        }
        return run_external(&target, &mapped_args, ctx, true);
    }

    // Tier 3: Fallback to Windows executable on PATH
    run_external(cmd, args, ctx, false)
}

/// Spawns an external Windows executable, bridging `stdin`, `stdout`, `stderr` via streams.
pub fn run_external(
    cmd: &str,
    args: &[String],
    ctx: &mut CommandContext<'_>,
    already_mapped: bool,
) -> i32 {
    let home = ctx.home_linux();
    let Some(exe_path) = find_on_path(cmd, &ctx.env, &ctx.cwd, &home) else {
        let _ = writeln!(ctx.stderr, "bash: {}: command not found", cmd);
        return 127;
    };

    let ext = exe_path
        .extension()
        .and_then(|s| s.to_str())
        .unwrap_or("")
        .to_lowercase();

    let translated_args: Vec<String> = if already_mapped {
        args.iter()
            .map(|a| translate_arg_for_external(a, &home))
            .collect()
    } else {
        args.iter()
            .map(|a| translate_arg_for_external(a, &home))
            .collect()
    };

    let mut proc_cmd = if ext == "bat" || ext == "cmd" {
        let mut c = ProcCommand::new("cmd.exe");
        c.arg("/C").arg(&exe_path).args(&translated_args);
        c
    } else if ext == "ps1" {
        let mut c = ProcCommand::new("powershell.exe");
        c.arg("-NoProfile")
            .arg("-ExecutionPolicy")
            .arg("Bypass")
            .arg("-File")
            .arg(&exe_path)
            .args(&translated_args);
        c
    } else {
        let mut c = ProcCommand::new(&exe_path);
        c.args(&translated_args);
        c
    };

    proc_cmd.current_dir(&ctx.cwd);
    proc_cmd.env_clear();
    for (k, v) in env_for_child(&ctx.env, &ctx.cwd) {
        proc_cmd.env(k, v);
    }

    // Inherit console stdio directly when interactive & not redirected/piped; otherwise pump streams
    let inherit_stdio = ctx.direct_console;
    if inherit_stdio {
        proc_cmd.stdin(Stdio::inherit());
        proc_cmd.stdout(Stdio::inherit());
        proc_cmd.stderr(Stdio::inherit());
        match proc_cmd.spawn() {
            Ok(mut child) => wait_with_cancel(&mut child, &ctx.cancel),
            Err(e) => {
                let _ = writeln!(ctx.stderr, "bash: {}: {}", cmd, e);
                126
            }
        }
    } else {
        proc_cmd.stdin(if ctx.stdin_is_tty && !ctx.has_piped_stdin {
            Stdio::inherit()
        } else {
            Stdio::piped()
        });
        proc_cmd.stdout(Stdio::piped());
        proc_cmd.stderr(Stdio::piped());

        let mut child = match proc_cmd.spawn() {
            Ok(c) => c,
            Err(e) => {
                let _ = writeln!(ctx.stderr, "bash: {}: {}", cmd, e);
                return 126;
            }
        };

        // Feed stdin on a background thread if piped
        if let Some(mut child_stdin) = child.stdin.take() {
            let mut input_buf = Vec::new();
            let _ = ctx.stdin.read_to_end(&mut input_buf);
            let _ = std::thread::spawn(move || {
                let _ = child_stdin.write_all(&input_buf);
                drop(child_stdin);
            });
        }

        let child_stdout = child.stdout.take();
        let child_stderr = child.stderr.take();

        let err_thread = std::thread::spawn(move || {
            let mut buf = Vec::new();
            if let Some(mut se) = child_stderr {
                let _ = se.read_to_end(&mut buf);
            }
            buf
        });

        if let Some(mut so) = child_stdout {
            let mut chunk = [0u8; 8192];
            loop {
                if ctx.is_cancelled() {
                    let _ = child.kill();
                    break;
                }
                match so.read(&mut chunk) {
                    Ok(0) => break,
                    Ok(n) => {
                        if let Err(e) = ctx.stdout.write_all(&chunk[..n]) {
                            if e.kind() == io::ErrorKind::BrokenPipe {
                                let _ = child.kill();
                                break;
                            }
                            break;
                        }
                        let _ = ctx.stdout.flush();
                    }
                    Err(e) if e.kind() == io::ErrorKind::Interrupted => continue,
                    Err(_) => break,
                }
            }
        }

        let status = wait_with_cancel(&mut child, &ctx.cancel);
        if let Ok(err_bytes) = err_thread.join() {
            if !err_bytes.is_empty() {
                let _ = ctx.stderr.write_all(&err_bytes);
                let _ = ctx.stderr.flush();
            }
        }
        status
    }
}

fn wait_with_cancel(child: &mut std::process::Child, cancel: &AtomicBool) -> i32 {
    loop {
        if crate::terminal::is_cancelled(cancel) {
            let _ = child.kill();
            let _ = child.wait();
            return 130;
        }
        match child.try_wait() {
            Ok(Some(status)) => return status.code().unwrap_or(1),
            Ok(None) => std::thread::sleep(std::time::Duration::from_millis(10)),
            Err(_) => return 1,
        }
    }
}

/// Runs a direct external command using inherited handles (for interactive editors like nano/vim).
pub fn spawn_interactive_process(
    exe: &Path,
    args: &[String],
    cwd: &Path,
    env: &BTreeMap<String, String>,
) -> io::Result<i32> {
    let ext = exe
        .extension()
        .and_then(|s| s.to_str())
        .unwrap_or("")
        .to_lowercase();

    let mut cmd = if ext == "bat" || ext == "cmd" {
        let mut c = ProcCommand::new("cmd.exe");
        c.arg("/C").arg(exe).args(args);
        c
    } else if ext == "ps1" {
        let mut c = ProcCommand::new("powershell.exe");
        c.arg("-NoProfile")
            .arg("-ExecutionPolicy")
            .arg("Bypass")
            .arg("-File")
            .arg(exe)
            .args(args);
        c
    } else {
        let mut c = ProcCommand::new(exe);
        c.args(args);
        c
    };

    cmd.current_dir(cwd)
        .stdin(Stdio::inherit())
        .stdout(Stdio::inherit())
        .stderr(Stdio::inherit());
    cmd.env_clear();
    for (k, v) in env_for_child(env, cwd) {
        cmd.env(k, v);
    }
    let status = cmd.status()?;
    Ok(status.code().unwrap_or(0))
}

#[allow(dead_code)]
pub fn make_context<'a>(
    stdin: &'a mut dyn Read,
    stdout: &'a mut dyn Write,
    stderr: &'a mut dyn Write,
    cwd: PathBuf,
    env: BTreeMap<String, String>,
    cancel: Arc<AtomicBool>,
    color: bool,
    mappings: Arc<MappingTable>,
) -> CommandContext<'a> {
    CommandContext {
        stdin,
        stdout,
        stderr,
        cwd,
        env,
        cancel,
        color,
        stdout_is_tty: false,
        stdin_is_tty: false,
        has_piped_stdin: true,
        direct_console: false,
        mappings,
    }
}
