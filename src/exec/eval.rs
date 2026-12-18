use std::collections::BTreeMap;
use std::fs::{File, OpenOptions};
use std::io::{self, Cursor, Read, Write};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};

use crate::builtins;
use crate::commands::CommandContext;
use crate::exec::dispatch::{find_on_path, run_non_builtin};
use crate::parser::ast::{Command, ListOp, Pipeline, Redir, RedirKind, SimpleCommand, Statement, Word, WordPart};
use crate::parser::parse;
use crate::path::{expand_glob, expand_tilde, has_glob_meta};
use crate::state::ShellState;
use crate::terminal::{self, is_stdin_tty, is_stdout_tty};

/// Parses and evaluates a command line against `state`, writing to inherited console stdio.
pub fn eval_line(input: &str, state: &mut ShellState) -> i32 {
    let trimmed = input.trim();
    if trimmed.is_empty() || trimmed.starts_with('#') {
        return state.last_status;
    }
    match parse(input) {
        Ok(stmts) => {
            let mut stdin = io::stdin();
            let mut stdout = io::stdout();
            let mut stderr = io::stderr();
            let cancel = terminal::new_cancel_flag();
            terminal::FOREGROUND_ACTIVE.store(true, Ordering::SeqCst);
            let code = eval_statements(&stmts, state, &mut stdin, &mut stdout, &mut stderr, &cancel, true);
            terminal::FOREGROUND_ACTIVE.store(false, Ordering::SeqCst);
            code
        }
        Err(e) => {
            eprintln!("bash: {}", e);
            state.last_status = 2;
            2
        }
    }
}

/// Evaluates a script file (e.g. `.sh` or `~/.winuxrc`).
pub fn eval_script(content: &str, state: &mut ShellState) -> i32 {
    // Strip UTF-8 BOM and CRLF line endings gracefully
    let cleaned = content.strip_prefix('\u{feff}').unwrap_or(content).replace("\r\n", "\n");
    match parse(&cleaned) {
        Ok(stmts) => {
            let mut stdin = io::stdin();
            let mut stdout = io::stdout();
            let mut stderr = io::stderr();
            let cancel = terminal::new_cancel_flag();
            eval_statements(&stmts, state, &mut stdin, &mut stdout, &mut stderr, &cancel, true)
        }
        Err(e) => {
            eprintln!("bash: {}: {}", state.script_name, e);
            state.last_status = 2;
            2
        }
    }
}

/// Evaluates a slice of statements with explicit I/O streams.
pub fn eval_statements(
    stmts: &[Statement],
    state: &mut ShellState,
    stdin: &mut dyn Read,
    stdout: &mut dyn Write,
    stderr: &mut dyn Write,
    cancel: &Arc<AtomicBool>,
    direct_console: bool,
) -> i32 {
    let mut last = state.last_status;
    for stmt in stmts {
        if state.should_exit.is_some()
            || state.return_code.is_some()
            || state.break_level > 0
            || state.continue_level > 0
        {
            break;
        }
        if terminal::is_cancelled(cancel) {
            state.last_status = 130;
            return 130;
        }

        if stmt.background {
            let mut bg_state = state.clone();
            bg_state.interactive = false;
            bg_state.jobs.clear();
            let first = stmt.first.clone();
            let rest = stmt.rest.clone();
            let raw = stmt.raw.clone();
            let done = Arc::new(AtomicBool::new(false));
            let done_clone = done.clone();
            let exit_code = Arc::new(Mutex::new(None));
            let exit_clone = exit_code.clone();
            let bg_cancel = Arc::new(AtomicBool::new(false));

            let handle = std::thread::spawn(move || {
                let mut empty_in = Cursor::new(Vec::<u8>::new());
                let mut out = io::stdout();
                let mut err = io::stderr();
                let code = eval_statement_sync(&first, &rest, &mut bg_state, &mut empty_in, &mut out, &mut err, &bg_cancel, false);
                *exit_clone.lock().unwrap() = Some(code);
                done_clone.store(true, Ordering::SeqCst);
                code
            });
            let id = state.register_job(raw, handle, done, exit_code);
            let _ = writeln!(stdout, "[{}] {}", id, std::process::id());
            last = 0;
            state.last_status = 0;
        } else {
            last = eval_statement_sync(&stmt.first, &stmt.rest, state, stdin, stdout, stderr, cancel, direct_console);
            state.last_status = last;
            if state.option_e && last != 0 {
                state.should_exit = Some(last);
                break;
            }
        }
    }
    last
}

