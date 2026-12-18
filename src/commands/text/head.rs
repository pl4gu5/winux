use std::fs::File;
use std::io::{BufRead, BufReader, Read};

use crate::commands::{format_io_err, has_help_flag, CommandContext};

pub fn run(args: &[String], ctx: &mut CommandContext<'_>) -> i32 {
    if has_help_flag(args) || (args.is_empty() && ctx.is_bare_interactive_stdin()) {
        ctx.writeln_out("Usage: head [OPTION]... [FILE]...");
        ctx.writeln_out("Print the first 10 lines of each FILE to standard output.");
        ctx.writeln_out("  -n, --lines=NUM  print the first NUM lines instead of the first 10");
        ctx.writeln_out("  -c, --bytes=NUM  print the first NUM bytes of each file");
        ctx.writeln_out("  -q, --quiet      never print headers giving file names");
        ctx.writeln_out("  -v, --verbose    always print headers giving file names");
        ctx.writeln_out("      --help       display this help and exit");
        return 0;
    }

    let mut lines: Option<usize> = Some(10);
    let mut bytes: Option<usize> = None;
    let mut quiet = false;
    let mut verbose = false;
    let mut files = Vec::new();
    let mut i = 0;

    while i < args.len() {
        let a = &args[i];
        if a == "-n" && i + 1 < args.len() {
            lines = args[i + 1].parse().ok();
            bytes = None;
            i += 2;
            continue;
        }
        if let Some(v) = a.strip_prefix("--lines=") {
            lines = v.parse().ok();
            bytes = None;
        } else if let Some(v) = a.strip_prefix("-n") {
            lines = v.parse().ok();
            bytes = None;
        } else if a == "-c" && i + 1 < args.len() {
            bytes = args[i + 1].parse().ok();
            lines = None;
            i += 2;
            continue;
        } else if let Some(v) = a.strip_prefix("--bytes=") {
            bytes = v.parse().ok();
            lines = None;
        } else if a == "-q" || a == "--quiet" {
            quiet = true;
        } else if a == "-v" || a == "--verbose" {
            verbose = true;
        } else if a.starts_with('-') && a.len() > 1 && a[1..].chars().all(|c| c.is_ascii_digit()) {
            // Legacy `-5` syntax
            lines = a[1..].parse().ok();
            bytes = None;
        } else {
            files.push(a.clone());
        }
        i += 1;
    }

    if files.is_empty() {
        files.push("-".to_string());
    }
    let show_header = verbose || (!quiet && files.len() > 1);
    let mut rc = 0;

    for (idx, f) in files.iter().enumerate() {
        if show_header {
            if idx > 0 {
                ctx.writeln_out("");
            }
            let name = if f == "-" { "standard input" } else { f.as_str() };
            ctx.writeln_out(&format!("==> {} <==", name));
        }

        if f == "-" {
            emit_head(&mut *ctx.stdin, lines, bytes, ctx.stdout);
        } else {
            let path = ctx.resolve_path(f);
            match File::open(&path) {
                Ok(mut file) => emit_head(&mut file, lines, bytes, ctx.stdout),
                Err(e) => {
                    ctx.eprintln_err(&format!("head: cannot open '{}' for reading: {}", f, format_io_err(&e)));
                    rc = 1;
                }
            }
        }
    }
    rc
}

fn emit_head<R: Read + ?Sized, W: std::io::Write + ?Sized>(
    reader: &mut R,
    lines: Option<usize>,
    bytes: Option<usize>,
    stdout: &mut W,
) {
    if let Some(n_bytes) = bytes {
        let mut remaining = n_bytes;
        let mut buf = [0u8; 4096];
        while remaining > 0 {
            let want = remaining.min(buf.len());
            match reader.read(&mut buf[..want]) {
                Ok(0) => break,
                Ok(n) => {
                    if stdout.write_all(&buf[..n]).is_err() {
                        break;
                    }
                    remaining -= n;
                }
                Err(_) => break,
            }
        }
        let _ = stdout.flush();
    } else {
        let n_lines = lines.unwrap_or(10);
        let mut br = BufReader::new(reader);
        let mut line = Vec::new();
        for _ in 0..n_lines {
            line.clear();
            match br.read_until(b'\n', &mut line) {
                Ok(0) => break,
                Ok(_) => {
                    if stdout.write_all(&line).is_err() {
                        break;
                    }
                }
                Err(_) => break,
            }
        }
        let _ = stdout.flush();
    }
}
