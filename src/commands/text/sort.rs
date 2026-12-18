use std::cmp::Ordering;
use std::fs::File;
use std::io::{BufRead, BufReader};

use crate::commands::{format_io_err, has_help_flag, CommandContext};

pub fn run(args: &[String], ctx: &mut CommandContext<'_>) -> i32 {
    if has_help_flag(args) || (args.is_empty() && ctx.is_bare_interactive_stdin()) {
        ctx.writeln_out("Usage: sort [OPTION]... [FILE]...");
        ctx.writeln_out("Write sorted concatenation of all FILE(s) to standard output.");
        ctx.writeln_out("  -r, --reverse          reverse the result of comparisons");
        ctx.writeln_out("  -n, --numeric-sort     compare according to string numerical value");
        ctx.writeln_out("  -u, --unique           output only unique lines");
        ctx.writeln_out("  -f, --ignore-case      fold lower case to upper case characters");
        ctx.writeln_out("  -k, --key=KEY          sort via a key field (1-based column)");
        ctx.writeln_out("  -t, --field-separator=SEP  use SEP instead of whitespace transition");
        ctx.writeln_out("      --help             display this help and exit");
        return 0;
    }

    let mut reverse = false;
    let mut numeric = false;
    let mut unique = false;
    let mut ignore_case = false;
    let mut key: Option<usize> = None;
    let mut sep: Option<char> = None;
    let mut files = Vec::new();
    let mut i = 0;

    while i < args.len() {
        let a = &args[i];
        if a == "-k" && i + 1 < args.len() {
            key = args[i + 1].split(',').next().and_then(|s| s.parse().ok());
            i += 2;
            continue;
        } else if a == "-t" && i + 1 < args.len() {
            sep = args[i + 1].chars().next();
            i += 2;
            continue;
        } else if a == "--reverse" {
            reverse = true;
        } else if a == "--numeric-sort" {
            numeric = true;
        } else if a == "--unique" {
            unique = true;
        } else if a == "--ignore-case" {
            ignore_case = true;
        } else if a.starts_with('-') && a.len() > 1 {
            for ch in a[1..].chars() {
                match ch {
                    'r' => reverse = true,
                    'n' => numeric = true,
                    'u' => unique = true,
                    'f' => ignore_case = true,
                    _ => {
                        ctx.eprintln_err(&format!("sort: invalid option -- '{}'", ch));
                        return 2;
                    }
                }
            }
        } else {
            files.push(a.clone());
        }
        i += 1;
    }

    let mut lines = Vec::new();
    let mut rc = 0;
    if files.is_empty() {
        for l in BufReader::new(&mut *ctx.stdin).lines().flatten() {
            lines.push(l);
        }
    } else {
        for f in &files {
            if f == "-" {
                for l in BufReader::new(&mut *ctx.stdin).lines().flatten() {
                    lines.push(l);
                }
            } else {
                let path = ctx.resolve_path(f);
                match File::open(&path) {
                    Ok(file) => {
                        for l in BufReader::new(file).lines().flatten() {
                            lines.push(l);
                        }
                    }
                    Err(e) => {
                        ctx.eprintln_err(&format!("sort: cannot read: {}: {}", f, format_io_err(&e)));
                        rc = 2;
                    }
                }
            }
        }
    }

    let extract_key = |s: &str| -> String {
        if let Some(k) = key {
            if k == 0 {
                return s.to_string();
            }
            if let Some(c) = sep {
                s.split(c).nth(k - 1).unwrap_or("").to_string()
            } else {
                s.split_whitespace().nth(k - 1).unwrap_or("").to_string()
            }
        } else {
            s.to_string()
        }
    };

    lines.sort_by(|a, b| {
        let ka = extract_key(a);
        let kb = extract_key(b);
        let ord = if numeric {
            let na = parse_leading_num(&ka);
            let nb = parse_leading_num(&kb);
            na.partial_cmp(&nb).unwrap_or(Ordering::Equal).then_with(|| a.cmp(b))
        } else if ignore_case {
            ka.to_lowercase().cmp(&kb.to_lowercase()).then_with(|| a.cmp(b))
        } else {
            ka.cmp(&kb).then_with(|| a.cmp(b))
        };
        if reverse { ord.reverse() } else { ord }
    });

    if unique {
        lines.dedup_by(|a, b| {
            let ka = extract_key(a);
            let kb = extract_key(b);
            if ignore_case {
                ka.eq_ignore_ascii_case(&kb)
            } else if numeric {
                parse_leading_num(&ka) == parse_leading_num(&kb)
            } else {
                ka == kb
            }
        });
    }

    for l in lines {
        if !ctx.writeln_out(&l) {
            break;
        }
    }
    rc
}

fn parse_leading_num(s: &str) -> f64 {
    let trimmed = s.trim_start();
    let mut end = 0;
    for (i, ch) in trimmed.char_indices() {
        if ch.is_ascii_digit() || ch == '.' || (i == 0 && (ch == '-' || ch == '+')) {
            end = i + ch.len_utf8();
        } else {
            break;
        }
    }
    trimmed[..end].parse::<f64>().unwrap_or(0.0)
}