fn eval_statement_sync(
    first: &Pipeline,
    rest: &[(ListOp, Pipeline)],
    state: &mut ShellState,
    stdin: &mut dyn Read,
    stdout: &mut dyn Write,
    stderr: &mut dyn Write,
    cancel: &Arc<AtomicBool>,
    direct_console: bool,
) -> i32 {
    let mut code = eval_pipeline(first, state, stdin, stdout, stderr, cancel, direct_console);
    state.last_status = code;

    for (op, pipe) in rest {
        if state.should_exit.is_some()
            || state.return_code.is_some()
            || state.break_level > 0
            || state.continue_level > 0
        {
            break;
        }
        let run_next = match op {
            ListOp::And => code == 0,
            ListOp::Or => code != 0,
        };
        if run_next {
            code = eval_pipeline(pipe, state, stdin, stdout, stderr, cancel, direct_console);
            state.last_status = code;
        }
    }
    code
}

/// Evaluates a pipeline using true OS pipes (`std::io::pipe`) and worker threads for streaming!
fn eval_pipeline(
    pipeline: &Pipeline,
    state: &mut ShellState,
    stdin: &mut dyn Read,
    stdout: &mut dyn Write,
    stderr: &mut dyn Write,
    cancel: &Arc<AtomicBool>,
    direct_console: bool,
) -> i32 {
    let code = if pipeline.commands.len() == 1 {
        eval_single_command(&pipeline.commands[0], state, stdin, stdout, stderr, cancel, direct_console, false)
    } else {
        eval_multi_pipeline(&pipeline.commands, state, stdin, stdout, stderr, cancel)
    };

    if pipeline.negated {
        if code == 0 { 1 } else { 0 }
    } else {
        code
    }
}

fn eval_multi_pipeline(
    cmds: &[Command],
    state: &mut ShellState,
    _initial_stdin: &mut dyn Read,
    final_stdout: &mut dyn Write,
    final_stderr: &mut dyn Write,
    cancel: &Arc<AtomicBool>,
) -> i32 {
    let n = cmds.len();
    let mut prev_reader: Option<std::io::PipeReader> = None;
    let mut handles: Vec<std::thread::JoinHandle<i32>> = Vec::with_capacity(n);

    // Bridge last command's stdout to `final_stdout` via OS pipe so `final_stdout` stays borrowed cleanly
    let (last_read, last_write) = match std::io::pipe() {
        Ok(p) => p,
        Err(e) => {
            let _ = writeln!(final_stderr, "bash: pipe failed: {}", e);
            return 1;
        }
    };
    let mut last_write_opt = Some(last_write);

    for (idx, cmd) in cmds.iter().enumerate() {
        let is_last = idx + 1 == n;
        let cmd_clone = cmd.clone();
        let mut stage_state = state.clone();
        stage_state.interactive = false;
        let stage_cancel = cancel.clone();

        let stage_in = prev_reader.take();
        let stage_out = if is_last {
            last_write_opt.take().unwrap()
        } else {
            let (r, w) = match std::io::pipe() {
                Ok(p) => p,
                Err(e) => {
                    let _ = writeln!(final_stderr, "bash: pipe failed: {}", e);
                    return 1;
                }
            };
            prev_reader = Some(r);
            w
        };

        let handle = std::thread::spawn(move || {
            let mut out = stage_out;
            let mut err = io::stderr();
            let code = if let Some(mut inp) = stage_in {
                eval_single_command(&cmd_clone, &mut stage_state, &mut inp, &mut out, &mut err, &stage_cancel, false, true)
            } else {
                let mut empty = io::stdin();
                eval_single_command(&cmd_clone, &mut stage_state, &mut empty, &mut out, &mut err, &stage_cancel, false, false)
            };
            let _ = out.flush();
            drop(out);
            code
        });
        handles.push(handle);
    }

    // Stream last stage output to final_stdout immediately as chunks arrive!
    let mut reader = last_read;
    let mut buf = [0u8; 8192];
    loop {
        match reader.read(&mut buf) {
            Ok(0) => break,
            Ok(k) => {
                if let Err(e) = final_stdout.write_all(&buf[..k]) {
                    if e.kind() == io::ErrorKind::BrokenPipe {
                        break;
                    }
                    break;
                }
                let _ = final_stdout.flush();
            }
            Err(e) if e.kind() == io::ErrorKind::Interrupted => continue,
            Err(_) => break,
        }
    }
    drop(reader);

    let mut last_code = 0;
    for h in handles {
        last_code = h.join().unwrap_or(1);
    }
    last_code
}

