use std::collections::VecDeque;
use std::fs::File;
use std::io::{BufRead, BufReader, Read, Seek, SeekFrom};
use std::time::Duration;

use crate::commands::{format_io_err, has_help_flag, CommandContext};

pub fn run(args: &[String], ctx: &mut CommandContext<'_>) -> i32 {
    if has_help_flag(args) || (args.is_empty() && ctx.is_bare_interactive_stdin()) {
        ctx.writeln_out("Usage: tail [OPTION]... [FILE]...");
        ctx.writeln_out("Print the last 10 lines of each FILE to standard output.");
        ctx.writeln_out("  -n, --lines=NUM  output the last NUM lines (prefix with + to start at line NUM)");
        ctx.writeln_out("  -c, --bytes=NUM  output the last NUM bytes");
        ctx.writeln_out("  -f, --follow     output appended data as the file grows");
        ctx.writeln_out("  -q, --quiet      never output headers giving file names");
        ctx.writeln_out("  -v, --verbose    always output headers giving file names");
        ctx.writeln_out("      --help       display this help and exit");
        return 0;
    }

    let mut lines_spec: Option<String> = Some("10".to_string());
    let mut bytes: Option<usize> = None;
    let mut follow = false;
    let mut quiet = false;
    let mut verbose = false;
    let mut files = Vec::new();
    let mut i = 0;

    while i < args.len() {
        let a = &args[i];
        if a == "-n" && i + 1 < args.len() {
            lines_spec = Some(args[i + 1].clone());
            bytes = None;
            i += 2;
            continue;
        } else if let Some(v) = a.strip_prefix("--lines=") {
            lines_spec = Some(v.to_string());
            bytes = None;
        } else if let Some(v) = a.strip_prefix("-n") {
            lines_spec = Some(v.to_string());
            bytes = None;
        } else if a == "-c" && i + 1 < args.len() {
            bytes = args[i + 1].parse().ok();
            lines_spec = None;
            i += 2;
            continue;
        } else if let Some(v) = a.strip_prefix("--bytes=") {
            bytes = v.parse().ok();
            lines_spec = None;
        } else if a == "-f" || a == "--follow" || a == "-F" {
            follow = true;
        } else if a == "-q" || a == "--quiet" {
            quiet = true;
        } else if a == "-v" || a == "--verbose" {
            verbose = true;
        } else if a.starts_with('-') && a.len() > 1 && a[1..].chars().all(|c| c.is_ascii_digit()) {
            lines_spec = Some(a[1..].to_string());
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
            emit_tail(&mut *ctx.stdin, lines_spec.as_deref(), bytes, ctx.stdout);
        } else {
            let path = ctx.resolve_path(f);
            match File::open(&path) {
                Ok(mut file) => {
                    emit_tail(&mut file, lines_spec.as_deref(), bytes, ctx.stdout);
                    if follow {
                        let mut pos = file.stream_position().unwrap_or(0);
                        let mut buf = [0u8; 4096];
                        while !ctx.is_cancelled() {
                            match file.read(&mut buf) {
                                Ok(0) => {
                                    // Check if file was truncated
                                    if let Ok(meta) = std::fs::metadata(&path) {
                                        if meta.len() < pos {
                                            let _ = file.seek(SeekFrom::Start(0));
                                            pos = 0;
                                        }
                                    }
                                    std::thread::sleep(Duration::from_millis(200));
                                }
                                Ok(n) => {
                                    pos += n as u64;
                                    if !ctx.write_out(&buf[..n]) {
                                        return 0;
                                    }
                                }
                                Err(_) => {
                                    std::thread::sleep(Duration::from_millis(200));
                                }
                            }
                        }
                    }
                }
                Err(e) => {
                    ctx.eprintln_err(&format!("tail: cannot open '{}' for reading: {}", f, format_io_err(&e)));
                    rc = 1;
                }
            }
        }
    }
    rc
}

fn emit_tail<R: Read + ?Sized, W: std::io::Write + ?Sized>(
    reader: &mut R,
    lines_spec: Option<&str>,
    bytes: Option<usize>,
    stdout: &mut W,
) {
    if let Some(n_bytes) = bytes {
        let mut ring: VecDeque<u8> = VecDeque::with_capacity(n_bytes);
        let mut buf = [0u8; 4096];
        loop {
            match reader.read(&mut buf) {
                Ok(0) => break,
                Ok(n) => {
                    for &b in &buf[..n] {
                        if ring.len() == n_bytes && n_bytes > 0 {
                            ring.pop_front();
                        }
                        if n_bytes > 0 {
                            ring.push_back(b);
                        }
                    }
                }
                Err(_) => break,
            }
        }
        let (a, b) = ring.as_slices();
        let _ = stdout.write_all(a);
        let _ = stdout.write_all(b);
        let _ = stdout.flush();
        return;
    }

    let spec = lines_spec.unwrap_or("10");
    let mut br = BufReader::new(reader);

    if let Some(from_str) = spec.strip_prefix('+') {
        let start = from_str.parse::<usize>().unwrap_or(1);
        let mut line = Vec::new();
        let mut idx = 1usize;
        loop {
            line.clear();
            match br.read_until(b'\n', &mut line) {
                Ok(0) => break,
                Ok(_) => {
                    if idx >= start && stdout.write_all(&line).is_err() {
                        break;
                    }
                    idx += 1;
                }
                Err(_) => break,
            }
        }
        let _ = stdout.flush();
        return;
    }

    let n = spec.parse::<usize>().unwrap_or(10);
    if n == 0 {
        return;
    }
    let mut ring: VecDeque<Vec<u8>> = VecDeque::with_capacity(n);
    loop {
        let mut line = Vec::new();
        match br.read_until(b'\n', &mut line) {
            Ok(0) => break,
            Ok(_) => {
                if ring.len() == n {
                    ring.pop_front();
                }
                ring.push_back(line);
            }
            Err(_) => break,
        }
    }
    for l in ring {
        if stdout.write_all(&l).is_err() {
            break;
        }
    }
    let _ = stdout.flush();
}
