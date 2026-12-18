use std::fs;
use std::path::Path;

use crate::commands::{has_help_flag, human_size, CommandContext};

pub fn run(args: &[String], ctx: &mut CommandContext<'_>) -> i32 {
    if has_help_flag(args) {
        ctx.writeln_out("Usage: du [OPTION]... [FILE]...");
        ctx.writeln_out("Summarize disk usage of the set of FILEs, recursively for directories.");
        ctx.writeln_out("  -h, --human-readable  print sizes in human readable format (e.g., 1K 234M)");
        ctx.writeln_out("  -s, --summarize       display only a total for each argument");
        ctx.writeln_out("  -c, --total           produce a grand total");
        ctx.writeln_out("  -a, --all             write counts for all files, not just directories");
        ctx.writeln_out("  -d, --max-depth=N     print total for directory only if N or fewer levels deep");
        ctx.writeln_out("      --help            display this help and exit");
        return 0;
    }

    let mut human = false;
    let mut summarize = false;
    let mut total = false;
    let mut all = false;
    let mut max_depth: Option<usize> = None;
    let mut paths = Vec::new();
    let mut i = 0;

    while i < args.len() {
        let a = &args[i];
        if let Some(d) = a.strip_prefix("--max-depth=") {
            max_depth = d.parse().ok();
        } else if a == "-d" && i + 1 < args.len() {
            max_depth = args[i + 1].parse().ok();
            i += 1;
        } else if a == "--human-readable" {
            human = true;
        } else if a == "--summarize" {
            summarize = true;
        } else if a == "--total" {
            total = true;
        } else if a == "--all" {
            all = true;
        } else if a.starts_with('-') && a.len() > 1 {
            for ch in a[1..].chars() {
                match ch {
                    'h' => human = true,
                    's' => summarize = true,
                    'c' => total = true,
                    'a' => all = true,
                    _ => {
                        ctx.eprintln_err(&format!("du: invalid option -- '{}'", ch));
                        return 1;
                    }
                }
            }
        } else {
            paths.push(a.clone());
        }
        i += 1;
    }

    if paths.is_empty() {
        paths.push(".".to_string());
    }
    if summarize {
        max_depth = Some(0);
    }

    let mut grand_total = 0u64;
    let mut rc = 0;
    for p in &paths {
        let wp = ctx.resolve_path(p);
        if !wp.exists() {
            ctx.eprintln_err(&format!("du: cannot access '{}': No such file or directory", p));
            rc = 1;
            continue;
        }
        grand_total += walk_du(&wp, p, 0, max_depth, human, all, ctx);
    }
    if total {
        ctx.writeln_out(&format!("{}\ttotal", fmt_sz(grand_total, human)));
    }
    rc
}

fn walk_du(
    path: &Path,
    label: &str,
    depth: usize,
    max_depth: Option<usize>,
    human: bool,
    all: bool,
    ctx: &mut CommandContext<'_>,
) -> u64 {
    if ctx.is_cancelled() {
        return 0;
    }
    let meta = match fs::symlink_metadata(path) {
        Ok(m) => m,
        Err(_) => return 0,
    };
    if !meta.is_dir() {
        let sz = meta.len();
        if (all || depth == 0) && max_depth.map_or(true, |md| depth <= md) {
            ctx.writeln_out(&format!("{}\t{}", fmt_sz(sz, human), label));
        }
        return sz;
    }

    let mut sum = 0u64;
    if let Ok(entries) = fs::read_dir(path) {
        for entry in entries.flatten() {
            let ep = entry.path();
            let name = entry.file_name().to_string_lossy().to_string();
            let cl = format!("{}/{}", label.trim_end_matches('/'), name);
            sum += walk_du(&ep, &cl, depth + 1, max_depth, human, all, ctx);
        }
    }

    if max_depth.map_or(true, |md| depth <= md) {
        ctx.writeln_out(&format!("{}\t{}", fmt_sz(sum, human), label));
    }
    sum
}

fn fmt_sz(bytes: u64, human: bool) -> String {
    if human {
        human_size(bytes)
    } else {
        ((bytes + 1023) / 1024).to_string()
    }
}