/// Evaluates a single command (simple or compound) with optional redirections.
#[allow(clippy::too_many_arguments)]
fn eval_single_command(
    cmd: &Command,
    state: &mut ShellState,
    stdin: &mut dyn Read,
    stdout: &mut dyn Write,
    stderr: &mut dyn Write,
    cancel: &Arc<AtomicBool>,
    direct_console: bool,
    has_piped_stdin: bool,
) -> i32 {
    match cmd {
        Command::Simple(sc) => {
            eval_simple(sc, state, stdin, stdout, stderr, cancel, direct_console, has_piped_stdin)
        }
        Command::If { branches, else_body, redirs } => {
            with_redirs(redirs, state, stdin, stdout, stderr, cancel, |st, si, so, se, _dir| {
                for (cond, body) in branches {
                    let c = eval_statements(cond, st, si, so, se, cancel, direct_console);
                    if c == 0 {
                        return eval_statements(body, st, si, so, se, cancel, direct_console);
                    }
                }
                if let Some(eb) = else_body {
                    eval_statements(eb, st, si, so, se, cancel, direct_console)
                } else {
                    0
                }
            })
        }
        Command::For { var, words, body, redirs } => {
            with_redirs(redirs, state, stdin, stdout, stderr, cancel, |st, si, so, se, _dir| {
                let mut items = Vec::new();
                for w in words {
                    items.extend(expand_word(w, st, cancel));
                }
                let mut last = 0;
                for item in items {
                    if terminal::is_cancelled(cancel) {
                        return 130;
                    }
                    st.set_var(var, item, false);
                    last = eval_statements(body, st, si, so, se, cancel, direct_console);
                    if st.continue_level > 0 {
                        st.continue_level -= 1;
                        if st.continue_level > 0 {
                            break;
                        }
                        continue;
                    }
                    if st.break_level > 0 {
                        st.break_level -= 1;
                        break;
                    }
                    if st.should_exit.is_some() || st.return_code.is_some() {
                        break;
                    }
                }
                last
            })
        }
        Command::While { cond, body, until, redirs } => {
            with_redirs(redirs, state, stdin, stdout, stderr, cancel, |st, si, so, se, _dir| {
                let mut last = 0;
                loop {
                    if terminal::is_cancelled(cancel) {
                        return 130;
                    }
                    let c = eval_statements(cond, st, si, so, se, cancel, direct_console);
                    let keep_going = if *until { c != 0 } else { c == 0 };
                    if !keep_going {
                        break;
                    }
                    last = eval_statements(body, st, si, so, se, cancel, direct_console);
                    if st.continue_level > 0 {
                        st.continue_level -= 1;
                        if st.continue_level > 0 {
                            break;
                        }
                        continue;
                    }
                    if st.break_level > 0 {
                        st.break_level -= 1;
                        break;
                    }
                    if st.should_exit.is_some() || st.return_code.is_some() {
                        break;
                    }
                }
                last
            })
        }
        Command::FunctionDef { name, body } => {
            state.functions.insert(
                name.clone(),
                crate::state::ShellFunction { body: body.clone() },
            );
            0
        }
        Command::Subshell { body, redirs } => {
            with_redirs(redirs, state, stdin, stdout, stderr, cancel, |st, si, so, se, _dir| {
                let mut sub = st.clone();
                sub.interactive = false;
                eval_statements(body, &mut sub, si, so, se, cancel, false)
            })
        }
        Command::Group { body, redirs } => {
            with_redirs(redirs, state, stdin, stdout, stderr, cancel, |st, si, so, se, _dir| {
                eval_statements(body, st, si, so, se, cancel, direct_console)
            })
        }
    }
}

