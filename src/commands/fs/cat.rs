use std::fs::File;
use std::io::{BufRead, BufReader, Read};

use crate::commands::{format_io_err, has_help_flag, CommandContext};

#[derive(Default)]
struct CatOpts {
    number_all: bool,
    number_nonblank: bool,
    squeeze_blank: bool,
    show_ends: bool,
    show_tabs: bool,
    files: Vec<String>,
}

pub fn run(args: &[String], ctx: &mut CommandContext<'_>) -> i32 {
    if has_help_flag(args) || (args.is_empty() && ctx.is_bare_interactive_stdin()) {
        ctx.writeln_out("Usage: cat [OPTION]... [FILE]...");
        ctx.writeln_out("Concatenate FILE(s) to standard output.");
        ctx.writeln_out("With no FILE, or when FILE is -, read standard input.");
        ctx.writeln_out("  -n, --number           number all output lines");
        ctx.writeln_out("  -b, --number-nonblank  number nonempty output lines");
        ctx.writeln_out("  -s, --squeeze-blank    suppress repeated empty output lines");
        ctx.writeln_out("  -E, --show-ends        display $ at end of each line");
        ctx.writeln_out("  -T, --show-tabs        display TAB characters as ^I");
        ctx.writeln_out("      --help             display this help and exit");
        return 0;
    }

    let mut opts = CatOpts::default();
    let mut end_opts = false;

    for arg in args {
        if end_opts {
            opts.files.push(arg.clone());
            continue;
        }
        if arg == "--" {
            end_opts = true;
            continue;
        }
        match arg.as_str() {
            "--number" => opts.number_all = true,
            "--number-nonblank" => opts.number_nonblank = true,
            "--squeeze-blank" => opts.squeeze_blank = true,
            "--show-ends" => opts.show_ends = true,
            "--show-tabs" => opts.show_tabs = true,
            "-" => opts.files.push("-".to_string()),
            _ if arg.starts_with('-') && arg.len() > 1 => {
                for ch in arg[1..].chars() {
                    match ch {
                        'n' => opts.number_all = true,
                        'b' => opts.number_nonblank = true,
                        's' => opts.squeeze_blank = true,
                        'E' => opts.show_ends = true,
                        'T' => opts.show_tabs = true,
                        'A' => {
                            opts.show_ends = true;
                            opts.show_tabs = true;
                        }
                        _ => {
                            ctx.eprintln_err(&format!("cat: invalid option -- '{}'", ch));
                            return 1;
                        }
                    }
                }
            }
            _ => opts.files.push(arg.clone()),
        }
    }

    if opts.number_nonblank {
        opts.number_all = false;
    }
    let formatted = opts.number_all || opts.number_nonblank || opts.squeeze_blank || opts.show_ends || opts.show_tabs;

    if opts.files.is_empty() {
        opts.files.push("-".to_string());
    }

    let mut rc = 0;
    let mut line_no = 1usize;
    let mut prev_blank = false;

    for name in &opts.files {
        if ctx.is_cancelled() {
            return 130;
        }
        if name == "-" {
            if !formatted {
                let mut buf = [0u8; 8192];
                loop {
                    if ctx.is_cancelled() {
                        return 130;
                    }
                    match ctx.stdin.read(&mut buf) {
                        Ok(0) => break,
                        Ok(n) => {
                            if !ctx.write_out(&buf[..n]) {
                                return 0;
                            }
                        }
                        Err(_) => break,
                    }
                }
            } else {
                let cancel = ctx.cancel.clone();
                let mut reader = BufReader::new(&mut *ctx.stdin);
                let mut line = String::new();
                while reader.read_line(&mut line).unwrap_or(0) > 0 {
                    if crate::terminal::is_cancelled(&cancel) {
                        return 130;
                    }
                    let out = format_line(&line, &opts, &mut line_no, &mut prev_blank);
                    if let Some(s) = out {
                        if ctx.stdout.write_all(s.as_bytes()).is_err() {
                            return 0;
                        }
                        let _ = ctx.stdout.flush();
                    }
                    line.clear();
                }
            }
        } else {
            let path = ctx.resolve_path(name);
            if path.is_dir() {
                ctx.eprintln_err(&format!("cat: {}: Is a directory", name));
                rc = 1;
                continue;
            }
            match File::open(&path) {
                Ok(file) => {
                    if !formatted {
                        let mut reader = BufReader::new(file);
                        let mut buf = [0u8; 16384];
                        loop {
                            if ctx.is_cancelled() {
                                return 130;
                            }
                            match reader.read(&mut buf) {
                                Ok(0) => break,
                                Ok(n) => {
                                    if !ctx.write_out(&buf[..n]) {
                                        return 0;
                                    }
                                }
                                Err(e) => {
                                    ctx.eprintln_err(&format!("cat: {}: {}", name, format_io_err(&e)));
                                    rc = 1;
                                    break;
                                }
                            }
                        }
                    } else {
                        let mut reader = BufReader::new(file);
                        let mut line = String::new();
                        loop {
                            if ctx.is_cancelled() {
                                return 130;
                            }
                            match reader.read_line(&mut line) {
                                Ok(0) => break,
                                Ok(_) => {
                                    if let Some(s) = format_line(&line, &opts, &mut line_no, &mut prev_blank) {
                                        if !ctx.write_out(s.as_bytes()) {
                                            return 0;
                                        }
                                    }
                                    line.clear();
                                }
                                Err(e) => {
                                    ctx.eprintln_err(&format!("cat: {}: {}", name, format_io_err(&e)));
                                    rc = 1;
                                    break;
                                }
                            }
                        }
                    }
                }
                Err(e) => {
                    ctx.eprintln_err(&format!("cat: {}: {}", name, format_io_err(&e)));
                    rc = 1;
                }
            }
        }
    }

    rc
}

fn format_line(raw: &str, opts: &CatOpts, line_no: &mut usize, prev_blank: &mut bool) -> Option<String> {
    let has_nl = raw.ends_with('\n');
    let body = raw.trim_end_matches('\n').trim_end_matches('\r');
    let is_blank = body.is_empty();

    if opts.squeeze_blank && is_blank && *prev_blank {
        return None;
    }
    *prev_blank = is_blank;

    let mut out = String::new();
    if opts.number_all || (opts.number_nonblank && !is_blank) {
        out.push_str(&format!("{:>6}\t", *line_no));
        *line_no += 1;
    }
    if opts.show_tabs {
        out.push_str(&body.replace('\t', "^I"));
    } else {
        out.push_str(body);
    }
    if opts.show_ends {
        out.push('$');
    }
    if has_nl {
        out.push('\n');
    }
    Some(out)
}
