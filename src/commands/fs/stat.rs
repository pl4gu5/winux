use chrono::{DateTime, Local};
use std::fs;
use std::time::SystemTime;

use crate::commands::{has_help_flag, CommandContext};

pub fn run(args: &[String], ctx: &mut CommandContext<'_>) -> i32 {
    if has_help_flag(args) {
        ctx.writeln_out("Usage: stat [OPTION]... FILE...");
        ctx.writeln_out("Display file or file system status.");
        ctx.writeln_out("  -c, --format=FORMAT  use specified FORMAT instead of the default");
        ctx.writeln_out("      --help           display this help and exit");
        return 0;
    }

    let mut format_str: Option<String> = None;
    let mut files = Vec::new();
    let mut i = 0;
    while i < args.len() {
        let a = &args[i];
        if a == "-c" && i + 1 < args.len() {
            format_str = Some(args[i + 1].clone());
            i += 2;
        } else if let Some(f) = a.strip_prefix("--format=") {
            format_str = Some(f.to_string());
            i += 1;
        } else if a.starts_with('-') && a.len() > 1 {
            ctx.eprintln_err(&format!("stat: invalid option -- '{}'", &a[1..]));
            return 1;
        } else {
            files.push(a.clone());
            i += 1;
        }
    }

    if files.is_empty() {
        ctx.eprintln_err("stat: missing operand");
        return 1;
    }

    let mut rc = 0;
    for f in &files {
        let path = ctx.resolve_path(f);
        let meta = match fs::symlink_metadata(&path) {
            Ok(m) => m,
            Err(_) => {
                ctx.eprintln_err(&format!("stat: cannot stat '{}': No such file or directory", f));
                rc = 1;
                continue;
            }
        };

        let ftype = if meta.file_type().is_symlink() {
            "symbolic link"
        } else if meta.is_dir() {
            "directory"
        } else {
            "regular file"
        };
        let ro = meta.permissions().readonly();
        let mode_oct = if meta.is_dir() {
            if ro { "0555" } else { "0755" }
        } else if ro {
            "0444"
        } else {
            "0644"
        };
        let mode_sym = if meta.is_dir() {
            if ro { "dr-xr-xr-x" } else { "drwxr-xr-x" }
        } else if ro {
            "-r--r--r--"
        } else {
            "-rw-r--r--"
        };

        if let Some(ref fmt) = format_str {
            let out = fmt
                .replace("%s", &meta.len().to_string())
                .replace("%n", f)
                .replace("%F", ftype)
                .replace("%a", mode_oct)
                .replace("%A", mode_sym)
                .replace("%Y", &epoch_secs(meta.modified().ok()).to_string())
                .replace("%X", &epoch_secs(meta.accessed().ok()).to_string());
            ctx.writeln_out(&out);
        } else {
            let owner = crate::env::get_env(&ctx.env, "USER").unwrap_or("user").to_string();
            ctx.writeln_out(&format!("  File: {}", f));
            ctx.writeln_out(&format!(
                "  Size: {:<15} Blocks: {:<10} IO Block: 4096   {}",
                meta.len(),
                (meta.len() + 511) / 512,
                ftype
            ));
            ctx.writeln_out(&format!(
                "Access: ({}/{})  Uid: ( 1000/{})   Gid: ( 1000/{})",
                mode_oct, mode_sym, owner, owner
            ));
            ctx.writeln_out(&format!("Access: {}", fmt_time(meta.accessed().ok())));
            ctx.writeln_out(&format!("Modify: {}", fmt_time(meta.modified().ok())));
            ctx.writeln_out(&format!(" Birth: {}", fmt_time(meta.created().ok())));
        }
    }
    rc
}

fn fmt_time(t: Option<SystemTime>) -> String {
    t.map(|st| {
        let dt: DateTime<Local> = DateTime::from(st);
        dt.format("%Y-%m-%d %H:%M:%S.%f %z").to_string()
    })
    .unwrap_or_else(|| "-".to_string())
}

fn epoch_secs(t: Option<SystemTime>) -> i64 {
    t.and_then(|st| st.duration_since(SystemTime::UNIX_EPOCH).ok())
        .map(|d| d.as_secs() as i64)
        .unwrap_or(0)
}
