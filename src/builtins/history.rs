use std::io::Write;

use crate::state::ShellState;

pub fn run(args: &[String], state: &mut ShellState, stdout: &mut dyn Write, stderr: &mut dyn Write) -> i32 {
    if args.iter().any(|a| a == "--help") {
        let _ = writeln!(stdout, "Usage: history [-c] [n]\nDisplay or manipulate the history list.");
        return 0;
    }
    if args.iter().any(|a| a == "-c") {
        state.history.clear();
        return 0;
    }
    let count = args.first().and_then(|s| s.parse::<usize>().ok());
    let total = state.history.len();
    let start = match count {
        Some(n) if n < total => total - n,
        _ => 0,
    };
    for (i, line) in state.history.iter().enumerate().skip(start) {
        if writeln!(stdout, "{:>5}  {}", i + 1, line).is_err() {
            let _ = stderr;
            break;
        }
    }
    0
}
