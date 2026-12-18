use std::io::Write;

use crate::state::ShellState;

pub fn run_alias(args: &[String], state: &mut ShellState, stdout: &mut dyn Write, stderr: &mut dyn Write) -> i32 {
    if args.iter().any(|a| a == "--help") {
        let _ = writeln!(stdout, "Usage: alias [name[=value] ...]\nDefine or display aliases.");
        return 0;
    }
    if args.is_empty() {
        for (k, v) in &state.aliases {
            let _ = writeln!(stdout, "alias {}='{}'", k, v.replace('\'', "'\\''"));
        }
        return 0;
    }
    let mut rc = 0;
    for arg in args {
        if let Some((name, val)) = arg.split_once('=') {
            state.aliases.insert(name.to_string(), val.to_string());
        } else if let Some(val) = state.aliases.get(arg) {
            let _ = writeln!(stdout, "alias {}='{}'", arg, val.replace('\'', "'\\''"));
        } else {
            let _ = writeln!(stderr, "bash: alias: {}: not found", arg);
            rc = 1;
        }
    }
    rc
}

pub fn run_unalias(args: &[String], state: &mut ShellState, stderr: &mut dyn Write) -> i32 {
    if args.iter().any(|a| a == "--help") {
        let _ = writeln!(stderr, "Usage: unalias [-a] name ...\nRemove each NAME from the list of defined aliases.");
        return 0;
    }
    if args.iter().any(|a| a == "-a") {
        state.aliases.clear();
        return 0;
    }
    let mut rc = 0;
    for arg in args {
        if state.aliases.remove(arg).is_none() {
            let _ = writeln!(stderr, "bash: unalias: {}: not found", arg);
            rc = 1;
        }
    }
    rc
}
