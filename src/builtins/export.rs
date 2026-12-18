use std::io::Write;

use crate::state::ShellState;

pub fn run(args: &[String], state: &mut ShellState, stdout: &mut dyn Write, stderr: &mut dyn Write) -> i32 {
    if args.iter().any(|a| a == "--help") {
        let _ = writeln!(stdout, "Usage: export [-n] [name[=value] ...]\nSet export attribute for shell variables.");
        return 0;
    }
    if args.is_empty() || (args.len() == 1 && args[0] == "-p") {
        for (k, v) in state.exported_env() {
            let _ = writeln!(stdout, "declare -x {}=\"{}\"", k, v.replace('"', "\\\""));
        }
        return 0;
    }

    let mut remove_export = false;
    for arg in args {
        if arg == "-n" {
            remove_export = true;
            continue;
        }
        if let Some((name, val)) = arg.split_once('=') {
            if !crate::parser::ast::is_valid_var_name(name) {
                let _ = writeln!(stderr, "bash: export: `{}': not a valid identifier", arg);
                return 1;
            }
            state.set_var(name, val.to_string(), !remove_export);
        } else {
            if !crate::parser::ast::is_valid_var_name(arg) {
                let _ = writeln!(stderr, "bash: export: `{}': not a valid identifier", arg);
                return 1;
            }
            if remove_export {
                state.exported.remove(arg);
            } else {
                state.exported.insert(arg.clone());
                state.env.entry(arg.clone()).or_default();
            }
        }
    }
    0
}
