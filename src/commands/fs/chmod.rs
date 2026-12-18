use std::fs;
use std::path::Path;

use crate::commands::{format_io_err, has_help_flag, CommandContext};

pub fn run(args: &[String], ctx: &mut CommandContext<'_>) -> i32 {
    if has_help_flag(args) || args.is_empty() {
        ctx.writeln_out("Usage: chmod [OPTION]... MODE FILE...");
        ctx.writeln_out("Change file mode bits (on Windows, write bits map to the NTFS read-only attribute).");
        ctx.writeln_out("  -R, --recursive  change files and directories recursively");
        ctx.writeln_out("  -v, --verbose    output a diagnostic for every file processed");
        ctx.writeln_out("  MODE             octal (e.g. 444, 644, 755) or symbolic (+w, -w, u+w, a-w)");
        ctx.writeln_out("      --help       display this help and exit");
        return if args.is_empty() { 1 } else { 0 };
    }

    let mut recursive = false;
    let mut verbose = false;
    let mut positional = Vec::new();
    for a in args {
        if positional.is_empty() && a.starts_with('-') && a.len() > 1 {
            // Keep symbolic modes like -w, -r, -x as positional mode operand
            if matches!(a.as_str(), "-w" | "-r" | "-x") {
                positional.push(a.clone());
                continue;
            }
            match a.as_str() {
                "--recursive" => recursive = true,
                "--verbose" => verbose = true,
                _ if a[1..].chars().all(|c| c == 'R' || c == 'r' || c == 'v') => {
                    for c in a[1..].chars() {
                        match c {
                            'R' | 'r' => recursive = true,
                            'v' => verbose = true,
                            _ => {}
                        }
                    }
                }
                _ => positional.push(a.clone()),
            }
        } else {
            positional.push(a.clone());
        }
    }

    if positional.len() < 2 {
        ctx.eprintln_err("chmod: missing operand");
        return 1;
    }

    let mode = &positional[0];
    let readonly_opt = parse_readonly(mode);
    let mut rc = 0;

    for f in &positional[1..] {
        let path = ctx.resolve_path(f);
        if !path.exists() {
            ctx.eprintln_err(&format!("chmod: cannot access '{}': No such file or directory", f));
            rc = 1;
            continue;
        }
        if recursive && path.is_dir() {
            if apply_recursive(&path, f, mode, readonly_opt, verbose, ctx) != 0 {
                rc = 1;
            }
        } else if apply_one(&path, f, mode, readonly_opt, verbose, ctx) != 0 {
            rc = 1;
        }
    }
    rc
}

fn parse_readonly(mode: &str) -> Option<bool> {
    // Octal modes: check owner write bit (2)
    let stripped = mode.trim_start_matches('0');
    if !mode.is_empty() && mode.chars().all(|c| ('0'..='7').contains(&c)) {
        if let Ok(oct) = u32::from_str_radix(if stripped.is_empty() { "0" } else { stripped }, 8) {
            let owner_writable = (oct & 0o200) != 0;
            return Some(!owner_writable);
        }
    }
    // Symbolic modes
    if mode.contains("-w") {
        return Some(true);
    }
    if mode.contains("+w") {
        return Some(false);
    }
    None
}

fn apply_one(
    path: &Path,
    label: &str,
    mode: &str,
    readonly_opt: Option<bool>,
    verbose: bool,
    ctx: &mut CommandContext<'_>,
) -> i32 {
    let meta = match fs::metadata(path) {
        Ok(m) => m,
        Err(e) => {
            ctx.eprintln_err(&format!("chmod: cannot access '{}': {}", label, format_io_err(&e)));
            return 1;
        }
    };
    if let Some(ro) = readonly_opt {
        let mut perms = meta.permissions();
        perms.set_readonly(ro);
        if let Err(e) = fs::set_permissions(path, perms) {
            ctx.eprintln_err(&format!("chmod: changing permissions of '{}': {}", label, format_io_err(&e)));
            return 1;
        }
        if verbose {
            let state = if ro { "read-only" } else { "writable" };
            ctx.writeln_out(&format!("mode of '{}' changed to {} ({})", label, mode, state));
        }
    } else if verbose {
        ctx.writeln_out(&format!("mode of '{}' retained as {}", label, mode));
    }
    0
}

fn apply_recursive(
    dir: &Path,
    label: &str,
    mode: &str,
    readonly_opt: Option<bool>,
    verbose: bool,
    ctx: &mut CommandContext<'_>,
) -> i32 {
    let mut rc = apply_one(dir, label, mode, readonly_opt, verbose, ctx);
    if let Ok(entries) = fs::read_dir(dir) {
        for entry in entries.flatten() {
            let ep = entry.path();
            let el = format!("{}/{}", label.trim_end_matches('/'), entry.file_name().to_string_lossy());
            if ep.is_dir() {
                if apply_recursive(&ep, &el, mode, readonly_opt, verbose, ctx) != 0 {
                    rc = 1;
                }
            } else if apply_one(&ep, &el, mode, readonly_opt, verbose, ctx) != 0 {
                rc = 1;
            }
        }
    }
    rc
}
