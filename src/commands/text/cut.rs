use std::fs::File;
use std::io::{BufRead, BufReader};

use crate::commands::{format_io_err, has_help_flag, CommandContext};

pub fn run(args: &[String], ctx: &mut CommandContext<'_>) -> i32 {
    if has_help_flag(args) {
        ctx.writeln_out("Usage: cut OPTION... [FILE]...");
        ctx.writeln_out("Print selected parts of lines from each FILE to standard output.");
        ctx.writeln_out("  -d, --delimiter=DELIM  use DELIM instead of TAB for field delimiter");
        ctx.writeln_out("  -f, --fields=LIST      select only these fields (e.g. 1,3 or 1-3)");
        ctx.writeln_out("  -c, --characters=LIST  select only these characters");
        ctx.writeln_out("  -s, --only-delimited   do not print lines not containing delimiters");
        ctx.writeln_out("      --help             display this help and exit");
        return 0;
    }

    let mut delim = '\t';
    let mut fields_spec: Option<String> = None;
    let mut chars_spec: Option<String> = None;
    let mut only_delimited = false;
    let mut files = Vec::new();
    let mut i = 0;

    while i < args.len() {
        let a = &args[i];
        if a == "-d" && i + 1 < args.len() {
            delim = args[i + 1].chars().next().unwrap_or('\t');
            i += 2;
            continue;
        } else if let Some(d) = a.strip_prefix("-d") {
            delim = d.chars().next().unwrap_or('\t');
        } else if let Some(d) = a.strip_prefix("--delimiter=") {
            delim = d.chars().next().unwrap_or('\t');
        } else if a == "-f" && i + 1 < args.len() {
            fields_spec = Some(args[i + 1].clone());
            i += 2;
            continue;
        } else if let Some(f) = a.strip_prefix("-f") {
            fields_spec = Some(f.to_string());
        } else if let Some(f) = a.strip_prefix("--fields=") {
            fields_spec = Some(f.to_string());
        } else if a == "-c" && i + 1 < args.len() {
            chars_spec = Some(args[i + 1].clone());
            i += 2;
            continue;
        } else if let Some(c) = a.strip_prefix("-c") {
            chars_spec = Some(c.to_string());
        } else if let Some(c) = a.strip_prefix("--characters=") {
            chars_spec = Some(c.to_string());
        } else if a == "-s" || a == "--only-delimited" {
            only_delimited = true;
        } else {
            files.push(a.clone());
        }
        i += 1;
    }

    if fields_spec.is_none() && chars_spec.is_none() {
        ctx.eprintln_err("cut: you must specify a list of bytes, characters, or fields");
        return 1;
    }

    let ranges = parse_ranges(fields_spec.as_deref().or(chars_spec.as_deref()).unwrap_or(""));
    let by_field = fields_spec.is_some();

    let process = |reader: &mut dyn BufRead, stdout: &mut dyn std::io::Write| {
        for line in reader.lines().flatten() {
            if by_field {
                if !line.contains(delim) {
                    if !only_delimited && writeln!(stdout, "{}", line).is_err() {
                        return;
                    }
                    continue;
                }
                let cols: Vec<&str> = line.split(delim).collect();
                let selected: Vec<&str> = cols
                    .iter()
                    .enumerate()
                    .filter(|(idx, _)| in_ranges(idx + 1, &ranges))
                    .map(|(_, s)| *s)
                    .collect();
                let mut d_buf = [0u8; 4];
                let d_str = delim.encode_utf8(&mut d_buf);
                if writeln!(stdout, "{}", selected.join(d_str)).is_err() {
                    return;
                }
            } else {
                let selected: String = line
                    .chars()
                    .enumerate()
                    .filter(|(idx, _)| in_ranges(idx + 1, &ranges))
                    .map(|(_, ch)| ch)
                    .collect();
                if writeln!(stdout, "{}", selected).is_err() {
                    return;
                }
            }
            let _ = stdout.flush();
        }
    };

    if files.is_empty() {
        let mut br = BufReader::new(&mut *ctx.stdin);
        process(&mut br, ctx.stdout);
        return 0;
    }

    let mut rc = 0;
    for f in &files {
        if f == "-" {
            let mut br = BufReader::new(&mut *ctx.stdin);
            process(&mut br, ctx.stdout);
        } else {
            let path = ctx.resolve_path(f);
            match File::open(&path) {
                Ok(file) => {
                    let mut br = BufReader::new(file);
                    process(&mut br, ctx.stdout);
                }
                Err(e) => {
                    ctx.eprintln_err(&format!("cut: {}: {}", f, format_io_err(&e)));
                    rc = 1;
                }
            }
        }
    }
    rc
}

fn parse_ranges(spec: &str) -> Vec<(usize, Option<usize>)> {
    let mut out = Vec::new();
    for part in spec.split(',') {
        let p = part.trim();
        if let Some((a, b)) = p.split_once('-') {
            let start = if a.is_empty() { 1 } else { a.parse::<usize>().unwrap_or(1) };
            let end = if b.is_empty() { None } else { b.parse::<usize>().ok() };
            out.push((start, end));
        } else if let Ok(n) = p.parse::<usize>() {
            out.push((n, Some(n)));
        }
    }
    out
}

fn in_ranges(pos: usize, ranges: &[(usize, Option<usize>)]) -> bool {
    ranges.iter().any(|&(s, e)| pos >= s && e.map_or(true, |hi| pos <= hi))
}
