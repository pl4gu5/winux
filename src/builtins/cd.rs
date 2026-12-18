use std::io::Write;

use crate::path::to_linux_path;
use crate::state::ShellState;

pub fn run(args: &[String], state: &mut ShellState, stdout: &mut dyn Write, stderr: &mut dyn Write) -> i32 {
    if args.iter().any(|a| a == "--help") {
        let _ = writeln!(stdout, "Usage: cd [DIR]\nChange the shell working directory.");
        let _ = writeln!(stdout, "  -   Change to previous directory ($OLDPWD)\n  ~   Change to home directory ($HOME)");
        return 0;
    }

    let mut print_dir = false;
    let target_str = match args.first().map(|s| s.as_str()) {
        None => state.home_linux(),
        Some("-") => {
            print_dir = true;
            state.get_var("OLDPWD").unwrap_or_else(|| state.home_linux())
        }
        Some(p) => p.to_string(),
    };

    let target = state.resolve_path(&target_str);
    if !target.exists() {
        let _ = writeln!(stderr, "bash: cd: {}: No such file or directory", target_str);
        return 1;
    }
    if !target.is_dir() {
        let _ = writeln!(stderr, "bash: cd: {}: Not a directory", target_str);
        return 1;
    }

    let canonical = dunce_strip(&target);
    if let Err(e) = std::env::set_current_dir(&canonical) {
        let _ = writeln!(stderr, "bash: cd: {}: {}", target_str, crate::exec::eval::format_io_err(&e));
        return 1;
    }

    let old_pwd = to_linux_path(&state.cwd);
    let new_pwd = to_linux_path(&canonical);
    state.cwd = canonical;
    state.set_var("OLDPWD", old_pwd, true);
    state.set_var("PWD", new_pwd.clone(), true);

    if print_dir {
        let _ = writeln!(stdout, "{}", new_pwd);
    }
    0
}

fn dunce_strip(p: &std::path::Path) -> std::path::PathBuf {
    match std::fs::canonicalize(p) {
        Ok(canon) => {
            let s = canon.to_string_lossy();
            if let Some(stripped) = s.strip_prefix(r"\\?\") {
                std::path::PathBuf::from(stripped)
            } else {
                canon
            }
        }
        Err(_) => p.to_path_buf(),
    }
}
