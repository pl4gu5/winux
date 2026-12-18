use std::fs;

use crate::commands::{format_io_err, has_help_flag, CommandContext};

pub fn run(args: &[String], ctx: &mut CommandContext<'_>) -> i32 {
    if has_help_flag(args) {
        ctx.writeln_out("Usage: mkdir [OPTION]... DIRECTORY...");
        ctx.writeln_out("Create the DIRECTORY(ies), if they do not already exist.");
        ctx.writeln_out("  -p, --parents  no error if existing, make parent directories as needed");
        ctx.writeln_out("  -v, --verbose  print a message for each created directory");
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
            _ if arg.starts_with('-') && arg.len() > 1 => {
                ctx.eprintln_err(&format!("mkdir: invalid option -- '{}'", &arg[1..]));
                return 1;
            }
            _ => dirs.push(arg.clone()),
        }
    }

    if dirs.is_empty() {
        ctx.eprintln_err("mkdir: missing operand");
        return 1;
    }

    let mut rc = 0;
    for d in &dirs {
        let path = ctx.resolve_path(d);
        let res = if parents {
            let existed = path.exists();
            let r = fs::create_dir_all(&path);
            if r.is_ok() && !existed && verbose {
                ctx.writeln_out(&format!("mkdir: created directory '{}'", d));
            }
            r
        } else {
            let r = fs::create_dir(&path);
            if r.is_ok() && verbose {
                ctx.writeln_out(&format!("mkdir: created directory '{}'", d));
            }
            r
        };
        if let Err(e) = res {
            let msg = if e.kind() == std::io::ErrorKind::AlreadyExists {
                "File exists".to_string()
            } else {
                format_io_err(&e)
            };
            ctx.eprintln_err(&format!("mkdir: cannot create directory '{}': {}", d, msg));
            rc = 1;
        }
    }
    rc
}
