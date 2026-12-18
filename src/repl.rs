use rustyline::config::Configurer;
use rustyline::error::ReadlineError;
use rustyline::{CompletionType, EditMode, Editor, KeyEvent};
use std::path::PathBuf;
use std::sync::{Arc, Mutex};

use crate::completion::{CompletionState, WinuxHelper};
use crate::exec::eval_line;
use crate::path::format_prompt_path;
use crate::state::ShellState;

fn history_file_path(state: &ShellState) -> PathBuf {
    state.home_windows().join(".winux_history")
}

fn sync_completion_state(comp: &Arc<Mutex<CompletionState>>, state: &ShellState) {
    let mut snap = comp.lock().unwrap();
    snap.cwd = state.cwd.clone();
    snap.home = state.home_linux();
    snap.path_var = state.get_var("PATH").unwrap_or_default();
    snap.aliases = state.aliases.keys().cloned().collect();
    snap.functions = state.functions.keys().cloned().collect();
    snap.mapped_commands = state.mappings.commands.keys().cloned().collect();
    snap.color_enabled = state.color_enabled;
    snap.last_status = state.last_status;
}

/// Returns the plain (uncolored) prompt string so rustyline measures visible cursor width accurately.
/// ANSI colors are applied during rendering by `WinuxHelper::highlight_prompt`.
fn build_prompt(state: &ShellState) -> String {
    let user = state.user();
    let host = state.hostname();
    let dir = format_prompt_path(&state.cwd, &state.home_windows());
    format!("{}@{}:{}$ ", user, host, dir)
}

pub fn run_repl(state: &mut ShellState) -> i32 {
    let comp_state = Arc::new(Mutex::new(CompletionState::default()));
    sync_completion_state(&comp_state, state);

    let helper = WinuxHelper {
        state_snapshot: comp_state.clone(),
    };

    let mut rl: Editor<WinuxHelper, rustyline::history::DefaultHistory> =
        match Editor::new() {
            Ok(e) => e,
            Err(e) => {
                eprintln!("winux: failed to initialize line editor: {}", e);
                return 1;
            }
        };
    rl.set_helper(Some(helper));
    rl.set_completion_type(CompletionType::List);
    rl.set_edit_mode(EditMode::Emacs);
    rl.set_max_history_size(5000).ok();
    // Ctrl+L clears screen
    rl.bind_sequence(KeyEvent::ctrl('l'), rustyline::Cmd::ClearScreen);

    let hist_path = history_file_path(state);
    if hist_path.exists() {
        let _ = rl.load_history(&hist_path);
        for line in rl.history().iter() {
            state.history.push(line.to_string());
        }
    }

    let mut pending = String::new();

    loop {
        state.reap_jobs(true);
        sync_completion_state(&comp_state, state);

        let prompt = if pending.is_empty() {
            build_prompt(state)
        } else {
            "> ".to_string()
        };

        match rl.readline(&prompt) {
            Ok(line) => {
                let trimmed = line.trim_end();
                // Simple multiline continuation for trailing `\` or open compound blocks
                if let Some(without_bs) = trimmed.strip_suffix('\\') {
                    pending.push_str(without_bs);
                    pending.push('\n');
                    continue;
                }

                if pending.is_empty() {
                    if trimmed.is_empty() {
                        continue;
                    }
                    pending.push_str(&line);
                } else {
                    pending.push('\n');
                    pending.push_str(&line);
                }

                if needs_more_input(&pending) {
                    continue;
                }

                let full_cmd = std::mem::take(&mut pending);
                let _ = rl.add_history_entry(&full_cmd);
                state.history.push(full_cmd.clone());

                eval_line(&full_cmd, state);

                if let Some(code) = state.should_exit {
                    let _ = rl.save_history(&hist_path);
                    return code;
                }
            }
            Err(ReadlineError::Interrupted) => {
                // Ctrl+C cancels current input line cleanly
                pending.clear();
                println!("^C");
                state.last_status = 130;
            }
            Err(ReadlineError::Eof) => {
                // Ctrl+D exits shell
                println!("exit");
                let _ = rl.save_history(&hist_path);
                return state.last_status;
            }
            Err(e) => {
                eprintln!("winux: input error: {}", e);
                let _ = rl.save_history(&hist_path);
                return 1;
            }
        }
    }
}

/// Checks if a line has unclosed `if`/`for`/`while`/`{` block keywords (for interactive multiline entry).
fn needs_more_input(buf: &str) -> bool {
    let Ok(tokens) = crate::parser::lexer::tokenize(buf) else {
        return false; // Let parser report syntax errors immediately
    };
    let mut depth_if = 0isize;
    let mut depth_loop = 0isize;
    let mut depth_brace = 0isize;

    for tok in &tokens {
        match tok {
            crate::parser::lexer::Token::Word(w) => {
                if w.is_literal_keyword("if") {
                    depth_if += 1;
                } else if w.is_literal_keyword("fi") {
                    depth_if -= 1;
                } else if w.is_literal_keyword("for")
                    || w.is_literal_keyword("while")
                    || w.is_literal_keyword("until")
                {
                    depth_loop += 1;
                } else if w.is_literal_keyword("done") {
                    depth_loop -= 1;
                }
            }
            crate::parser::lexer::Token::LBrace => depth_brace += 1,
            crate::parser::lexer::Token::RBrace => depth_brace -= 1,
            _ => {}
        }
    }
    depth_if > 0 || depth_loop > 0 || depth_brace > 0
}
