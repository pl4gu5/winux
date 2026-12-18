use std::fs::File;
use std::io::Read;

use crate::commands::{format_io_err, has_help_flag, CommandContext};

#[derive(Default)]
struct WcOpts {
    lines: bool,
    words: bool,
    bytes: bool,
    chars: bool,
}

#[derive(Default)]
struct Counts {
    lines: usize,
    words: usize,
    bytes: usize,
    chars: usize,
}

pub fn run(args: &[String], ctx: &mut CommandContext<'_>) -> i32 {
    if has_help_flag(args) || (args.is_empty() && ctx.is_bare_interactive_stdin()) {
        ctx.writeln_out("Usage: wc [OPTION]... [FILE]...");
        ctx.writeln_out("Print newline, word, and byte counts for each FILE.");
        ctx.writeln_out("  -l, --lines  print the newline counts");
        ctx.writeln_out("  -w, --words  print the word counts");
        ctx.writeln_out("  -c, --bytes  print the byte counts");
        ctx.writeln_out("  -m, --chars  print the character counts");
        ctx.writeln_out("      --help   display this help and exit");
        return 0;
    }

    let mut opts = WcOpts::default();
    let mut files = Vec::new();
    for arg in args {
        match arg.as_str() {
            "--lines" => opts.lines = true,
            "--words" => opts.words = true,
            "--bytes" => opts.bytes = true,
            "--chars" => opts.chars = true,
            "-" => files.push("-".to_string()),
            _ if arg.starts_with('-') && arg.len() > 1 => {
                for ch in arg[1..].chars() {
                    match ch {
                        'l' => opts.lines = true,
                        'w' => opts.words = true,
                        'c' => opts.bytes = true,
                        'm' => opts.chars = true,
                        _ => {
                            ctx.eprintln_err(&format!("wc: invalid option -- '{}'", ch));
                            return 1;
                        }
                    }
                }
            }
            _ => files.push(arg.clone()),
        }
    }

    if !opts.lines && !opts.words && !opts.bytes && !opts.chars {
        opts.lines = true;
        opts.words = true;
        opts.bytes = true;
    }

    if files.is_empty() {
        let c = count_reader(&mut *ctx.stdin);
        let line = format_counts(&c, &opts, None);
        ctx.writeln_out(&line);
        return 0;
    }

    let mut total = Counts::default();
    let mut rc = 0;
    for f in &files {
        let c = if f == "-" {
            count_reader(&mut *ctx.stdin)
        } else {
            let path = ctx.resolve_path(f);
            match File::open(&path) {
                Ok(mut file) => count_reader(&mut file),
                Err(e) => {
                    ctx.eprintln_err(&format!("wc: {}: {}", f, format_io_err(&e)));
                    rc = 1;
                    continue;
                }
            }
        };
        total.lines += c.lines;
        total.words += c.words;
        total.bytes += c.bytes;
        total.chars += c.chars;
        ctx.writeln_out(&format_counts(&c, &opts, Some(f)));
    }
    if files.len() > 1 {
        ctx.writeln_out(&format_counts(&total, &opts, Some("total")));
    }
    rc
}

fn count_reader<R: Read + ?Sized>(reader: &mut R) -> Counts {
    let mut c = Counts::default();
    let mut in_word = false;
    let mut buf = [0u8; 8192];
    loop {
        match reader.read(&mut buf) {
            Ok(0) => break,
            Ok(n) => {
                c.bytes += n;
                for &b in &buf[..n] {
                    if b == b'\n' {
                        c.lines += 1;
                    }
                    // UTF-8 char count (skip continuation bytes 10xxxxxx)
                    if (b & 0b1100_0000) != 0b1000_0000 {
                        c.chars += 1;
                    }
                    if b.is_ascii_whitespace() {
                        in_word = false;
                    } else if !in_word {
                        in_word = true;
                        c.words += 1;
                    }
                }
            }
            Err(_) => break,
        }
    }
    c
}

fn format_counts(c: &Counts, opts: &WcOpts, label: Option<&str>) -> String {
    let mut parts = Vec::new();
    let count_fields = [opts.lines, opts.words, opts.chars, opts.bytes]
        .iter()
        .filter(|&&b| b)
        .count();
    let fmt_num = |n: usize| -> String {
        if count_fields == 1 && label.is_none() {
            n.to_string()
        } else {
            format!("{:>7}", n)
        }
    };
    if opts.lines {
        parts.push(fmt_num(c.lines));
    }
    if opts.words {
        parts.push(fmt_num(c.words));
    }
    if opts.chars {
        parts.push(fmt_num(c.chars));
    }
    if opts.bytes {
        parts.push(fmt_num(c.bytes));
    }
    let mut line = parts.join(" ");
    if let Some(l) = label {
        line.push(' ');
        line.push_str(l);
    }
    line
}
