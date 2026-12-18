use std::io::Read;

use winux::exec::{eval_line, eval_script};
use winux::state::ShellState;
use winux::{exec, repl, terminal};

fn load_rc(state: &mut ShellState) {
    let rc_path = state.home_windows().join(".winuxrc");
    if rc_path.is_file() {
        if let Ok(content) = std::fs::read_to_string(&rc_path) {
            let prev = state.script_name.clone();
            state.script_name = "~/.winuxrc".to_string();
            let _ = eval_script(&content, state);
            state.script_name = prev;
            state.should_exit = None;
        }
    }
}

fn main() {
    terminal::init_console();
    terminal::install_ctrl_handler();

    let args: Vec<String> = std::env::args().skip(1).collect();

    if let Some(first) = args.first() {
        match first.as_str() {
            "--version" | "-v" => {
                println!("winux {}", env!("CARGO_PKG_VERSION"));
                return;
            }
            "--help" | "-h" => {
                println!("Usage: winux [OPTIONS] [SCRIPT [ARGS...]]");
                println!("LinuxShell for Windows — interactive Bash-like shell running natively on Windows.");
                println!();
                println!("Options:");
                println!("  -c COMMAND     Execute COMMAND string and exit");
                println!("  -v, --version  Print version information");
                println!("  -h, --help     Display this help and exit");
                return;
            }
            "-c" => {
                let mut state = ShellState::new(false);
                load_rc(&mut state);
                let Some(cmd) = args.get(1) else {
                    eprintln!("bash: -c: option requires an argument");
                    std::process::exit(2);
                };
                if args.len() > 2 {
                    state.script_name = args[2].clone();
                    state.positional_args = args[3..].to_vec();
                }
                let code = eval_line(cmd, &mut state);
                std::process::exit(state.should_exit.unwrap_or(code));
            }
            script_arg if !script_arg.starts_with('-') => {
                let mut state = ShellState::new(false);
                let script_path = state.resolve_path(script_arg);
                match std::fs::read_to_string(&script_path) {
                    Ok(content) => {
                        state.script_name = script_arg.to_string();
                        state.positional_args = args[1..].to_vec();
                        let code = eval_script(&content, &mut state);
                        std::process::exit(state.should_exit.unwrap_or(code));
                    }
                    Err(e) => {
                        eprintln!("bash: {}: {}", script_arg, exec::eval::format_io_err(&e));
                        std::process::exit(127);
                    }
                }
            }
            _ => {}
        }
    }

    if !terminal::is_stdin_tty() {
        let mut state = ShellState::new(false);
        let mut buf = String::new();
        if std::io::stdin().read_to_string(&mut buf).is_ok() {
            let code = eval_script(&buf, &mut state);
            std::process::exit(state.should_exit.unwrap_or(code));
        }
    }

    let mut state = ShellState::new(true);
    load_rc(&mut state);
    let code = repl::run_repl(&mut state);
    std::process::exit(code);
}
