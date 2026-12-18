use std::fs::{File, OpenOptions};
use std::io::Write;

use crate::commands::{format_io_err, has_help_flag, CommandContext};

pub fn run(args: &[String], ctx: &mut CommandContext<'_>) -> i32 {
    if has_help_flag(args) || (args.is_empty() && ctx.is_bare_interactive_stdin()) {
        ctx.writeln_out("Usage: tee [OPTION]... [FILE]...");
        ctx.writeln_out("Copy standard input to each FILE, and also to standard output.");
        ctx.writeln_out("  -a, --append  append to the given FILEs, do not overwrite");
        ctx.writeln_out("      --help    display this help and exit");
        return 0;
    }

    let mut append = false;
    let mut file_names = Vec::new();
    for arg in args {
        match arg.as_str() {
            "-a" | "--append" => append = true,
            _ if arg.starts_with('-') && arg.len() > 1 => {
                ctx.eprintln_err(&format!("tee: invalid option -- '{}'", &arg[1..]));
                return 1;
            }
            _ => file_names.push(arg.clone()),
        }
    }

    let mut files: Vec<File> = Vec::new();
    let mut rc = 0;
    for name in &file_names {
        let path = ctx.resolve_path(name);
        match OpenOptions::new()
            .write(true)
            .create(true)
            .append(append)
            .truncate(!append)
            .open(&path)
        {
            Ok(f) => files.push(f),
            Err(e) => {
                ctx.eprintln_err(&format!("tee: {}: {}", name, format_io_err(&e)));
                rc = 1;
            }
        }
    }

    let mut buf = [0u8; 8192];
    loop {
        if ctx.is_cancelled() {
            return 130;
        }
        match ctx.stdin.read(&mut buf) {
            Ok(0) => break,
            Ok(n) => {
                let chunk = &buf[..n];
                let _ = ctx.write_out(chunk);
                for f in &mut files {
                    let _ = f.write_all(chunk);
                    let _ = f.flush();
                }
            }
            Err(_) => break,
        }
    }
    rc
}
