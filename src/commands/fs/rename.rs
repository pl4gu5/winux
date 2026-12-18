use regex::Regex;
use std::fs;

use crate::commands::{format_io_err, has_help_flag, CommandContext};

pub fn run(args: &[String], ctx: &mut CommandContext<'_>) -> i32 {
    if has_help_flag(args) || args.is_empty() {
        ctx.writeln_out("Usage: rename [OPTION]... EXPRESSION REPLACEMENT FILE...");
        ctx.writeln_out("   or: rename [OPTION]... 's/PATTERN/REPLACEMENT/[g]' FILE...");
        ctx.writeln_out("Rename the specified files by replacing the first occurrence of EXPRESSION.");
        ctx.writeln_out("  -v, --verbose  explain what is being done");
        ctx.writeln_out("  -n, --no-act   show what would be renamed without modifying files");
        ctx.writeln_out("      --help     display this help and exit");
        return if args.is_empty() { 1 } else { 0 };
    }

    let mut verbose = false;
    let mut dry_run = false;
    let mut pos = Vec::new();
    for a in args {
        match a.as_str() {
            "-v" | "--verbose" => verbose = true,
            "-n" | "--no-act" => dry_run = true,
            "-vn" | "-nv" => {
                verbose = true;
                dry_run = true;
            }
            _ if a.starts_with('-') && a.len() > 1 => {
                ctx.eprintln_err(&format!("rename: invalid option -- '{}'", &a[1..]));
                return 1;
            }
            _ => pos.push(a.clone()),
        }
    }

    // Detect Perl-style `s/pat/rep/[g]` vs util-linux `expr replacement files...`
    let (files, transform): (Vec<String>, Box<dyn Fn(&str) -> String>) =
        if let Some(expr) = pos.first().and_then(|s| parse_subst(s)) {
            if pos.len() < 2 {
                ctx.eprintln_err("rename: missing file operand");
                return 1;
            }
            let (re, rep, global) = expr;
            (
                pos[1..].to_vec(),
                Box::new(move |name: &str| {
                    if global {
                        re.replace_all(name, rep.as_str()).to_string()
                    } else {
                        re.replace(name, rep.as_str()).to_string()
                    }
                }),
            )
        } else {
            if pos.len() < 3 {
                ctx.eprintln_err("rename: not enough arguments (see 'rename --help')");
                return 1;
            }
            let old = pos[0].clone();
            let new = pos[1].clone();
            (
                pos[2..].to_vec(),
                Box::new(move |name: &str| name.replacen(&old, &new, 1)),
            )
        };

    let mut rc = 0;
    for f in &files {
        let src = ctx.resolve_path(f);
        if !src.exists() {
            ctx.eprintln_err(&format!("rename: {}: No such file or directory", f));
            rc = 1;
            continue;
        }
        let Some(orig_name) = src.file_name().and_then(|s| s.to_str()) else {
            continue;
        };
        let new_name = transform(orig_name);
        if new_name == orig_name {
            continue;
        }
        let dst = src.with_file_name(&new_name);
        if dry_run {
            ctx.writeln_out(&format!("rename({}, {})", f, new_name));
            continue;
        }
        match fs::rename(&src, &dst) {
            Ok(()) => {
                if verbose {
                    ctx.writeln_out(&format!("`{}' -> `{}'", f, new_name));
                }
            }
            Err(e) => {
                ctx.eprintln_err(&format!("rename: {}: {}", f, format_io_err(&e)));
                rc = 1;
            }
        }
    }
    rc
}

fn parse_subst(expr: &str) -> Option<(Regex, String, bool)> {
    let rest = expr.strip_prefix('s')?;
    let delim = rest.chars().next()?;
    let inner = &rest[delim.len_utf8()..];
    let parts: Vec<&str> = inner.split(delim).collect();
    if parts.len() < 2 {
        return None;
    }
    let re = Regex::new(parts[0]).ok()?;
    let rep = parts[1].replace('&', "$0");
    let global = parts.get(2).map(|f| f.contains('g')).unwrap_or(false);
    Some((re, rep, global))
}
