use std::io::Write;

use crate::state::ShellState;

pub fn run(args: &[String], state: &mut ShellState, stderr: &mut dyn Write) -> i32 {
    if args.iter().any(|a| a == "--help") {
        let _ = writeln!(stderr, "Usage: unset [-f] [-v] [name ...]\nUnset values and attributes of shell variables and functions.");
        return 0;
    }
    for arg in args {
        if arg == "-v" || arg == "-f" {
            continue;
        }
        state.unset_var(arg);
    }
    0
}
