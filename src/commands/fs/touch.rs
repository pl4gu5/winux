use std::fs::{File, OpenOptions};

use crate::commands::{format_io_err, has_help_flag, CommandContext};

pub fn run(args: &[String], ctx: &mut CommandContext<'_>) -> i32 {
    if has_help_flag(args) {
        ctx.writeln_out("Usage: touch [OPTION]... FILE...");
        ctx.writeln_out("Update the access and modification times of each FILE to the current time.");
        ctx.writeln_out("A FILE argument that does not exist is created empty, unless -c is supplied.");
        ctx.writeln_out("  -c, --no-create  do not create any files");
        ctx.writeln_out("      --help       display this help and exit");
        return 0;
    }

    let mut no_create = false;
    let mut files = Vec::new();
    for arg in args {
        match arg.as_str() {
            "-c" | "--no-create" => no_create = true,
            "-a" | "-m" => {}
            _ if arg.starts_with('-') && arg.len() > 1 => {
                ctx.eprintln_err(&format!("touch: invalid option -- '{}'", &arg[1..]));
                return 1;
            }
            _ => files.push(arg.clone()),
        }
    }

    if files.is_empty() {
        ctx.eprintln_err("touch: missing file operand");
        return 1;
    }

    let mut rc = 0;
    let now = std::time::SystemTime::now();
    for f in &files {
        let path = ctx.resolve_path(f);
        if path.exists() {
            if let Ok(file) = OpenOptions::new().write(true).open(&path) {
                let _ = file.set_modified(now);
            }
        } else if !no_create {
            if let Err(e) = File::create(&path) {
                ctx.eprintln_err(&format!("touch: cannot touch '{}': {}", f, format_io_err(&e)));
                rc = 1;
            }
        }
    }
    rc
}
