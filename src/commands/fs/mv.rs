use std::fs;

use crate::commands::{format_io_err, has_help_flag, CommandContext};

pub fn run(args: &[String], ctx: &mut CommandContext<'_>) -> i32 {
    if has_help_flag(args) {
        ctx.writeln_out("Usage: mv [OPTION]... SOURCE... DEST");
        ctx.writeln_out("Rename SOURCE to DEST, or move SOURCE(s) to DIRECTORY.");
        ctx.writeln_out("  -f, --force       do not prompt before overwriting");
        ctx.writeln_out("  -n, --no-clobber  do not overwrite an existing file");
        ctx.writeln_out("  -v, --verbose     explain what is being done");
        ctx.writeln_out("      --help        display this help and exit");
        return 0;
    }

    let mut verbose = false;
    let mut force = false;
    let mut no_clobber = false;
    let mut paths = Vec::new();
    let mut end_opts = false;

    for arg in args {
        if end_opts {
            paths.push(arg.clone());
            continue;
        }
        if arg == "--" {
            end_opts = true;
            continue;
        }
        match arg.as_str() {
            "--verbose" => verbose = true,
            "--force" => force = true,
            "--no-clobber" => no_clobber = true,
            _ if arg.starts_with('-') && arg.len() > 1 => {
                for ch in arg[1..].chars() {
                    match ch {
                        'v' => verbose = true,
                        'f' => force = true,
                        'n' => no_clobber = true,
                        _ => {
                            ctx.eprintln_err(&format!("mv: invalid option -- '{}'", ch));
                            return 1;
                        }
                    }
                }
            }
            _ => paths.push(arg.clone()),
        }
    }

    if paths.len() < 2 {
        ctx.eprintln_err("mv: missing file operand");
        return 1;
    }

    let dest_str = paths.pop().unwrap();
    let dest = ctx.resolve_path(&dest_str);
    let dest_is_dir = dest.is_dir();

    if paths.len() > 1 && !dest_is_dir {
        ctx.eprintln_err(&format!("mv: target '{}' is not a directory", dest_str));
        return 1;
    }

    let mut rc = 0;
    for src_str in &paths {
        let src = ctx.resolve_path(src_str);
        if !src.exists() && fs::symlink_metadata(&src).is_err() {
            ctx.eprintln_err(&format!("mv: cannot stat '{}': No such file or directory", src_str));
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

        if no_clobber && target.exists() {
            continue;
        }
        if force && target.exists() && target.is_file() {
            let _ = fs::remove_file(&target);
        }

        match fs::rename(&src, &target) {
            Ok(()) => {
                if verbose {
                    ctx.writeln_out(&format!("renamed '{}' -> '{}'", src_str, dest_str));
                }
            }
            Err(e) => {
                // Cross-drive fallback: copy + remove
                let copy_res = if src.is_dir() {
                    copy_dir_fallback(&src, &target).and_then(|_| fs::remove_dir_all(&src))
                } else {
                    fs::copy(&src, &target).and_then(|_| fs::remove_file(&src))
                };
                match copy_res {
                    Ok(()) => {
                        if verbose {
                            ctx.writeln_out(&format!("renamed '{}' -> '{}'", src_str, dest_str));
                        }
                    }
                    Err(_) => {
                        ctx.eprintln_err(&format!(
                            "mv: cannot move '{}' to '{}': {}",
                            src_str,
                            dest_str,
                            format_io_err(&e)
                        ));
                        rc = 1;
                    }
                }
            }
        }
    }
    rc
}

fn copy_dir_fallback(src: &std::path::Path, dst: &std::path::Path) -> std::io::Result<()> {
    fs::create_dir_all(dst)?;
    for entry in fs::read_dir(src)? {
        let entry = entry?;
        let s = entry.path();
        let d = dst.join(entry.file_name());
        if s.is_dir() {
            copy_dir_fallback(&s, &d)?;
        } else {
            fs::copy(&s, &d)?;
        }
    }
    Ok(())
}
