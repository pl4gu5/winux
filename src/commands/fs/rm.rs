use std::fs;
use std::path::Path;

use crate::commands::{format_io_err, has_help_flag, CommandContext};

#[derive(Default)]
struct RmOpts {
    recursive: bool,
    force: bool,
    verbose: bool,
    dir: bool,
    paths: Vec<String>,
}

pub fn run(args: &[String], ctx: &mut CommandContext<'_>) -> i32 {
    if has_help_flag(args) {
        ctx.writeln_out("Usage: rm [OPTION]... [FILE]...");
        ctx.writeln_out("Remove (unlink) the FILE(s).");
        ctx.writeln_out("  -f, --force      ignore nonexistent files and arguments");
        ctx.writeln_out("  -r, -R, --recursive  remove directories and their contents recursively");
        ctx.writeln_out("  -d, --dir        remove empty directories");
        ctx.writeln_out("  -v, --verbose    explain what is being done");
        ctx.writeln_out("      --help       display this help and exit");
        return 0;
    }

    let mut opts = RmOpts::default();
    let mut end_opts = false;

    for arg in args {
        if end_opts {
            opts.paths.push(arg.clone());
            continue;
        }
        if arg == "--" {
            end_opts = true;
            continue;
        }
        match arg.as_str() {
            "--force" => opts.force = true,
            "--recursive" => opts.recursive = true,
            "--verbose" => opts.verbose = true,
            "--dir" => opts.dir = true,
            _ if arg.starts_with('-') && arg.len() > 1 => {
                for ch in arg[1..].chars() {
                    match ch {
                        'f' => opts.force = true,
                        'r' | 'R' => opts.recursive = true,
                        'v' => opts.verbose = true,
                        'd' => opts.dir = true,
                        _ => {
                            ctx.eprintln_err(&format!("rm: invalid option -- '{}'", ch));
                            return 1;
                        }
                    }
                }
            }
            _ => opts.paths.push(arg.clone()),
        }
    }

    if opts.paths.is_empty() {
        if opts.force {
            return 0;
        }
        ctx.eprintln_err("rm: missing operand");
        return 1;
    }

    let mut rc = 0;
    for label in &opts.paths {
        // Basic safety check against wiping drive root `/`
        if label == "/" || label == "/*" || label == "C:\\" || label == "c:\\" {
            ctx.eprintln_err(&format!("rm: it is dangerous to operate recursively on '{}'", label));
            rc = 1;
            continue;
        }

        let path = ctx.resolve_path(label);
        let meta = match fs::symlink_metadata(&path) {
            Ok(m) => m,
            Err(_) => {
                if !opts.force {
                    ctx.eprintln_err(&format!("rm: cannot remove '{}': No such file or directory", label));
                    rc = 1;
                }
                continue;
            }
        };

        if meta.is_dir() && !meta.file_type().is_symlink() {
            if opts.recursive {
                if remove_dir_rec(&path, label, &opts, ctx) != 0 {
                    rc = 1;
                }
            } else if opts.dir {
                match fs::remove_dir(&path) {
                    Ok(()) => {
                        if opts.verbose {
                            ctx.writeln_out(&format!("removed directory '{}'", label));
                        }
                    }
                    Err(e) => {
                        ctx.eprintln_err(&format!("rm: cannot remove '{}': {}", label, format_io_err(&e)));
                        rc = 1;
                    }
                }
            } else {
                ctx.eprintln_err(&format!("rm: cannot remove '{}': Is a directory", label));
                rc = 1;
            }
        } else {
            if remove_file_force(&path, opts.force).is_ok() {
                if opts.verbose {
                    ctx.writeln_out(&format!("removed '{}'", label));
                }
            } else if let Err(e) = fs::remove_file(&path) {
                ctx.eprintln_err(&format!("rm: cannot remove '{}': {}", label, format_io_err(&e)));
                rc = 1;
            }
        }
    }
    rc
}

fn remove_file_force(path: &Path, force: bool) -> std::io::Result<()> {
    if force {
        if let Ok(meta) = fs::symlink_metadata(path) {
            if meta.permissions().readonly() {
                let mut perms = meta.permissions();
                perms.set_readonly(false);
                let _ = fs::set_permissions(path, perms);
            }
        }
    }
    fs::remove_file(path)
}

fn remove_dir_rec(path: &Path, label: &str, opts: &RmOpts, ctx: &mut CommandContext<'_>) -> i32 {
    let entries = match fs::read_dir(path) {
        Ok(r) => r,
        Err(e) => {
            ctx.eprintln_err(&format!("rm: cannot open directory '{}': {}", label, format_io_err(&e)));
            return 1;
        }
    };
    let mut rc = 0;
    for entry in entries.flatten() {
        let ep = entry.path();
        let el = format!("{}/{}", label.trim_end_matches('/'), entry.file_name().to_string_lossy());
        let meta = match fs::symlink_metadata(&ep) {
            Ok(m) => m,
            Err(_) => continue,
        };
        if meta.is_dir() && !meta.file_type().is_symlink() {
            if remove_dir_rec(&ep, &el, opts, ctx) != 0 {
                rc = 1;
            }
        } else if remove_file_force(&ep, opts.force).is_ok() {
            if opts.verbose {
                ctx.writeln_out(&format!("removed '{}'", el));
            }
        } else {
            ctx.eprintln_err(&format!("rm: cannot remove '{}': Permission denied", el));
            rc = 1;
        }
    }
    if opts.force {
        if let Ok(meta) = fs::symlink_metadata(path) {
            if meta.permissions().readonly() {
                let mut perms = meta.permissions();
                perms.set_readonly(false);
                let _ = fs::set_permissions(path, perms);
            }
        }
    }
    match fs::remove_dir(path) {
        Ok(()) => {
            if opts.verbose {
                ctx.writeln_out(&format!("removed directory '{}'", label));
            }
            rc
        }
        Err(e) => {
            ctx.eprintln_err(&format!("rm: cannot remove '{}': {}", label, format_io_err(&e)));
            1
        }
    }
}
