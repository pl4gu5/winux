pub mod alias;
pub mod cd;
pub mod echo;
pub mod env;
pub mod exit;
pub mod export;
pub mod history;
pub mod jobs;
pub mod pwd;
pub mod set;
pub mod source;
pub mod test_cmd;
pub mod type_cmd;
pub mod unset;
pub mod which;

use std::io::{Read, Write};

use crate::state::ShellState;

pub const BUILTIN_NAMES: &[&str] = &[
    "cd", "pwd", "export", "unset", "alias", "unalias", "source", ".", "exit", "history", "echo",
    "type", "which", "set", "env", "jobs", "fg", "bg", "test", "[", "true", "false", "return",
    "break", "continue", "shift",
];

pub fn is_builtin(name: &str) -> bool {
    BUILTIN_NAMES.contains(&name)
}

/// Dispatches a built-in command in-process with mutable access to `ShellState`.
/// Returns `Some(exit_code)` if handled as a built-in, or `None` otherwise.
pub fn run_builtin(
    cmd: &str,
    args: &[String],
    state: &mut ShellState,
    _stdin: &mut dyn Read,
    stdout: &mut dyn Write,
    stderr: &mut dyn Write,
) -> Option<i32> {
    let code = match cmd {
        "cd" => cd::run(args, state, stdout, stderr),
        "pwd" => pwd::run_pwd(args, &state.cwd, stdout, stderr),
        "export" => export::run(args, state, stdout, stderr),
        "unset" => unset::run(args, state, stderr),
        "alias" => alias::run_alias(args, state, stdout, stderr),
        "unalias" => alias::run_unalias(args, state, stderr),
        "source" | "." => source::run(args, state, stdout, stderr),
        "exit" => exit::run(args, state, stderr),
        "history" => history::run(args, state, stdout, stderr),
        "echo" => echo::run_echo(args, stdout),
        "type" => type_cmd::run(args, state, stdout, stderr),
        "which" => which::run(args, state, stdout, stderr),
        "set" => set::run(args, state, stdout, stderr),
        "env" => env::run_env(args, &state.env, stdout, stderr),
        "jobs" => jobs::run_jobs(args, state, stdout),
        "fg" => jobs::run_fg(args, state, stderr),
        "bg" => jobs::run_bg(args, state, stdout, stderr),
        "test" | "[" => test_cmd::run_test(cmd, args, stderr, &state.cwd, &state.home_linux()),
        "true" => 0,
        "false" => 1,
        "return" => {
            let rc = args.first().and_then(|s| s.parse::<i32>().ok()).unwrap_or(state.last_status);
            state.return_code = Some(rc);
            rc
        }
        "break" => {
            let n = args.first().and_then(|s| s.parse::<usize>().ok()).unwrap_or(1).max(1);
            state.break_level = n;
            0
        }
        "continue" => {
            let n = args.first().and_then(|s| s.parse::<usize>().ok()).unwrap_or(1).max(1);
            state.continue_level = n;
            0
        }
        "shift" => {
            let n = args.first().and_then(|s| s.parse::<usize>().ok()).unwrap_or(1);
            if n > state.positional_args.len() {
                state.positional_args.clear();
                1
            } else {
                state.positional_args.drain(0..n);
                0
            }
        }
        _ => return None,
    };
    Some(code)
}
