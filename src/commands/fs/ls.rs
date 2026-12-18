use chrono::{DateTime, Local};
use std::fs::{self, Metadata};
use std::path::{Path, PathBuf};
use std::time::SystemTime;

use crate::commands::{has_help_flag, human_size, is_executable, is_hidden, CommandContext};

#[derive(Default)]
struct LsOpts {
    long: bool,
    all: bool,
    almost_all: bool,
    human: bool,
    recursive: bool,
    sort_time: bool,
    sort_size: bool,
    reverse: bool,
    one_per_line: bool,
    dir_itself: bool,
    color_mode: ColorMode,
    paths: Vec<String>,
}

#[derive(Default, PartialEq)]
enum ColorMode {
    #[default]
    Auto,
    Always,
    Never,
}

struct EntryInfo {
    name: String,
    path: PathBuf,
    meta: Option<Metadata>,
}

pub fn run(args: &[String], ctx: &mut CommandContext<'_>) -> i32 {
    if has_help_flag(args) {
        ctx.writeln_out("Usage: ls [OPTION]... [FILE]...");
        ctx.writeln_out("List information about the FILEs (the current directory by default).");
        ctx.writeln_out("");
        ctx.writeln_out("  -a, --all             do not ignore entries starting with . or hidden files");
        ctx.writeln_out("  -A, --almost-all      do not list implied . and ..");
        ctx.writeln_out("  -d, --directory       list directories themselves, not their contents");
        ctx.writeln_out("  -h, --human-readable  with -l, print sizes like 1K 234M 2G");
        ctx.writeln_out("  -l                    use a long listing format");
        ctx.writeln_out("  -r, --reverse         reverse order while sorting");
        ctx.writeln_out("  -R, --recursive       list subdirectories recursively");
        ctx.writeln_out("  -S                    sort by file size, largest first");
        ctx.writeln_out("  -t                    sort by time, newest first");
        ctx.writeln_out("  -1                    list one file per line");
        ctx.writeln_out("      --color[=WHEN]    colorize output (auto, always, never)");
        ctx.writeln_out("      --help            display this help and exit");
        return 0;
    }

    let mut opts = LsOpts::default();
    let mut end_opts = false;

    for arg in args {
        if end_opts {
            opts.paths.push(arg.clone());
            continue;
        }
        if arg == "--" {
            end_opts = true;
            continue;
        }
        if let Some(rest) = arg.strip_prefix("--color=") {
            opts.color_mode = match rest {
                "always" | "yes" | "force" => ColorMode::Always,
                "never" | "no" | "none" => ColorMode::Never,
                _ => ColorMode::Auto,
            };
            continue;
        }
        match arg.as_str() {
            "--color" => opts.color_mode = ColorMode::Always,
            "--all" => opts.all = true,
            "--almost-all" => opts.almost_all = true,
            "--directory" => opts.dir_itself = true,
            "--human-readable" => opts.human = true,
            "--reverse" => opts.reverse = true,
            "--recursive" => opts.recursive = true,
            _ if arg.starts_with('-') && arg.len() > 1 => {
                for ch in arg[1..].chars() {
                    match ch {
                        'l' => opts.long = true,
                        'a' => opts.all = true,
                        'A' => opts.almost_all = true,
                        'h' => opts.human = true,
                        'R' => opts.recursive = true,
                        't' => opts.sort_time = true,
                        'S' => opts.sort_size = true,
                        'r' => opts.reverse = true,
                        '1' => opts.one_per_line = true,
                        'd' => opts.dir_itself = true,
                        'F' => {}
                        _ => {
                            ctx.eprintln_err(&format!("ls: invalid option -- '{}'", ch));
                            return 2;
                        }
                    }
                }
            }
            _ => opts.paths.push(arg.clone()),
        }
    }

    if opts.paths.is_empty() {
        opts.paths.push(".".to_string());
    }

    let use_color = match opts.color_mode {
        ColorMode::Always => true,
        ColorMode::Never => false,
        ColorMode::Auto => ctx.color,
    };

    let mut rc = 0;
    let mut file_entries = Vec::new();
    let mut dir_targets = Vec::new();

    for p in &opts.paths {
        let win_p = ctx.resolve_path(p);
        match fs::symlink_metadata(&win_p) {
            Ok(meta) => {
                if opts.dir_itself || !meta.is_dir() {
                    file_entries.push(EntryInfo {
                        name: p.clone(),
                        path: win_p,
                        meta: Some(meta),
                    });
                } else {
                    dir_targets.push((p.clone(), win_p));
                }
            }
            Err(_) => {
                ctx.eprintln_err(&format!("ls: cannot access '{}': No such file or directory", p));
                rc = 2;
            }
        }
    }

    if !file_entries.is_empty() {
        sort_entries(&mut file_entries, &opts);
        print_entries(&file_entries, &opts, use_color, ctx);
        if !dir_targets.is_empty() {
            ctx.writeln_out("");
        }
    }

    let show_header = opts.recursive || opts.paths.len() > 1 || (!file_entries.is_empty() && !dir_targets.is_empty());
    for (i, (label, path)) in dir_targets.iter().enumerate() {
        if i > 0 {
            ctx.writeln_out("");
        }
        if list_dir(label, path, &opts, use_color, show_header, ctx) != 0 {
            rc = 2;
        }
    }

    rc
}

