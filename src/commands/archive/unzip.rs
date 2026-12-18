use std::fs::{self, File};
use std::io;
use zip::ZipArchive;

use crate::commands::{format_io_err, has_help_flag, CommandContext};

pub fn run(args: &[String], ctx: &mut CommandContext<'_>) -> i32 {
    if has_help_flag(args) {
        ctx.writeln_out("Usage: unzip [OPTION]... ARCHIVE [-d EXDIR]");
        ctx.writeln_out("List, test and extract compressed files in a ZIP archive.");
        ctx.writeln_out("  -l         list files (short format)");
        ctx.writeln_out("  -d EXDIR   extract files into EXDIR");
        ctx.writeln_out("  -q         quiet mode");
        ctx.writeln_out("      --help display this help and exit");
        return 0;
    }

    let mut list_only = false;
    let mut quiet = false;
    let mut dest_dir: Option<String> = None;
    let mut archive_arg: Option<String> = None;
    let mut i = 0;

    while i < args.len() {
        let a = &args[i];
        if a == "-l" {
            list_only = true;
        } else if a == "-q" {
            quiet = true;
        } else if a == "-d" && i + 1 < args.len() {
            dest_dir = Some(args[i + 1].clone());
            i += 1;
        } else if archive_arg.is_none() {
            archive_arg = Some(a.clone());
        }
        i += 1;
    }

    let Some(archive_name) = archive_arg else {
        ctx.eprintln_err("unzip: missing archive filename");
        return 10;
    };
    let path = ctx.resolve_path(&archive_name);
    let file = match File::open(&path) {
        Ok(f) => f,
        Err(e) => {
            ctx.eprintln_err(&format!("unzip: cannot find or open {}: {}", archive_name, format_io_err(&e)));
            return 9;
        }
    };

    let mut archive = match ZipArchive::new(file) {
        Ok(a) => a,
        Err(e) => {
            ctx.eprintln_err(&format!("unzip: {}: {}", archive_name, e));
            return 9;
        }
    };

    if list_only {
        ctx.writeln_out(&format!("Archive:  {}", archive_name));
        ctx.writeln_out("  Length      Name");
        ctx.writeln_out("---------   ----");
        let mut total = 0u64;
        for idx in 0..archive.len() {
            if let Ok(entry) = archive.by_index(idx) {
                total += entry.size();
                ctx.writeln_out(&format!("{:>9}   {}", entry.size(), entry.name()));
            }
        }
        ctx.writeln_out("---------   ----");
        ctx.writeln_out(&format!("{:>9}   {} files", total, archive.len()));
        return 0;
    }

    let out_root = dest_dir
        .map(|d| ctx.resolve_path(&d))
        .unwrap_or_else(|| ctx.cwd.clone());
    let _ = fs::create_dir_all(&out_root);

    for idx in 0..archive.len() {
        let mut entry = match archive.by_index(idx) {
            Ok(e) => e,
            Err(e) => {
                ctx.eprintln_err(&format!("unzip: {}", e));
                return 1;
            }
        };
        let Some(rel) = entry.enclosed_name() else {
            continue;
        };
        let out_path = out_root.join(rel);
        if entry.is_dir() {
            let _ = fs::create_dir_all(&out_path);
        } else {
            if let Some(parent) = out_path.parent() {
                let _ = fs::create_dir_all(parent);
            }
            if !quiet {
                ctx.writeln_out(&format!("  inflating: {}", entry.name()));
            }
            match File::create(&out_path) {
                Ok(mut out_file) => {
                    if let Err(e) = io::copy(&mut entry, &mut out_file) {
                        ctx.eprintln_err(&format!("unzip: {}: {}", entry.name(), e));
                        return 1;
                    }
                }
                Err(e) => {
                    ctx.eprintln_err(&format!("unzip: {}: {}", entry.name(), format_io_err(&e)));
                    return 1;
                }
            }
        }
    }
    0
}
