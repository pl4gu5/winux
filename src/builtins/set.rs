use std::io::Write;

use crate::state::ShellState;

pub fn run(args: &[String], state: &mut ShellState, stdout: &mut dyn Write, stderr: &mut dyn Write) -> i32 {
    if args.iter().any(|a| a == "--help") {
        let _ = writeln!(stdout, "Usage: set [-exu | +exu] [-- arg ...]\nSet or unset shell option flags and positional parameters.");
        return 0;
    }
    if args.is_empty() {
        for (k, v) in &state.env {
            let _ = writeln!(stdout, "{}={}", k, v);
        }
        return 0;
    }
    let mut i = 0;
    while i < args.len() {
        let a = &args[i];
        if a == "--" {
            state.positional_args = args[i + 1..].to_vec();
            return 0;
        } else if a.starts_with('-') && a.len() > 1 {
            for c in a[1..].chars() {
                match c {
                    'e' => state.option_e = true,
                    'x' => state.option_x = true,
                    'u' => state.option_u = true,
                    _ => {
                        let _ = writeln!(stderr, "bash: set: -{}: invalid option", c);
                        return 2;
                    }
                }
            }
        } else if a.starts_with('+') && a.len() > 1 {
            for c in a[1..].chars() {
                match c {
                    'e' => state.option_e = false,
                    'x' => state.option_x = false,
                    'u' => state.option_u = false,
                    _ => {}
                }
            }
        } else {
            state.positional_args = args[i..].to_vec();
            return 0;
        }
        i += 1;
    }
    0
}
