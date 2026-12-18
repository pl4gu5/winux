use rustyline::completion::{Completer, Pair};
use rustyline::highlight::Highlighter;
use rustyline::hint::Hinter;
use rustyline::validate::Validator;
use rustyline::{Context, Helper};
use std::borrow::Cow;
use std::collections::BTreeSet;
use std::path::Path;
use std::sync::{Arc, Mutex};

use crate::builtins::BUILTIN_NAMES;
use crate::commands::all_native_names;
use crate::path::{expand_tilde, to_linux_path, to_windows_path};

pub struct WinuxHelper {
    pub state_snapshot: Arc<Mutex<CompletionState>>,
}

#[derive(Clone, Default)]
pub struct CompletionState {
    pub cwd: std::path::PathBuf,
    pub home: String,
    pub path_var: String,
    pub aliases: Vec<String>,
    pub functions: Vec<String>,
    pub mapped_commands: Vec<String>,
    pub color_enabled: bool,
    pub last_status: i32,
}

impl Helper for WinuxHelper {}
impl Highlighter for WinuxHelper {
    fn highlight_prompt<'b, 's: 'b, 'p: 'b>(
        &'s self,
        prompt: &'p str,
        default: bool,
    ) -> Cow<'b, str> {
        if !default {
            return Cow::Borrowed(prompt);
        }
        let snap = self.state_snapshot.lock().unwrap();
        if !snap.color_enabled {
            return Cow::Borrowed(prompt);
        }
        // Colorize plain `user@host:dir$ ` prompt here so rustyline calculates exact visible width
        // without counting ANSI escape codes as printable characters.
        if let Some(body) = prompt.strip_suffix("$ ") {
            if let Some((user_host, dir)) = body.split_once(':') {
                let sigil_color = if snap.last_status == 0 {
                    "\x1b[32m"
                } else {
                    "\x1b[31m"
                };
                return Cow::Owned(format!(
                    "\x1b[1;32m{}\x1b[0m:\x1b[1;34m{}\x1b[0m{}$\x1b[0m ",
                    user_host, dir, sigil_color
                ));
            }
        }
        Cow::Borrowed(prompt)
    }
}
impl Hinter for WinuxHelper {
    type Hint = String;
}
impl Validator for WinuxHelper {}

impl Completer for WinuxHelper {
    type Candidate = Pair;

    fn complete(
        &self,
        line: &str,
        pos: usize,
        _ctx: &Context<'_>,
    ) -> rustyline::Result<(usize, Vec<Pair>)> {
        let snap = self.state_snapshot.lock().unwrap().clone();
        let before = &line[..pos];

        // Find start of current token (respecting simple quotes/escapes)
        let start = before
            .rfind(|c: char| c.is_whitespace() || matches!(c, '|' | ';' | '&'))
            .map(|i| i + 1)
            .unwrap_or(0);
        let token = &before[start..];

        // Determine if completing a command name (first token of a command segment)
        let prefix_trim = before[..start].trim_end();
        let is_cmd_pos = prefix_trim.is_empty()
            || prefix_trim.ends_with('|')
            || prefix_trim.ends_with(';')
            || prefix_trim.ends_with("&&")
            || prefix_trim.ends_with("||");

        if is_cmd_pos && !token.contains('/') && !token.contains('\\') && !token.starts_with('.') {
            let candidates = complete_commands(token, &snap);
            return Ok((start, candidates));
        }

        let candidates = complete_paths(token, &snap.cwd, &snap.home);
        Ok((start, candidates))
    }
}

fn complete_commands(prefix: &str, snap: &CompletionState) -> Vec<Pair> {
    let mut set = BTreeSet::new();
    let p_low = prefix.to_lowercase();

    for &b in BUILTIN_NAMES {
        if b.to_lowercase().starts_with(&p_low) {
            set.insert(b.to_string());
        }
    }
    for n in all_native_names() {
        if n.to_lowercase().starts_with(&p_low) {
            set.insert(n.to_string());
        }
    }
    for a in &snap.aliases {
        if a.to_lowercase().starts_with(&p_low) {
            set.insert(a.clone());
        }
    }
    for f in &snap.functions {
        if f.to_lowercase().starts_with(&p_low) {
            set.insert(f.clone());
        }
    }
    for m in &snap.mapped_commands {
        if m.to_lowercase().starts_with(&p_low) {
            set.insert(m.clone());
        }
    }

    // Also include executables on PATH (cap to avoid slowness)
    let win_path = crate::env::linux_path_to_windows(&snap.path_var, &snap.cwd, &snap.home);
    for dir in win_path.split(';').filter(|s| !s.is_empty()) {
        if let Ok(entries) = std::fs::read_dir(dir) {
            for entry in entries.flatten() {
                let path = entry.path();
                if let Some(ext) = path.extension().and_then(|s| s.to_str()) {
                    let ext_l = ext.to_lowercase();
                    if matches!(ext_l.as_str(), "exe" | "cmd" | "bat" | "com") {
                        if let Some(stem) = path.file_stem().and_then(|s| s.to_str()) {
                            if stem.to_lowercase().starts_with(&p_low) {
                                set.insert(stem.to_string());
                            }
                        }
                        if set.len() > 200 {
                            break;
                        }
                    }
                }
            }
        }
        if set.len() > 200 {
            break;
        }
    }

    set.into_iter()
        .map(|s| Pair {
            display: s.clone(),
            replacement: s,
        })
        .collect()
}

fn complete_paths(token: &str, cwd: &Path, home: &str) -> Vec<Pair> {
    let unquoted = token.trim_start_matches(['"', '\'']);
    let has_quote = token.starts_with('"') || token.starts_with('\'');
    let quote_char = token.chars().next().unwrap_or('"');

    let norm = unquoted.replace('\\', "/");
    let (dir_prefix_display, name_prefix, search_dir) = if let Some(slash_pos) = norm.rfind('/') {
        let dir_part = &norm[..=slash_pos];
        let file_part = &norm[slash_pos + 1..];
        let expanded = expand_tilde(dir_part, home);
        let win_dir = to_windows_path(&expanded, cwd, home);
        (dir_part.to_string(), file_part.to_string(), win_dir)
    } else if norm == "~" {
        return vec![Pair {
            display: "~/".to_string(),
            replacement: "~/".to_string(),
        }];
    } else {
        (String::new(), norm.clone(), cwd.to_path_buf())
    };

    let Ok(entries) = std::fs::read_dir(&search_dir) else {
        return Vec::new();
    };
    let name_low = name_prefix.to_lowercase();
    let show_hidden = name_prefix.starts_with('.');
    let mut pairs = Vec::new();

    for entry in entries.flatten() {
        let fname = entry.file_name().to_string_lossy().to_string();
        if fname.starts_with('.') && !show_hidden {
            continue;
        }
        if !fname.to_lowercase().starts_with(&name_low) {
            continue;
        }
        let is_dir = entry.path().is_dir();
        let suffix = if is_dir { "/" } else { "" };
        let mut replacement = format!("{}{}{}", dir_prefix_display, fname, suffix);
        if has_quote {
            replacement = format!("{}{}", quote_char, replacement);
        } else if replacement.contains(' ') {
            replacement = replacement.replace(' ', "\\ ");
        }
        let display = format!("{}{}", fname, suffix);
        pairs.push(Pair { display, replacement });
    }

    pairs.sort_by_key(|p| p.display.to_lowercase());
    let _ = to_linux_path;
    pairs
}