fn list_dir(
    label: &str,
    dir: &Path,
    opts: &LsOpts,
    use_color: bool,
    show_header: bool,
    ctx: &mut CommandContext<'_>,
) -> i32 {
    if ctx.is_cancelled() {
        return 130;
    }
    if show_header {
        ctx.writeln_out(&format!("{}:", label));
    }

    let read = match fs::read_dir(dir) {
        Ok(r) => r,
        Err(e) => {
            ctx.eprintln_err(&format!(
                "ls: cannot open directory '{}': {}",
                label,
                crate::commands::format_io_err(&e)
            ));
            return 2;
        }
    };

    let mut entries = Vec::new();
    if opts.all {
        entries.push(EntryInfo {
            name: ".".to_string(),
            path: dir.to_path_buf(),
            meta: fs::symlink_metadata(dir).ok(),
        });
        let parent = dir.parent().unwrap_or(dir);
        entries.push(EntryInfo {
            name: "..".to_string(),
            path: parent.to_path_buf(),
            meta: fs::symlink_metadata(parent).ok(),
        });
    }

    let mut subdirs = Vec::new();
    for item in read.flatten() {
        let name = item.file_name().to_string_lossy().to_string();
        let path = item.path();
        if !opts.all && !opts.almost_all && is_hidden(&path, &name) {
            continue;
        }
        let meta = fs::symlink_metadata(&path).ok();
        entries.push(EntryInfo { name, path, meta });
    }

    sort_entries(&mut entries, opts);

    if opts.long {
        let total_blocks: u64 = entries
            .iter()
            .filter_map(|e| e.meta.as_ref())
            .map(|m| (m.len() + 1023) / 1024)
            .sum();
        ctx.writeln_out(&format!("total {}", total_blocks));
    }

    print_entries(&entries, opts, use_color, ctx);

    if opts.recursive {
        for e in &entries {
            if e.name == "." || e.name == ".." {
                continue;
            }
            if e.meta.as_ref().map(|m| m.is_dir() && !m.file_type().is_symlink()).unwrap_or(false) {
                let child_label = if label.ends_with('/') {
                    format!("{}{}", label, e.name)
                } else {
                    format!("{}/{}", label, e.name)
                };
                subdirs.push((child_label, e.path.clone()));
            }
        }
        for (child_label, child_path) in subdirs {
            ctx.writeln_out("");
            list_dir(&child_label, &child_path, opts, use_color, true, ctx);
        }
    }

    0
}

fn sort_entries(entries: &mut [EntryInfo], opts: &LsOpts) {
    entries.sort_by(|a, b| {
        let ord = if opts.sort_size {
            let sa = a.meta.as_ref().map(|m| m.len()).unwrap_or(0);
            let sb = b.meta.as_ref().map(|m| m.len()).unwrap_or(0);
            sb.cmp(&sa).then_with(|| a.name.to_lowercase().cmp(&b.name.to_lowercase()))
        } else if opts.sort_time {
            let ta = a.meta.as_ref().and_then(|m| m.modified().ok()).unwrap_or(SystemTime::UNIX_EPOCH);
            let tb = b.meta.as_ref().and_then(|m| m.modified().ok()).unwrap_or(SystemTime::UNIX_EPOCH);
            tb.cmp(&ta).then_with(|| a.name.to_lowercase().cmp(&b.name.to_lowercase()))
        } else {
            a.name.to_lowercase().cmp(&b.name.to_lowercase())
        };
        if opts.reverse { ord.reverse() } else { ord }
    });
}

