use std::fs;
use std::io::Cursor;
use std::time::SystemTime;
use walkdir::WalkDir;

use crate::commands::{has_help_flag, CommandContext};
use crate::exec::dispatch::run_non_builtin;
use crate::path::glob_match;

struct FindOpts {
    roots: Vec<String>,
    name: Option<String>,
    iname: Option<String>,
    file_type: Option<char>,
    size_cmp: Option<(char, u64)>, // ('+'/'-'/'=', bytes)
    mtime_cmp: Option<(char, i64)>, // ('+'/'-'/'=', days)
    maxdepth: Option<usize>,
    mindepth: Option<usize>,
    delete: bool,
    exec_cmd: Option<Vec<String>>,
}

pub fn run(args: &[String], ctx: &mut CommandContext<'_>) -> i32 {
    if has_help_flag(args) {
        ctx.writeln_out("Usage: find [path...] [expression]");
        ctx.writeln_out("Search for files in a directory hierarchy.");
        ctx.writeln_out("  -name PATTERN     base name matches shell PATTERN");
        ctx.writeln_out("  -iname PATTERN    like -name, but case insensitive");
        ctx.writeln_out("  -type [f|d|l]     file is of type regular file, directory, or symlink");
        ctx.writeln_out("  -size [+-]N[c|k|M|G]  file uses N units of space");
        ctx.writeln_out("  -mtime [+-]N      file data was last modified N*24 hours ago");
        ctx.writeln_out("  -maxdepth N       descend at most N levels");
        ctx.writeln_out("  -mindepth N       do not apply tests at levels less than N");
        ctx.writeln_out("  -delete           delete matching files");
        ctx.writeln_out("  -exec CMD {} ;    execute CMD on each match");
        ctx.writeln_out("      --help        display this help and exit");
        return 0;
    }

    let mut opts = FindOpts {
        roots: Vec::new(),
        name: None,
        iname: None,
        file_type: None,
        size_cmp: None,
        mtime_cmp: None,
        maxdepth: None,
        mindepth: None,
        delete: false,
        exec_cmd: None,
    };

    let mut i = 0;
    let mut parsing_roots = true;
    while i < args.len() {
        let a = &args[i];
        if parsing_roots && !a.starts_with('-') && a != "!" && a != "(" {
            opts.roots.push(a.clone());
            i += 1;
            continue;
        }
        parsing_roots = false;
        match a.as_str() {
            "-name" if i + 1 < args.len() => {
                opts.name = Some(args[i + 1].clone());
                i += 2;
            }
            "-iname" if i + 1 < args.len() => {
                opts.iname = Some(args[i + 1].clone());
                i += 2;
            }
            "-type" if i + 1 < args.len() => {
                opts.file_type = args[i + 1].chars().next();
                i += 2;
            }
            "-size" if i + 1 < args.len() => {
                match parse_size(&args[i + 1]) {
                    Some(s) => opts.size_cmp = Some(s),
                    None => {
                        ctx.eprintln_err(&format!("find: invalid argument '{}' to '-size'", args[i + 1]));
                        return 1;
                    }
                }
                i += 2;
            }
            "-mtime" if i + 1 < args.len() => {
                match parse_mtime(&args[i + 1]) {
                    Some(m) => opts.mtime_cmp = Some(m),
                    None => {
                        ctx.eprintln_err(&format!("find: invalid argument '{}' to '-mtime'", args[i + 1]));
                        return 1;
                    }
                }
                i += 2;
            }
            "-maxdepth" if i + 1 < args.len() => {
                opts.maxdepth = args[i + 1].parse().ok();
                i += 2;
            }
            "-mindepth" if i + 1 < args.len() => {
                opts.mindepth = args[i + 1].parse().ok();
                i += 2;
            }
            "-delete" => {
                opts.delete = true;
                i += 1;
            }
            "-print" => {
                i += 1;
            }
            "-exec" => {
                i += 1;
                let mut cmd_parts = Vec::new();
                while i < args.len() {
                    if args[i] == ";" || args[i] == "+" {
                        i += 1;
                        break;
                    }
                    cmd_parts.push(args[i].clone());
                    i += 1;
                }
                if cmd_parts.is_empty() {
                    ctx.eprintln_err("find: missing argument to '-exec'");
                    return 1;
                }
                opts.exec_cmd = Some(cmd_parts);
            }
            _ => {
                ctx.eprintln_err(&format!("find: unknown predicate '{}'", a));
                return 1;
            }
        }
    }

    if opts.roots.is_empty() {
        opts.roots.push(".".to_string());
    }

    let now = SystemTime::now();
    let mut rc = 0;

    for root_label in &opts.roots {
        let root_path = ctx.resolve_path(root_label);
        if !root_path.exists() {
            ctx.eprintln_err(&format!("find: '{}': No such file or directory", root_label));
            rc = 1;
            continue;
        }

        let mut walker = WalkDir::new(&root_path);
        if let Some(md) = opts.maxdepth {
            walker = walker.max_depth(md);
        }
        if let Some(mn) = opts.mindepth {
            walker = walker.min_depth(mn);
        }
        if opts.delete {
            walker = walker.contents_first(true);
        }

        for entry_res in walker {
            if ctx.is_cancelled() {
                return 130;
            }
            let entry = match entry_res {
                Ok(e) => e,
                Err(_) => continue,
            };
            let ep = entry.path();
            let meta = match fs::symlink_metadata(ep) {
                Ok(m) => m,
                Err(_) => continue,
            };
            let fname = entry.file_name().to_string_lossy().to_string();

            if let Some(ref pat) = opts.name {
                if !glob_match(pat, &fname, false) {
                    continue;
                }
            }
            if let Some(ref pat) = opts.iname {
                if !glob_match(pat, &fname, true) {
                    continue;
                }
            }
            if let Some(ft) = opts.file_type {
                let ok = match ft {
                    'f' => meta.is_file(),
                    'd' => meta.is_dir(),
                    'l' => meta.file_type().is_symlink(),
                    _ => false,
                };
                if !ok {
                    continue;
                }
            }
            if let Some((op, bytes)) = opts.size_cmp {
                let sz = meta.len();
                let ok = match op {
                    '+' => sz > bytes,
                    '-' => sz < bytes,
                    _ => sz == bytes,
                };
                if !ok {
                    continue;
                }
            }
            if let Some((op, days)) = opts.mtime_cmp {
                let age_days = meta
                    .modified()
                    .ok()
                    .and_then(|m| now.duration_since(m).ok())
                    .map(|d| (d.as_secs() / 86400) as i64)
                    .unwrap_or(0);
                let ok = match op {
                    '+' => age_days > days,
                    '-' => age_days < days,
                    _ => age_days == days,
                };
                if !ok {
                    continue;
                }
            }

            let rel_display = if let Ok(rel) = ep.strip_prefix(&root_path) {
                let rel_s = rel.to_string_lossy().replace('\\', "/");
                if rel_s.is_empty() {
                    root_label.clone()
                } else {
                    format!("{}/{}", root_label.trim_end_matches('/'), rel_s)
                }
            } else {
                crate::path::to_linux_path(ep)
            };

            if opts.delete {
                let r = if meta.is_dir() {
                    fs::remove_dir(ep)
                } else {
                    fs::remove_file(ep)
                };
                if let Err(e) = r {
                    ctx.eprintln_err(&format!(
                        "find: cannot delete '{}': {}",
                        rel_display,
                        crate::commands::format_io_err(&e)
                    ));
                    rc = 1;
                }
            } else if let Some(ref tpl) = opts.exec_cmd {
                let cmd_name = &tpl[0];
                let exec_args: Vec<String> = tpl[1..]
                    .iter()
                    .map(|a| a.replace("{}", &rel_display))
                    .collect();
                let mut empty_in = Cursor::new(Vec::<u8>::new());
                let mut sub_ctx = CommandContext {
                    stdin: &mut empty_in,
                    stdout: ctx.stdout,
                    stderr: ctx.stderr,
                    cwd: ctx.cwd.clone(),
                    env: ctx.env.clone(),
                    cancel: ctx.cancel.clone(),
                    color: ctx.color,
                    stdout_is_tty: ctx.stdout_is_tty,
                    stdin_is_tty: false,
                    has_piped_stdin: false,
                    direct_console: false,
                    mappings: ctx.mappings.clone(),
                };
                run_non_builtin(cmd_name, &exec_args, &mut sub_ctx);
            } else if !ctx.writeln_out(&rel_display) {
                return 0;
            }
        }
    }
    rc
}