/// Applies redirections (`<`, `>`, `>>`, `2>`, `2>>`, `2>&1`, `&>`, `<<<`) around a closure.
fn with_redirs<F>(
    redirs: &[Redir],
    state: &mut ShellState,
    stdin: &mut dyn Read,
    stdout: &mut dyn Write,
    stderr: &mut dyn Write,
    cancel: &Arc<AtomicBool>,
    f: F,
) -> i32
where
    F: FnOnce(&mut ShellState, &mut dyn Read, &mut dyn Write, &mut dyn Write, bool) -> i32,
{
    if redirs.is_empty() {
        return f(state, stdin, stdout, stderr, false);
    }

    let mut in_file: Option<Box<dyn Read>> = None;
    let mut out_file: Option<File> = None;
    let mut err_file: Option<File> = None;
    let mut err_to_out = false;
    let mut both_out = false;

    for r in redirs {
        match r.kind {
            RedirKind::HereString => {
                let val = expand_word_single(&r.target, state, cancel);
                let mut bytes = val.into_bytes();
                bytes.push(b'\n');
                in_file = Some(Box::new(Cursor::new(bytes)));
            }
            RedirKind::Stdin => {
                let target = expand_word_single(&r.target, state, cancel);
                let path = state.resolve_path(&target);
                match File::open(&path) {
                    Ok(file) => in_file = Some(Box::new(file)),
                    Err(e) => {
                        let _ = writeln!(stderr, "bash: {}: {}", target, format_io_err(&e));
                        return 1;
                    }
                }
            }
            RedirKind::StdoutWrite | RedirKind::StdoutAppend => {
                let target = expand_word_single(&r.target, state, cancel);
                let path = state.resolve_path(&target);
                let res = open_write_file(&path, r.kind == RedirKind::StdoutAppend);
                match res {
                    Ok(file) => out_file = Some(file),
                    Err(e) => {
                        let _ = writeln!(stderr, "bash: {}: {}", target, format_io_err(&e));
                        return 1;
                    }
                }
            }
            RedirKind::StderrWrite | RedirKind::StderrAppend => {
                let target = expand_word_single(&r.target, state, cancel);
                let path = state.resolve_path(&target);
                let res = open_write_file(&path, r.kind == RedirKind::StderrAppend);
                match res {
                    Ok(file) => {
                        err_file = Some(file);
                        err_to_out = false;
                    }
                    Err(e) => {
                        let _ = writeln!(stderr, "bash: {}: {}", target, format_io_err(&e));
                        return 1;
                    }
                }
            }
            RedirKind::StderrToOut => {
                err_to_out = true;
            }
            RedirKind::BothWrite => {
                let target = expand_word_single(&r.target, state, cancel);
                let path = state.resolve_path(&target);
                match open_write_file(&path, false) {
                    Ok(file) => {
                        out_file = Some(file);
                        both_out = true;
                        err_to_out = true;
                    }
                    Err(e) => {
                        let _ = writeln!(stderr, "bash: {}: {}", target, format_io_err(&e));
                        return 1;
                    }
                }
            }
        }
    }

    let _ = both_out;

    // Handle 2>&1 by cloning the target output writer (file or shared stdout pipe)
    let mut err_clone: Option<File> = if err_to_out {
        out_file.as_ref().and_then(|f| f.try_clone().ok())
    } else {
        None
    };

    let si: &mut dyn Read = match in_file.as_mut() {
        Some(r) => r.as_mut(),
        None => stdin,
    };

    if err_to_out && err_clone.is_none() {
        // Redirect stderr to the existing stdout writer directly using a shared tee/mutex wrapper
        let shared = Arc::new(Mutex::new(Vec::<u8>::new()));
        let mut out_w = SharedOut { target: stdout };
        let mut err_buf = SharedBufWriter(shared.clone());
        let code = f(state, si, &mut out_w, &mut err_buf, true);
        let bytes = shared.lock().unwrap();
        if !bytes.is_empty() {
            let _ = out_w.write_all(&bytes);
            let _ = out_w.flush();
        }
        return code;
    }

    let so: &mut dyn Write = match out_file.as_mut() {
        Some(w) => w,
        None => stdout,
    };
    let se: &mut dyn Write = if let Some(w) = err_file.as_mut() {
        w
    } else if let Some(w) = err_clone.as_mut() {
        w
    } else {
        stderr
    };

    f(state, si, so, se, true)
}

