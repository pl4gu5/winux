use regex::Regex;
use std::fs::File;
use std::io::{BufRead, BufReader};

use crate::commands::{format_io_err, has_help_flag, CommandContext};

struct AwkRule {
    pattern: AwkPattern,
    action: String,
}

enum AwkPattern {
    Always,
    Begin,
    End,
    Regex(Regex),
}

pub fn run(args: &[String], ctx: &mut CommandContext<'_>) -> i32 {
    if has_help_flag(args) {
        ctx.writeln_out("Usage: awk [-F SEP] 'program' [FILE]...");
        ctx.writeln_out("Pattern scanning and processing language (practical subset).");
        ctx.writeln_out("  -F SEP  set the input field separator (default: whitespace)");
        ctx.writeln_out("      --help  display this help and exit");
        ctx.writeln_out("Supports: BEGIN/END, /regex/, {print $1, $2, $0, NR, NF, \"lit\"}, print");
        return 0;
    }

    let mut fs_sep: Option<String> = None;
    let mut program: Option<String> = None;
    let mut files = Vec::new();
    let mut i = 0;

    while i < args.len() {
        let a = &args[i];
        if a == "-F" && i + 1 < args.len() {
            fs_sep = Some(args[i + 1].clone());
            i += 2;
            continue;
        } else if let Some(s) = a.strip_prefix("-F") {
            fs_sep = Some(s.to_string());
        } else if program.is_none() && !a.starts_with('-') {
            program = Some(a.clone());
        } else {
            files.push(a.clone());
        }
        i += 1;
    }

    let Some(prog) = program else {
        ctx.eprintln_err("awk: missing program");
        return 1;
    };

    let rules = match parse_awk(&prog) {
        Ok(r) => r,
        Err(e) => {
            ctx.eprintln_err(&format!("awk: {}", e));
            return 1;
        }
    };

    // Execute BEGIN rules
    for r in &rules {
        if matches!(r.pattern, AwkPattern::Begin) {
            eval_action(&r.action, "", &[], 0, ctx);
        }
    }

    let mut nr = 0usize;
    let process_reader = |reader: &mut dyn BufRead, stdout: &mut dyn std::io::Write, nr: &mut usize| {
        for line in reader.lines().flatten() {
            *nr += 1;
            let fields: Vec<String> = if let Some(ref sep) = fs_sep {
                line.split(sep.as_str()).map(|s| s.to_string()).collect()
            } else {
                line.split_whitespace().map(|s| s.to_string()).collect()
            };
            for r in &rules {
                let matched = match &r.pattern {
                    AwkPattern::Always => true,
                    AwkPattern::Regex(re) => re.is_match(&line),
                    AwkPattern::Begin | AwkPattern::End => false,
                };
                if matched {
                    eval_action_out(&r.action, &line, &fields, *nr, stdout);
                }
            }
        }
    };

    let mut rc = 0;
    if files.is_empty() {
        let mut br = BufReader::new(&mut *ctx.stdin);
        process_reader(&mut br, ctx.stdout, &mut nr);
    } else {
        for f in &files {
            if f == "-" {
                let mut br = BufReader::new(&mut *ctx.stdin);
                process_reader(&mut br, ctx.stdout, &mut nr);
            } else {
                let path = ctx.resolve_path(f);
                match File::open(&path) {
                    Ok(file) => {
                        let mut br = BufReader::new(file);
                        process_reader(&mut br, ctx.stdout, &mut nr);
                    }
                    Err(e) => {
                        ctx.eprintln_err(&format!("awk: cannot open {}: {}", f, format_io_err(&e)));
                        rc = 2;
                    }
                }
            }
        }
    }

    // Execute END rules
    for r in &rules {
        if matches!(r.pattern, AwkPattern::End) {
            eval_action(&r.action, "", &[], nr, ctx);
        }
    }
    rc
}

fn parse_awk(prog: &str) -> Result<Vec<AwkRule>, String> {
    let mut rules = Vec::new();
    let s = prog.trim();
    let mut i = 0;
    let chars: Vec<char> = s.chars().collect();

    while i < chars.len() {
        while i < chars.len() && chars[i].is_whitespace() {
            i += 1;
        }
        if i >= chars.len() {
            break;
        }

        let rest: String = chars[i..].iter().collect();
        let (pattern, adv) = if rest.starts_with("BEGIN") {
            (AwkPattern::Begin, 5)
        } else if rest.starts_with("END") {
            (AwkPattern::End, 3)
        } else if rest.starts_with('/') {
            let end = rest[1..].find('/').ok_or("unterminated regex")?;
            let pat = &rest[1..1 + end];
            let re = Regex::new(pat).map_err(|e| e.to_string())?;
            (AwkPattern::Regex(re), end + 2)
        } else {
            (AwkPattern::Always, 0)
        };
        i += adv;

        while i < chars.len() && chars[i].is_whitespace() {
            i += 1;
        }

        let action = if i < chars.len() && chars[i] == '{' {
            i += 1;
            let start = i;
            let mut depth = 1;
            while i < chars.len() && depth > 0 {
                if chars[i] == '{' {
                    depth += 1;
                } else if chars[i] == '}' {
                    depth -= 1;
                }
                i += 1;
            }
            chars[start..i - 1].iter().collect::<String>().trim().to_string()
        } else {
            "print $0".to_string()
        };

        rules.push(AwkRule { pattern, action });
    }

    Ok(rules)
}

fn eval_action(action: &str, line: &str, fields: &[String], nr: usize, ctx: &mut CommandContext<'_>) {
    eval_action_out(action, line, fields, nr, ctx.stdout);
}

fn eval_action_out(action: &str, line: &str, fields: &[String], nr: usize, stdout: &mut dyn std::io::Write) {
    for stmt in action.split(';') {
        let s = stmt.trim();
        if s.is_empty() {
            continue;
        }
        if s == "print" {
            let _ = writeln!(stdout, "{}", line);
            let _ = stdout.flush();
        } else if let Some(rest) = s.strip_prefix("print ") {
            let items = split_awk_args(rest);
            let mut out = Vec::new();
            for item in items {
                out.push(eval_expr(item.trim(), line, fields, nr));
            }
            let _ = writeln!(stdout, "{}", out.join(" "));
            let _ = stdout.flush();
        }
    }
}

fn split_awk_args(s: &str) -> Vec<String> {
    let mut out = Vec::new();
    let mut cur = String::new();
    let mut in_quote = false;
    for ch in s.chars() {
        if ch == '"' {
            in_quote = !in_quote;
            cur.push(ch);
        } else if ch == ',' && !in_quote {
            out.push(cur);
            cur = String::new();
        } else {
            cur.push(ch);
        }
    }
    if !cur.trim().is_empty() {
        out.push(cur);
    }
    out
}

fn eval_expr(expr: &str, line: &str, fields: &[String], nr: usize) -> String {
    if expr.starts_with('"') && expr.ends_with('"') && expr.len() >= 2 {
        return expr[1..expr.len() - 1].replace("\\t", "\t").replace("\\n", "\n");
    }
    if expr == "$0" {
        return line.to_string();
    }
    if expr == "NR" {
        return nr.to_string();
    }
    if expr == "NF" {
        return fields.len().to_string();
    }
    if expr == "$NF" {
        return fields.last().cloned().unwrap_or_default();
    }
    if let Some(num_s) = expr.strip_prefix('$') {
        if let Ok(idx) = num_s.parse::<usize>() {
            if idx == 0 {
                return line.to_string();
            }
            return fields.get(idx - 1).cloned().unwrap_or_default();
        }
    }
    expr.to_string()
}
