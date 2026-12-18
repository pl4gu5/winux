use std::fs;

use crate::commands::{format_io_err, has_help_flag, CommandContext};

pub fn run(args: &[String], ctx: &mut CommandContext<'_>) -> i32 {
    if has_help_flag(args) {
        ctx.writeln_out("Usage: ln [OPTION]... TARGET LINK_NAME");
        ctx.writeln_out("Create a hard link (or symbolic link with -s) to TARGET.");
        ctx.writeln_out("  -s, --symbolic  make symbolic links instead of hard links");
        ctx.writeln_out("  -f, --force     remove existing destination files");
        ctx.writeln_out("  -v, --verbose   print name of each linked file");
        ctx.writeln_out("      --help      display this help and exit");
        ctx.writeln_out("Note: symbolic links on Windows require Developer Mode or administrator rights.");
        return 0;
    }

    let mut symbolic = false;
    let mut force = false;
    let mut verbose = false;
    let mut paths = Vec::new();
    for arg in args {
        match arg.as_str() {
            "--symbolic" => symbolic = true,
            "--force" => force = true,
            "--verbose" => verbose = true,
            _ if arg.starts_with('-') && arg.len() > 1 => {
                for ch in arg[1..].chars() {
                    match ch {
                        's' => symbolic = true,
                        'f' => force = true,
                        'v' => verbose = true,
                        _ => {
                            ctx.eprintln_err(&format!("ln: invalid option -- '{}'", ch));
                            return 1;
                        }
                    }
                }
            }
            _ => paths.push(arg.clone()),
        }
    }

    if paths.len() < 2 {
        ctx.eprintln_err("ln: missing file operand");
        return 1;
    }

    let target_str = &paths[0];
    let link_str = &paths[1];
    let target = ctx.resolve_path(target_str);
    let link = ctx.resolve_path(link_str);

    if force && (link.exists() || fs::symlink_metadata(&link).is_ok()) {
        let _ = if link.is_dir() {
            fs::remove_dir(&link)
        } else {
            fs::remove_file(&link)
        };
    }

    let res = if symbolic {
        if target.is_dir() {
            std::os::windows::fs::symlink_dir(&target, &link)
        } else {
            std::os::windows::fs::symlink_file(&target, &link)
        }
    } else {
        fs::hard_link(&target, &link)
    };

    match res {
        Ok(()) => {
            if verbose {
                ctx.writeln_out(&format!("'{}' -> '{}'", link_str, target_str));
            }
            0
        }
        Err(e) => {
            let hint = if symbolic && e.raw_os_error() == Some(1314) {
                " (enable Windows Developer Mode or run with sudo)"
            } else {
                ""
            };
            ctx.eprintln_err(&format!(
                "ln: failed to create {} link '{}': {}{}",
                if symbolic { "symbolic" } else { "hard" },
                link_str,
                format_io_err(&e),
                hint
            ));
            1
        }
    }
}
