use std::io::Write;

use crate::exec::dispatch::{classify_command, CommandKind};
use crate::path::to_linux_path;
use crate::state::ShellState;

pub fn run(args: &[String], state: &ShellState, stdout: &mut dyn Write, stderr: &mut dyn Write) -> i32 {
    if args.iter().any(|a| a == "--help") {
        let _ = writeln!(stdout, "Usage: which [-a] command ...\nLocate a command.");
        return 0;
    }
    let names: Vec<&String> = args.iter().filter(|a| !a.starts_with('-')).collect();
    if names.is_empty() {
        return 1;
    }
    let mut rc = 0;
    for name in names {
        match classify_command(name, state) {
            Some(CommandKind::Alias(val)) => {
                let _ = writeln!(stdout, "{}: aliased to {}", name, val);
            }
            Some(CommandKind::Function) => {
                let _ = writeln!(stdout, "{}: shell function", name);
            }
            Some(CommandKind::Builtin) => {
                let _ = writeln!(stdout, "{}: shell builtin", name);
            }
            Some(CommandKind::Native) => {
                let _ = writeln!(stdout, "/usr/bin/{}", name);
            }
            Some(CommandKind::Mapped(target)) => {
                let _ = writeln!(stdout, "{}: mapped to {}", name, target);
            }
            Some(CommandKind::External(path)) => {
                let _ = writeln!(stdout, "{}", to_linux_path(&path));
            }
            None => {
                let _ = writeln!(stderr, "which: no {} in ({})", name, state.get_var("PATH").unwrap_or_default());
                rc = 1;
            }
        }
    }
    rc
}
