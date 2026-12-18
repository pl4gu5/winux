use regex::{Regex, RegexBuilder};
use std::fs::File;
use std::io::{BufRead, BufReader};
use walkdir::WalkDir;

use crate::commands::{format_io_err, has_help_flag, CommandContext};

#[derive(Default)]
struct GrepOpts {
    ignore_case: bool,
    recursive: bool,
    line_numbers: bool,
    invert: bool,
    count_only: bool,
    extended_regex: bool,
    fixed_strings: bool,
    files_with_matches: bool,
    word_regexp: bool,
    only_matching: bool,
    quiet: bool,
    color_mode: ColorMode,
    patterns: Vec<String>,
    files: Vec<String>,
}

#[derive(Default, PartialEq)]
enum ColorMode {
    #[default]
    Auto,
    Always,
    Never,
}

pub fn run(args: &[String], ctx: &mut CommandContext<'_>) -> i32 {
    if has_help_flag(args) {
        ctx.writeln_out("Usage: grep [OPTION]... PATTERNS [FILE]...");
        ctx.writeln_out("Search for PATTERNS in each FILE (or standard input).");
        ctx.writeln_out("  -i, --ignore-case         ignore case distinctions");
        ctx.writeln_out("  -r, -R, --recursive       search directories recursively");
        ctx.writeln_out("  -n, --line-number         print line number with output lines");
        ctx.writeln_out("  -v, --invert-match        select non-matching lines");
        ctx.writeln_out("  -c, --count               print only a count of selected lines per FILE");
        ctx.writeln_out("  -E, --extended-regexp     interpret PATTERNS as extended regular expressions");
        ctx.writeln_out("  -F, --fixed-strings       interpret PATTERNS as fixed strings");
        ctx.writeln_out("  -l, --files-with-matches  print only names of FILEs with selected lines");
        ctx.writeln_out("  -w, --word-regexp         match only whole words");
        ctx.writeln_out("  -o, --only-matching       show only nonempty parts of matching lines");
        ctx.writeln_out("  -q, --quiet               suppress normal output");
        ctx.writeln_out("  -e PATTERN                use PATTERN for matching");
        ctx.writeln_out("      --color[=WHEN]        highlight matching text (auto, always, never)");
        ctx.writeln_out("      --help                display this help and exit");
        return 0;
    }

    let mut opts = GrepOpts::default();
    let mut i = 0;
    let mut end_opts = false;

    while i < args.len() {
        let a = &args[i];
        if end_opts {
            if opts.patterns.is_empty() {
                opts.patterns.push(a.clone());
            } else {
                opts.files.push(a.clone());
            }
            i += 1;
            continue;
        }
        if a == "--" {
            end_opts = true;
            i += 1;
            continue;
        }
        if let Some(c) = a.strip_prefix("--color=") {
            opts.color_mode = match c {
                "always" | "yes" => ColorMode::Always,
                "never" | "no" => ColorMode::Never,
                _ => ColorMode::Auto,
            };
            i += 1;
            continue;
        }
        match a.as_str() {
            "--color" => opts.color_mode = ColorMode::Always,
            "--ignore-case" => opts.ignore_case = true,
            "--recursive" => opts.recursive = true,
            "--line-number" => opts.line_numbers = true,
            "--invert-match" => opts.invert = true,
            "--count" => opts.count_only = true,
            "--extended-regexp" => opts.extended_regex = true,
            "--fixed-strings" => opts.fixed_strings = true,
            "--files-with-matches" => opts.files_with_matches = true,
            "--word-regexp" => opts.word_regexp = true,
            "--only-matching" => opts.only_matching = true,
            "--quiet" | "--silent" => opts.quiet = true,
            "-e" if i + 1 < args.len() => {
                opts.patterns.push(args[i + 1].clone());
                i += 2;
                continue;
            }
            _ if a.starts_with('-') && a.len() > 1 => {
                let chars: Vec<char> = a[1..].chars().collect();
                let mut ci = 0;
                while ci < chars.len() {
                    match chars[ci] {
                        'i' => opts.ignore_case = true,
                        'r' | 'R' => opts.recursive = true,
                        'n' => opts.line_numbers = true,
                        'v' => opts.invert = true,
                        'c' => opts.count_only = true,
                        'E' => opts.extended_regex = true,
                        'F' => opts.fixed_strings = true,
                        'l' => opts.files_with_matches = true,
                        'w' => opts.word_regexp = true,
                        'o' => opts.only_matching = true,
                        'q' => opts.quiet = true,
                        'h' | 'H' => {}
                        'e' => {
                            let rest: String = chars[ci + 1..].iter().collect();
                            if !rest.is_empty() {
                                opts.patterns.push(rest);
                                break;
                            } else if i + 1 < args.len() {
                                i += 1;
                                opts.patterns.push(args[i].clone());
                                break;
                            }
                        }
                        other => {
                            ctx.eprintln_err(&format!("grep: invalid option -- '{}'", other));
                            return 2;
                        }
                    }
                    ci += 1;
                }
            }
            _ => {
                if opts.patterns.is_empty() {
                    opts.patterns.push(a.clone());
                } else {
                    opts.files.push(a.clone());
                }
            }
        }
        i += 1;
    }

    if opts.patterns.is_empty() {
        ctx.eprintln_err("Usage: grep [OPTION]... PATTERNS [FILE]...");
        return 2;
    }

    let regex = match build_regex(&opts) {
        Ok(r) => r,
        Err(e) => {
            ctx.eprintln_err(&format!("grep: {}", e));
            return 2;
        }
    };

    let use_color = match opts.color_mode {
        ColorMode::Always => true,
        ColorMode::Never => false,
        ColorMode::Auto => ctx.color,
    };

    let mut any_match = false;
    let mut had_err = false;

    if opts.files.is_empty() {
        let mut reader = BufReader::new(&mut *ctx.stdin);
        let m = grep_stream(&mut reader, None, &regex, &opts, use_color, false, ctx.stdout, &ctx.cancel);
        if m {
            any_match = true;
        }
        return if any_match { 0 } else { 1 };
    }

    let mut targets: Vec<(String, std::path::PathBuf)> = Vec::new();
    for f in &opts.files {
        if f == "-" {
            targets.push(("(standard input)".to_string(), std::path::PathBuf::from("-")));
            continue;
        }
        let wp = ctx.resolve_path(f);
        if wp.is_dir() {
            if opts.recursive {
                for entry in WalkDir::new(&wp).into_iter().flatten() {
                    if entry.file_type().is_file() {
                        let ep = entry.path().to_path_buf();
                        let label = if let Ok(rel) = ep.strip_prefix(&wp) {
                            format!("{}/{}", f.trim_end_matches('/'), rel.to_string_lossy().replace('\\', "/"))
                        } else {
                            crate::path::to_linux_path(&ep)
                        };
                        targets.push((label, ep));
                    }
                }
            } else {
                ctx.eprintln_err(&format!("grep: {}: Is a directory", f));
                had_err = true;
            }
        } else {
            targets.push((f.clone(), wp));
        }
    }

    let show_filename = targets.len() > 1 || opts.recursive;

    for (label, path) in &targets {
        if ctx.is_cancelled() {
            return 130;
        }
        if label == "(standard input)" {
            let mut reader = BufReader::new(&mut *ctx.stdin);
            if grep_stream(&mut reader, Some(label), &regex, &opts, use_color, show_filename, ctx.stdout, &ctx.cancel) {
                any_match = true;
            }
            continue;
        }
        match File::open(path) {
            Ok(file) => {
                let mut reader = BufReader::new(file);
                if grep_stream(&mut reader, Some(label), &regex, &opts, use_color, show_filename, ctx.stdout, &ctx.cancel) {
                    any_match = true;
                }
            }
            Err(e) => {
                ctx.eprintln_err(&format!("grep: {}: {}", label, format_io_err(&e)));
                had_err = true;
            }
        }
        if opts.quiet && any_match {
            return 0;
        }
    }

    if had_err && !any_match {
        2
    } else if any_match {
        0
    } else {
        1
    }
}

