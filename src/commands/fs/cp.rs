use std::fs;
use std::path::Path;

use crate::commands::{format_io_err, has_help_flag, CommandContext};

#[derive(Default)]
struct CpOpts {
    recursive: bool,
    verbose: bool,
    force: bool,
    no_clobber: bool,
    paths: Vec<String>,
}

pub fn run(args: &[String], ctx: &mut CommandContext<'_>) -> i32 {
    if has_help_flag(args) {
        ctx.writeln_out("Usage: cp [OPTION]... SOURCE... DEST");
        ctx.writeln_out("Copy SOURCE to DEST, or multiple SOURCE(s) to DIRECTORY.");
        ctx.writeln_out("  -r, -R, --recursive  copy directories recursively");
        ctx.writeln_out("  -v, --verbose        explain what is being done");
        ctx.writeln_out("  -f, --force          overwrite existing files");
        ctx.writeln_out("  -n, --no-clobber     do not overwrite an existing file");
        ctx.writeln_out("      --help           display this help and exit");
        return 0;
    }

    let mut opts = CpOpts::default();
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
            "--recursive" => opts.recursive = true,
            "--verbose" => opts.verbose = true,
            "--force" => opts.force = true,
            "--no-clobber" => opts.no_clobber = true,
            _ if arg.starts_with('-') && arg.len() > 1 => {
                for ch in arg[1..].chars() {
                    match ch {
                        'r' | 'R' => opts.recursive = true,
                        'v' => opts.verbose = true,
                        'f' => opts.force = true,
                        'n' => opts.no_clobber = true,
                        'p' | 'a' => opts.recursive = true,
                        _ => {
                            ctx.eprintln_err(&format!("cp: invalid option -- '{}'", ch));
                            return 1;
                        }
                    }
                }
            }
            _ => opts.paths.push(arg.clone()),
        }
    }

    if opts.paths.len() < 2 {
        ctx.eprintln_err("cp: missing file operand");
        return 1;
    }

    let dest_str = opts.paths.pop().unwrap();
    let dest = ctx.resolve_path(&dest_str);
    let dest_is_dir = dest.is_dir();

    if opts.paths.len() > 1 && !dest_is_dir {
        ctx.eprintln_err(&format!("cp: target '{}' is not a directory", dest_str));
        return 1;
    }

    let mut rc = 0;
    for src_str in &opts.paths {
        let src = ctx.resolve_path(src_str);
        if !src.exists() {
            ctx.eprintln_err(&format!("cp: cannot stat '{}': No such file or directory", src_str));
            rc = 1;
            continue;
        }
        let target = if dest_is_dir {
            if let Some(name) = src.file_name() {
                dest.join(name)
            } else {
                dest.clone()
            }
        } else {
            dest.clone()
        };

        if src.is_dir() {
            if !opts.recursive {
                ctx.eprintln_err(&format!("cp: -r not specified; omitting directory '{}'", src_str));
                rc = 1;
                continue;
            }
            if copy_dir_recursive(&src, &target, src_str, &dest_str, &opts, ctx) != 0 {
                rc = 1;
            }
        } else if copy_file(&src, &target, src_str, &dest_str, &opts, ctx) != 0 {
            rc = 1;
        }
    }
    rc
}

fn copy_file(
    src: &Path,
    dst: &Path,
    src_label: &str,
    dst_label: &str,
    opts: &CpOpts,
    ctx: &mut CommandContext<'_>,
) -> i32 {
    if opts.no_clobber && dst.exists() {
        return 0;
    }
    if opts.force && dst.exists() {
        if let Ok(meta) = fs::metadata(dst) {
            if meta.permissions().readonly() {
                let mut perms = meta.permissions();
                perms.set_readonly(false);
                let _ = fs::set_permissions(dst, perms);
            }
        }
    }
    match fs::copy(src, dst) {
        Ok(_) => {
            if opts.verbose {
                ctx.writeln_out(&format!("'{}' -> '{}'", src_label, dst_label));
            }
            0
        }
        Err(e) => {
            ctx.eprintln_err(&format!("cp: cannot copy '{}' to '{}': {}", src_label, dst_label, format_io_err(&e)));
            1
        }
    }
}

fn copy_dir_recursive(
    src: &Path,
    dst: &Path,
    src_label: &str,
    dst_label: &str,
    opts: &CpOpts,
    ctx: &mut CommandContext<'_>,
) -> i32 {
    if ctx.is_cancelled() {
        return 130;
    }
    if !dst.exists() {
        if let Err(e) = fs::create_dir_all(dst) {
            ctx.eprintln_err(&format!("cp: cannot create directory '{}': {}", dst_label, format_io_err(&e)));
            return 1;
        }
    }
    let entries = match fs::read_dir(src) {
        Ok(r) => r,
        Err(e) => {
            ctx.eprintln_err(&format!("cp: cannot open directory '{}': {}", src_label, format_io_err(&e)));
            return 1;
        }
    };
    let mut rc = 0;
    for entry in entries.flatten() {
        let name = entry.file_name();
        let s = entry.path();
        let d = dst.join(&name);
        let ns = format!("{}/{}", src_label.trim_end_matches('/'), name.to_string_lossy());
        let nd = format!("{}/{}", dst_label.trim_end_matches('/'), name.to_string_lossy());
        if s.is_dir() {
            if copy_dir_recursive(&s, &d, &ns, &nd, opts, ctx) != 0 {
                rc = 1;
            }
        } else if copy_file(&s, &d, &ns, &nd, opts, ctx) != 0 {
            rc = 1;
        }
    }
    rc
}
