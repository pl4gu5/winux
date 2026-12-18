use std::fs;

use crate::commands::{format_io_err, has_help_flag, CommandContext};

pub fn run(args: &[String], ctx: &mut CommandContext<'_>) -> i32 {
    if has_help_flag(args) {
        ctx.writeln_out("Usage: rmdir [OPTION]... DIRECTORY...");
        ctx.writeln_out("Remove the DIRECTORY(ies), if they are empty.");
        ctx.writeln_out("  -p, --parents  remove DIRECTORY and its ancestors");
        ctx.writeln_out("  -v, --verbose  output a diagnostic for every directory processed");
        ctx.writeln_out("      --help     display this help and exit");
        return 0;
    }

    let mut parents = false;
    let mut verbose = false;
    let mut dirs = Vec::new();
    for arg in args {
        match arg.as_str() {
            "-p" | "--parents" => parents = true,
            "-v" | "--verbose" => verbose = true,
            "-pv" | "-vp" => {
                parents = true;
                verbose = true;
            }
            _ => dirs.push(arg.clone()),
        }
    }

    if dirs.is_empty() {
        ctx.eprintln_err("rmdir: missing operand");
        return 1;
    }

    let mut rc = 0;
    for d in &dirs {
        let mut path = ctx.resolve_path(d);
        match fs::remove_dir(&path) {
            Ok(()) => {
                if verbose {
                    ctx.writeln_out(&format!("rmdir: removing directory, '{}'", d));
                }
                if parents {
                    while let Some(parent) = path.parent() {
                        if parent == ctx.cwd || parent.as_os_str().is_empty() {
                            break;
                        }
                        if fs::remove_dir(parent).is_ok() {
                            if verbose {
                                ctx.writeln_out(&format!(
                                    "rmdir: removing directory, '{}'",
                                    crate::path::to_linux_path(parent)
                                ));
                            }
                            path = parent.to_path_buf();
                        } else {
                            break;
                        }
                    }
                }
            }
            Err(e) => {
                ctx.eprintln_err(&format!("rmdir: failed to remove '{}': {}", d, format_io_err(&e)));
                rc = 1;
            }
        }
    }
    rc
}