struct SharedOut<'a> {
    target: &'a mut dyn Write,
}

impl<'a> Write for SharedOut<'a> {
    fn write(&mut self, buf: &[u8]) -> io::Result<usize> {
        self.target.write(buf)
    }
    fn flush(&mut self) -> io::Result<()> {
        self.target.flush()
    }
}

struct SharedBufWriter(Arc<Mutex<Vec<u8>>>);

impl Write for SharedBufWriter {
    fn write(&mut self, buf: &[u8]) -> io::Result<usize> {
        self.0.lock().unwrap().extend_from_slice(buf);
        Ok(buf.len())
    }
    fn flush(&mut self) -> io::Result<()> {
        Ok(())
    }
}

fn open_write_file(path: &std::path::Path, append: bool) -> io::Result<File> {
    OpenOptions::new()
        .write(true)
        .create(true)
        .append(append)
        .truncate(!append)
        .open(path)
}

pub fn format_io_err(e: &io::Error) -> String {
    match e.kind() {
        io::ErrorKind::NotFound => "No such file or directory".to_string(),
        io::ErrorKind::PermissionDenied => "Permission denied".to_string(),
        io::ErrorKind::AlreadyExists => "File exists".to_string(),
        io::ErrorKind::InvalidInput => "Invalid argument".to_string(),
        _ => e.to_string(),
    }
}

