use std::io::Write;

use crate::state::ShellState;

pub fn run(args: &[String], state: &mut ShellState, stderr: &mut dyn Write) -> i32 {
    if args.iter().any(|a| a == "--help") {
        let _ = writeln!(stderr, "Usage: exit [n]\nExit the shell with a status of N.");
        return 0;
    }
    let code = if let Some(first) = args.first() {
        match first.parse::<i32>() {
            Ok(n) => n & 0xff,
            Err(_) => {
                let _ = writeln!(stderr, "bash: exit: {}: numeric argument required", first);
                2
            }
        }
    } else {
        state.last_status
    };
    state.should_exit = Some(code);
    code
}