fn parse_size(s: &str) -> Option<(char, u64)> {
    let (op, rest) = if let Some(r) = s.strip_prefix('+') {
        ('+', r)
    } else if let Some(r) = s.strip_prefix('-') {
        ('-', r)
    } else {
        ('=', s)
    };
    if rest.is_empty() {
        return None;
    }
    let last = rest.chars().last()?;
    let (num_s, mult) = match last {
        'c' => (&rest[..rest.len() - 1], 1u64),
        'k' | 'K' => (&rest[..rest.len() - 1], 1024u64),
        'M' => (&rest[..rest.len() - 1], 1024 * 1024),
        'G' => (&rest[..rest.len() - 1], 1024 * 1024 * 1024),
        'b' => (&rest[..rest.len() - 1], 512u64),
        '0'..='9' => (rest, 512u64),
        _ => return None,
    };
    let n: u64 = num_s.parse().ok()?;
    Some((op, n.saturating_mul(mult)))
}

fn parse_mtime(s: &str) -> Option<(char, i64)> {
    let (op, rest) = if let Some(r) = s.strip_prefix('+') {
        ('+', r)
    } else if let Some(r) = s.strip_prefix('-') {
        ('-', r)
    } else {
        ('=', s)
    };
    let n: i64 = rest.parse().ok()?;
    Some((op, n))
}