#[allow(clippy::too_many_arguments)]
fn eval_simple(
    sc: &SimpleCommand,
    state: &mut ShellState,
    stdin: &mut dyn Read,
    stdout: &mut dyn Write,
    stderr: &mut dyn Write,
    cancel: &Arc<AtomicBool>,
    direct_console: bool,
    has_piped_stdin: bool,
) -> i32 {
    // Variable assignments only (e.g. FOO=bar)
    if sc.args.is_empty() {
        for (name, val_word) in &sc.assignments {
            let val = expand_word_single(val_word, state, cancel);
            let exported = state.exported.contains(name);
            state.set_var(name, val, exported);
        }
        return 0;
    }

    // Expand words
    let mut expanded_args: Vec<String> = Vec::new();
    for w in &sc.args {
        expanded_args.extend(expand_word(w, state, cancel));
    }
    if expanded_args.is_empty() {
        return 0;
    }

    // Alias expansion on the command name (single pass + loop guard)
    let mut seen_aliases = std::collections::HashSet::new();
    while let Some(alias_val) = state.aliases.get(&expanded_args[0]).cloned() {
        if !seen_aliases.insert(expanded_args[0].clone()) {
            break;
        }
        let mut combined = alias_val;
        if expanded_args.len() > 1 {
            combined.push(' ');
            combined.push_str(
                &expanded_args[1..]
                    .iter()
                    .map(|a| quote_if_needed(a))
                    .collect::<Vec<_>>()
                    .join(" "),
            );
        }
        if let Ok(alias_stmts) = parse(&combined) {
            if !alias_stmts.is_empty() {
                if alias_stmts.len() == 1
                    && alias_stmts[0].rest.is_empty()
                    && alias_stmts[0].first.commands.len() == 1
                {
                    if let Command::Simple(ref asc) = alias_stmts[0].first.commands[0] {
                        let mut new_args = Vec::new();
                        for aw in &asc.args {
                            new_args.extend(expand_word(aw, state, cancel));
                        }
                        if !new_args.is_empty() && new_args[0] == expanded_args[0] {
                            expanded_args = new_args;
                            break;
                        }
                        expanded_args = new_args;
                        continue;
                    }
                }
                // Complex alias (e.g. contains pipe or &&)
                return eval_statements(&alias_stmts, state, stdin, stdout, stderr, cancel, direct_console);
            }
        }
        break;
    }

    if state.option_x {
        let _ = writeln!(stderr, "+ {}", expanded_args.join(" "));
    }

    let cmd = expanded_args[0].clone();
    let args = expanded_args[1..].to_vec();

    // Temporarily apply prefix assignments (FOO=bar cmd ...)
    let mut saved_vars: Vec<(String, Option<String>, bool)> = Vec::new();
    for (name, val_word) in &sc.assignments {
        let val = expand_word_single(val_word, state, cancel);
        let prev = state.env.get(name).cloned();
        let was_exp = state.exported.contains(name);
        saved_vars.push((name.clone(), prev, was_exp));
        state.set_var(name, val, true);
    }

    let code = with_redirs(&sc.redirs, state, stdin, stdout, stderr, cancel, |st, si, so, se, redirected| {
        // Function call
        if let Some(func) = st.functions.get(&cmd).cloned() {
            let old_args = std::mem::replace(&mut st.positional_args, args.clone());
            let rc = eval_statements(&func.body, st, si, so, se, cancel, direct_console && !redirected);
            st.positional_args = old_args;
            let final_rc = st.return_code.take().unwrap_or(rc);
            return final_rc;
        }

        // Tier 1: Built-ins (run in-process with ShellState)
        if let Some(code) = builtins::run_builtin(&cmd, &args, st, si, so, se) {
            return code;
        }

        // Tier 2 & 3: Native commands, mappings.toml, or PATH fallback
        let out_tty = direct_console && !redirected && is_stdout_tty();
        let in_tty = is_stdin_tty() && !has_piped_stdin && !redirected;
        let color = st.color_enabled && out_tty;

        let mut ctx = CommandContext {
            stdin: si,
            stdout: so,
            stderr: se,
            cwd: st.cwd.clone(),
            env: st.env.clone(),
            cancel: cancel.clone(),
            color,
            stdout_is_tty: out_tty,
            stdin_is_tty: in_tty,
            has_piped_stdin: has_piped_stdin || redirected,
            direct_console: direct_console && !redirected && !has_piped_stdin,
            mappings: st.mappings.clone(),
        };
        run_non_builtin(&cmd, &args, &mut ctx)
    });

    // Restore prefix assignments
    for (name, prev, was_exp) in saved_vars {
        if let Some(v) = prev {
            state.env.insert(name.clone(), v);
        } else {
            state.env.remove(&name);
        }
        if !was_exp {
            state.exported.remove(&name);
        }
    }

    code
}

