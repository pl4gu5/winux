use std::fs::File;
use std::io::{BufRead, BufReader};

use crate::commands::{format_io_err, has_help_flag, CommandContext};

pub fn run(args: &[String], ctx: &mut CommandContext<'_>) -> i32 {
    if has_help_flag(args) || (args.is_empty() && ctx.is_bare_interactive_stdin()) {
        ctx.writeln_out("Usage: uniq [OPTION]... [INPUT [OUTPUT]]");
        ctx.writeln_out("Filter adjacent matching lines from INPUT (or standard input).");
        ctx.writeln_out("  -c, --count        prefix lines by the number of occurrences");
        ctx.writeln_out("  -d, --repeated     only print duplicate lines, one for each group");
        ctx.writeln_out("  -u, --unique       only print unique lines");
        ctx.writeln_out("  -i, --ignore-case  ignore differences in case when comparing");
        ctx.writeln_out("      --help         display this help and exit");
        return 0;
    }

    let mut count = false;
    let mut repeated = false;
    let mut unique_only = false;
    let mut ignore_case = false;
    let mut files = Vec::new();

    for arg in args {
        match arg.as_str() {
            "--count" => count = true,
            "--repeated" => repeated = true,
            "--unique" => unique_only = true,
            "--ignore-case" => ignore_case = true,
            "-" => files.push("-".to_string()),
            _ if arg.starts_with('-') && arg.len() > 1 => {
                for ch in arg[1..].chars() {
                    match ch {
                        'c' => count = true,
                        'd' => repeated = true,
                        'u' => unique_only = true,
                        'i' => ignore_case = true,
                        _ => {
                            ctx.eprintln_err(&format!("uniq: invalid option -- '{}'", ch));
                            return 1;
                        }
                    }
                }
            }
            _ => files.push(arg.clone()),
        }
    }

    let lines: Vec<String> = match files.first().map(|s| s.as_str()) {
        None | Some("-") => BufReader::new(&mut *ctx.stdin).lines().flatten().collect(),
        Some(f) => {
            let path = ctx.resolve_path(f);
            match File::open(&path) {
                Ok(file) => BufReader::new(file).lines().flatten().collect(),
                Err(e) => {
                    ctx.eprintln_err(&format!("uniq: {}: {}", f, format_io_err(&e)));
                    return 1;
                }
            }
        }
    };

    let eq = |a: &str, b: &str| {
        if ignore_case {
            a.eq_ignore_ascii_case(b)
        } else {
            a == b
        }
    };

    let mut i = 0;
    while i < lines.len() {
        let mut j = i + 1;
        while j < lines.len() && eq(&lines[i], &lines[j]) {
            j += 1;
        }
        let n = j - i;
        let emit = if repeated {
            n > 1
        } else if unique_only {
            n == 1
        } else {
            true
        };
        if emit {
            let out = if count {
                format!("{:>7} {}", n, lines[i])
            } else {
                lines[i].clone()
            };
            if !ctx.writeln_out(&out) {
                break;
            }
        }
        i = j;
    }
    0
}