fn build_regex(opts: &GrepOpts) -> Result<Regex, String> {
    let joined = opts
        .patterns
        .iter()
        .map(|p| {
            let base = if opts.fixed_strings {
                regex::escape(p)
            } else {
                p.clone()
            };
            if opts.word_regexp {
                format!(r"\b(?:{})\b", base)
            } else {
                format!("(?:{})", base)
            }
        })
        .collect::<Vec<_>>()
        .join("|");

    RegexBuilder::new(&joined)
        .case_insensitive(opts.ignore_case)
        .build()
        .map_err(|e| e.to_string())
}

#[allow(clippy::too_many_arguments)]
fn grep_stream<R: BufRead, W: std::io::Write + ?Sized>(
    reader: &mut R,
    label: Option<&str>,
    regex: &Regex,
    opts: &GrepOpts,
    use_color: bool,
    show_filename: bool,
    stdout: &mut W,
    cancel: &std::sync::atomic::AtomicBool,
) -> bool {
    let mut matched_any = false;
    let mut count = 0usize;
    let mut line_num = 0usize;
    let mut line_buf = Vec::new();

    loop {
        if crate::terminal::is_cancelled(cancel) {
            break;
        }
        line_buf.clear();
        match reader.read_until(b'\n', &mut line_buf) {
            Ok(0) => break,
            Ok(_) => {}
            Err(_) => break,
        }
        line_num += 1;

        // Skip binary NUL bytes
        if line_buf.contains(&0) && !opts.count_only && !opts.quiet {
            continue;
        }

        let raw = String::from_utf8_lossy(&line_buf);
        let line = raw.trim_end_matches('\n').trim_end_matches('\r');
        let is_match = regex.is_match(line);
        let selected = if opts.invert { !is_match } else { is_match };

        if !selected {
            continue;
        }
        matched_any = true;
        count += 1;

        if opts.quiet {
            return true;
        }
        if opts.files_with_matches {
            if let Some(lbl) = label {
                let _ = writeln!(stdout, "{}", lbl);
                let _ = stdout.flush();
            }
            return true;
        }
        if opts.count_only {
            continue;
        }

        let mut prefix = String::new();
        if show_filename {
            if let Some(lbl) = label {
                if use_color {
                    prefix.push_str(&format!("\x1b[35m{}\x1b[36m:\x1b[0m", lbl));
                } else {
                    prefix.push_str(&format!("{}:", lbl));
                }
            }
        }
        if opts.line_numbers {
            if use_color {
                prefix.push_str(&format!("\x1b[32m{}\x1b[36m:\x1b[0m", line_num));
            } else {
                prefix.push_str(&format!("{}:", line_num));
            }
        }

        if opts.only_matching && !opts.invert {
            for m in regex.find_iter(line) {
                let text = if use_color {
                    format!("\x1b[1;31m{}\x1b[0m", m.as_str())
                } else {
                    m.as_str().to_string()
                };
                if writeln!(stdout, "{}{}", prefix, text).is_err() {
                    return matched_any;
                }
            }
        } else {
            let rendered = if use_color && !opts.invert {
                highlight_matches(line, regex)
            } else {
                line.to_string()
            };
            if writeln!(stdout, "{}{}", prefix, rendered).is_err() {
                return matched_any;
            }
        }
        let _ = stdout.flush();
    }

    if opts.count_only && !opts.quiet && !opts.files_with_matches {
        if show_filename {
            if let Some(lbl) = label {
                let _ = writeln!(stdout, "{}:{}", lbl, count);
            }
        } else {
            let _ = writeln!(stdout, "{}", count);
        }
        let _ = stdout.flush();
    }

    matched_any
}

fn highlight_matches(line: &str, regex: &Regex) -> String {
    let mut out = String::with_capacity(line.len() + 16);
    let mut last = 0;
    for m in regex.find_iter(line) {
        out.push_str(&line[last..m.start()]);
        out.push_str("\x1b[1;31m");
        out.push_str(m.as_str());
        out.push_str("\x1b[0m");
        last = m.end();
    }
    out.push_str(&line[last..]);
    out
}
