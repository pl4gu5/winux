use similar::TextDiff;
use std::fs;

use crate::commands::{format_io_err, has_help_flag, CommandContext};

pub fn run(args: &[String], ctx: &mut CommandContext<'_>) -> i32 {
    if has_help_flag(args) {
        ctx.writeln_out("Usage: diff [OPTION]... FILE1 FILE2");
        ctx.writeln_out("Compare FILEs line by line.");
        ctx.writeln_out("  -u, --unified      output unified context (default)");
        ctx.writeln_out("  -q, --brief        report only when files differ");
        ctx.writeln_out("  -i, --ignore-case  ignore case differences");
        ctx.writeln_out("      --help         display this help and exit");
        return 0;
    }

    let mut brief = false;
    let mut ignore_case = false;
    let mut files = Vec::new();
    for arg in args {
        match arg.as_str() {
            "-u" | "--unified" => {}
            "-q" | "--brief" => brief = true,
            "-i" | "--ignore-case" => ignore_case = true,
            _ if arg.starts_with('-') && arg.len() > 1 => {
                for ch in arg[1..].chars() {
                    match ch {
                        'u' => {}
                        'q' => brief = true,
                        'i' => ignore_case = true,
                        _ => {}
                    }
                }
            }
            _ => files.push(arg.clone()),
        }
    }

    if files.len() < 2 {
        ctx.eprintln_err("diff: missing operand");
        return 2;
    }

    let p1 = ctx.resolve_path(&files[0]);
    let p2 = ctx.resolve_path(&files[1]);
    let c1 = match fs::read_to_string(&p1) {
        Ok(s) => s,
        Err(e) => {
            ctx.eprintln_err(&format!("diff: {}: {}", files[0], format_io_err(&e)));
            return 2;
        }
    };
    let c2 = match fs::read_to_string(&p2) {
        Ok(s) => s,
        Err(e) => {
            ctx.eprintln_err(&format!("diff: {}: {}", files[1], format_io_err(&e)));
            return 2;
        }
    };

    let same = if ignore_case {
        c1.to_lowercase() == c2.to_lowercase()
    } else {
        c1 == c2
    };
    if same {
        return 0;
    }
    if brief {
        ctx.writeln_out(&format!("Files {} and {} differ", files[0], files[1]));
        return 1;
    }

    let diff = TextDiff::from_lines(&c1, &c2);
    let unified = diff
        .unified_diff()
        .context_radius(3)
        .header(&files[0], &files[1])
        .to_string();

    if ctx.color {
        for line in unified.lines() {
            if line.starts_with("+++") || line.starts_with("---") {
                ctx.writeln_out(&format!("\x1b[1m{}\x1b[0m", line));
            } else if line.starts_with("@@") {
                ctx.writeln_out(&format!("\x1b[36m{}\x1b[0m", line));
            } else if line.starts_with('+') {
                ctx.writeln_out(&format!("\x1b[32m{}\x1b[0m", line));
            } else if line.starts_with('-') {
                ctx.writeln_out(&format!("\x1b[31m{}\x1b[0m", line));
            } else {
                ctx.writeln_out(line);
            }
        }
    } else {
        ctx.write_out(unified.as_bytes());
    }
    1
}