/// Expands a word without globbing (for redirections, assignments, here-strings).
pub fn expand_word_single(word: &Word, state: &mut ShellState, cancel: &Arc<AtomicBool>) -> String {
    let (s, _) = expand_parts(&word.parts, state, cancel, false);
    s
}

/// Expands a word with variable expansion, command substitution, tilde expansion, and unquoted globbing.
pub fn expand_word(word: &Word, state: &mut ShellState, cancel: &Arc<AtomicBool>) -> Vec<String> {
    // Handle `~` expansion only if first part is literal starting with `~`
    let mut parts = word.parts.clone();
    if let Some(WordPart::Literal(s)) = parts.first_mut() {
        if s == "~" || s.starts_with("~/") || s.starts_with("~\\") {
            let expanded = expand_tilde(s, &state.home_linux());
            *s = expanded;
        }
    }

    let (text, allow_glob) = expand_parts(&parts, state, cancel, true);

    if allow_glob && has_glob_meta(&text) {
        expand_glob(&text, &state.cwd, &state.home_linux())
    } else {
        vec![text]
    }
}

fn expand_parts(
    parts: &[WordPart],
    state: &mut ShellState,
    cancel: &Arc<AtomicBool>,
    track_glob: bool,
) -> (String, bool) {
    let mut out = String::new();
    let mut allow_glob = false;

    for p in parts {
        match p {
            WordPart::Literal(s) => {
                if track_glob && has_glob_meta(s) {
                    allow_glob = true;
                }
                out.push_str(s);
            }
            WordPart::SingleQuoted(s) => {
                out.push_str(s);
            }
            WordPart::DoubleQuoted(inner) => {
                let (s, _) = expand_parts(inner, state, cancel, false);
                out.push_str(&s);
            }
            WordPart::Variable(name) => {
                // Support basic ${VAR:-default} and ${#VAR}
                if let Some(stripped) = name.strip_prefix('#') {
                    let v = state.get_var(stripped).unwrap_or_default();
                    out.push_str(&v.chars().count().to_string());
                } else if let Some((var, default)) = name.split_once(":-") {
                    let v = state.get_var(var).unwrap_or_default();
                    if v.is_empty() {
                        out.push_str(default);
                    } else {
                        out.push_str(&v);
                    }
                } else if let Some(val) = state.get_var(name) {
                    out.push_str(&val);
                }
            }
            WordPart::CommandSubst(cmd_str) => {
                let captured = eval_command_subst(cmd_str, state, cancel);
                out.push_str(&captured);
            }
        }
    }

    (out, allow_glob)
}

/// Executes `$(...)` and returns captured stdout with trailing newlines stripped.
pub fn eval_command_subst(cmd_str: &str, state: &mut ShellState, cancel: &Arc<AtomicBool>) -> String {
    let Ok(stmts) = parse(cmd_str) else {
        return String::new();
    };
    let mut sub_state = state.clone();
    sub_state.interactive = false;
    let mut empty_in = Cursor::new(Vec::<u8>::new());
    let mut buf = Vec::new();
    let mut err = io::stderr();
    let code = eval_statements(&stmts, &mut sub_state, &mut empty_in, &mut buf, &mut err, cancel, false);
    state.last_status = code;
    let s = String::from_utf8_lossy(&buf).replace("\r\n", "\n");
    s.trim_end_matches('\n').to_string()
}

fn quote_if_needed(s: &str) -> String {
    if s.contains(' ') || s.contains('\t') || s.contains('"') || s.contains('$') || s.contains('*') {
        format!("'{}'", s.replace('\'', "'\\''"))
    } else {
        s.to_string()
    }
}

#[allow(dead_code)]
pub fn check_executable(name: &str, env: &BTreeMap<String, String>, cwd: &std::path::Path, home: &str) -> bool {
    find_on_path(name, env, cwd, home).is_some()
}
