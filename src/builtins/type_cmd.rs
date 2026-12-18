use std::io::Write;

use crate::exec::dispatch::{classify_command, CommandKind};
use crate::path::to_linux_path;
use crate::state::ShellState;

pub fn run(args: &[String], state: &ShellState, stdout: &mut dyn Write, stderr: &mut dyn Write) -> i32 {
    if args.iter().any(|a| a == "--help") {
        let _ = writeln!(stdout, "Usage: type [-t] name ...\nDisplay information about command type.");
        return 0;
    }
    let type_only = args.iter().any(|a| a == "-t");
    let names: Vec<&String> = args.iter().filter(|a| !a.starts_with('-')).collect();
    let mut rc = 0;

    for name in names {
        match classify_command(name, state) {
            Some(CommandKind::Alias(val)) => {
                if type_only {
                    let _ = writeln!(stdout, "alias");
                } else {
                    let _ = writeln!(stdout, "{} is aliased to `{}'", name, val);
                }
            }
            Some(CommandKind::Function) => {
                if type_only {
                    let _ = writeln!(stdout, "function");
                } else {
                    let _ = writeln!(stdout, "{} is a function", name);
                }
            }
            Some(CommandKind::Builtin) => {
                if type_only {
                    let _ = writeln!(stdout, "builtin");
                } else {
                    let _ = writeln!(stdout, "{} is a shell builtin", name);
                }
            }
            Some(CommandKind::Native) => {
                if type_only {
                    let _ = writeln!(stdout, "file");
                } else {
                    let _ = writeln!(stdout, "{} is a winux native command", name);
                }
            }
            Some(CommandKind::Mapped(target)) => {
                if type_only {
                    let _ = writeln!(stdout, "alias");
                } else {
                    let _ = writeln!(stdout, "{} is mapped to Windows command `{}'", name, target);
                }
            }
            Some(CommandKind::External(path)) => {
                if type_only {
                    let _ = writeln!(stdout, "file");
                } else {
                    let _ = writeln!(stdout, "{} is {}", name, to_linux_path(&path));
                }
            }
            None => {
                if !type_only {
                    let _ = writeln!(stderr, "bash: type: {}: not found", name);
                }
                rc = 1;
            }
        }
    }
    rc
}