fn print_entries(entries: &[EntryInfo], opts: &LsOpts, use_color: bool, ctx: &mut CommandContext<'_>) {
    if opts.long {
        let size_strs: Vec<String> = entries
            .iter()
            .map(|e| {
                let len = e.meta.as_ref().map(|m| m.len()).unwrap_or(0);
                if opts.human {
                    human_size(len)
                } else {
                    len.to_string()
                }
            })
            .collect();
        let max_size_w = size_strs.iter().map(|s| s.len()).max().unwrap_or(1);
        let owner = crate::env::get_env(&ctx.env, "USER").unwrap_or("user").to_string();

        for (e, size_s) in entries.iter().zip(size_strs.iter()) {
            let (mode, time_s, link_target) = format_meta(e);
            let colored_name = colorize(&e.name, &e.path, e.meta.as_ref(), use_color);
            let line = if let Some(target) = link_target {
                format!(
                    "{} 1 {:<6} {:<6} {:>width$} {} {} -> {}",
                    mode,
                    owner,
                    owner,
                    size_s,
                    time_s,
                    colored_name,
                    target,
                    width = max_size_w
                )
            } else {
                format!(
                    "{} 1 {:<6} {:<6} {:>width$} {} {}",
                    mode,
                    owner,
                    owner,
                    size_s,
                    time_s,
                    colored_name,
                    width = max_size_w
                )
            };
            if !ctx.writeln_out(&line) {
                break;
            }
        }
    } else if opts.one_per_line || !ctx.stdout_is_tty {
        for e in entries {
            let name = colorize(&e.name, &e.path, e.meta.as_ref(), use_color);
            if !ctx.writeln_out(&name) {
                break;
            }
        }
    } else {
        // Multi-column output for interactive TTY
        if entries.is_empty() {
            return;
        }
        let term_w = crate::terminal::terminal_width().max(20);
        let max_len = entries.iter().map(|e| e.name.chars().count()).max().unwrap_or(1);
        let col_w = max_len + 2;
        let cols = (term_w / col_w).max(1);
        let rows = (entries.len() + cols - 1) / cols;

        for r in 0..rows {
            let mut line = String::new();
            for c in 0..cols {
                let idx = c * rows + r;
                if idx >= entries.len() {
                    break;
                }
                let e = &entries[idx];
                let colored = colorize(&e.name, &e.path, e.meta.as_ref(), use_color);
                line.push_str(&colored);
                if c + 1 < cols && (c + 1) * rows + r < entries.len() {
                    let pad = col_w.saturating_sub(e.name.chars().count());
                    for _ in 0..pad {
                        line.push(' ');
                    }
                }
            }
            if !ctx.writeln_out(&line) {
                break;
            }
        }
    }
}

fn format_meta(e: &EntryInfo) -> (String, String, Option<String>) {
    let Some(meta) = &e.meta else {
        return ("----------".to_string(), "Jan  1 00:00".to_string(), None);
    };
    let ft = meta.file_type();
    let ftype = if ft.is_symlink() {
        'l'
    } else if ft.is_dir() {
        'd'
    } else {
        '-'
    };
    let ro = meta.permissions().readonly();
    let exec = ft.is_dir() || is_executable(&e.path);
    let r = 'r';
    let w = if ro { '-' } else { 'w' };
    let x = if exec { 'x' } else { '-' };
    let mode = format!("{}{}{}{}{}{}{}{}{}{}", ftype, r, w, x, r, '-', x, r, '-', x);

    let time_s = meta
        .modified()
        .ok()
        .map(|t| {
            let dt: DateTime<Local> = DateTime::from(t);
            dt.format("%b %e %H:%M").to_string()
        })
        .unwrap_or_else(|| "Jan  1 00:00".to_string());

    let link_target = if ft.is_symlink() {
        fs::read_link(&e.path).ok().map(|p| crate::path::to_linux_path(&p))
    } else {
        None
    };

    (mode, time_s, link_target)
}

fn colorize(name: &str, path: &Path, meta: Option<&Metadata>, use_color: bool) -> String {
    if !use_color {
        return name.to_string();
    }
    let Some(m) = meta else {
        return name.to_string();
    };
    if m.file_type().is_symlink() {
        format!("\x1b[1;36m{}\x1b[0m", name)
    } else if m.is_dir() {
        format!("\x1b[1;34m{}\x1b[0m", name)
    } else if is_executable(path) {
        format!("\x1b[1;32m{}\x1b[0m", name)
    } else {
        let lower = name.to_lowercase();
        if lower.ends_with(".zip")
            || lower.ends_with(".tar")
            || lower.ends_with(".gz")
            || lower.ends_with(".7z")
        {
            format!("\x1b[1;31m{}\x1b[0m", name)
        } else {
            name.to_string()
        }
    }
}
