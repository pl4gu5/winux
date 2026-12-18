use std::fs;
use std::path::PathBuf;

use crate::commands::{format_io_err, has_help_flag, CommandContext};
use crate::path::to_linux_path;

pub fn run(args: &[String], ctx: &mut CommandContext<'_>) -> i32 {
    if has_help_flag(args) || args.is_empty() {
        ctx.writeln_out("Usage: realpath [OPTION]... FILE...");
        ctx.writeln_out("Print the resolved absolute file name.");
        ctx.writeln_out("  -e, --canonicalize-existing  all components of the path must exist");
        ctx.writeln_out("  -m, --canonicalize-missing   no path components need exist");
        ctx.writeln_out("  -s, --no-symlinks            don't expand symlinks");
        ctx.writeln_out("      --help                   display this help and exit");
        return if args.is_empty() { 1 } else { 0 };
    }

    let mut must_exist = false;
    let mut no_symlinks = false;
    let mut allow_missing = false;
    let mut files = Vec::new();

    for a in args {
        match a.as_str() {
            "-e" | "--canonicalize-existing" => must_exist = true,
            "-m" | "--canonicalize-missing" => allow_missing = true,
            "-s" | "--strip" | "--no-symlinks" => no_symlinks = true,
            _ if a.starts_with('-') && a.len() > 1 => {
                ctx.eprintln_err(&format!("realpath: invalid option -- '{}'", &a[1..]));
                return 1;
            }
            _ => files.push(a.clone()),
        }
    }

    if files.is_empty() {
        ctx.eprintln_err("realpath: missing operand");
        return 1;
    }

    let mut rc = 0;
    for f in &files {
        let wp = ctx.resolve_path(f);
        if no_symlinks {
            if must_exist && !wp.exists() {
                ctx.eprintln_err(&format!("realpath: {}: No such file or directory", f));
                rc = 1;
                continue;
            }
            ctx.writeln_out(&to_linux_path(&wp));
            continue;
        }

        match fs::canonicalize(&wp) {
            Ok(canon) => {
                let s = canon.to_string_lossy();
                let cleaned = s.strip_prefix(r"\\?\").unwrap_or(&s);
                ctx.writeln_out(&to_linux_path(&PathBuf::from(cleaned)));
            }
            Err(e) => {
                if allow_missing && !must_exist {
                    ctx.writeln_out(&to_linux_path(&wp));
                } else {
                    ctx.eprintln_err(&format!("realpath: {}: {}", f, format_io_err(&e)));
                    rc = 1;
                }
            }
        }
    }
    rc
}
