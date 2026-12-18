use std::io::Write;

use crate::exec::eval::eval_statements;
use crate::parser::parse;
use crate::state::ShellState;
use crate::terminal;

pub fn run(args: &[String], state: &mut ShellState, stdout: &mut dyn Write, stderr: &mut dyn Write) -> i32 {
    if args.iter().any(|a| a == "--help") {
        let _ = writeln!(stdout, "Usage: source filename [arguments]\nExecute commands from a file in the current shell.");
        return 0;
    }
    let Some(filename) = args.first() else {
        let _ = writeln!(stderr, "bash: source: filename argument required");
        return 2;
    };
    let path = state.resolve_path(filename);
    let content = match std::fs::read_to_string(&path) {
        Ok(c) => c,
        Err(e) => {
            let _ = writeln!(stderr, "bash: {}: {}", filename, crate::exec::eval::format_io_err(&e));
            return 1;
        }
    };
    let cleaned = content.strip_prefix('\u{feff}').unwrap_or(&content).replace("\r\n", "\n");
    let stmts = match parse(&cleaned) {
        Ok(s) => s,
        Err(e) => {
            let _ = writeln!(stderr, "bash: {}: {}", filename, e);
            return 2;
        }
    };

    let old_args = if args.len() > 1 {
        Some(std::mem::replace(&mut state.positional_args, args[1..].to_vec()))
    } else {
        None
    };

    let mut stdin = std::io::stdin();
    let cancel = terminal::new_cancel_flag();
    let code = eval_statements(&stmts, state, &mut stdin, stdout, stderr, &cancel, false);

    if let Some(prev) = old_args {
        state.positional_args = prev;
    }
    state.return_code.take().unwrap_or(code)
}
