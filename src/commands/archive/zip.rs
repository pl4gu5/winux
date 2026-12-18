use std::fs::{self, File};
use std::io::Write;
use walkdir::WalkDir;
use zip::write::SimpleFileOptions;
use zip::{CompressionMethod, ZipWriter};

use crate::commands::{format_io_err, has_help_flag, CommandContext};

pub fn run(args: &[String], ctx: &mut CommandContext<'_>) -> i32 {
    if has_help_flag(args) {
        ctx.writeln_out("Usage: zip [OPTION]... ARCHIVE FILE...");
        ctx.writeln_out("Package and compress files into a zip archive.");
        ctx.writeln_out("  -r, --recurse-paths  travel the directory structure recursively");
        ctx.writeln_out("  -q, --quiet          quiet operation");
        ctx.writeln_out("      --help           display this help and exit");
        return 0;
    }

    let mut recursive = false;
    let mut quiet = false;
    let mut positional = Vec::new();
    for a in args {
        match a.as_str() {
            "-r" | "--recurse-paths" => recursive = true,
            "-q" | "--quiet" => quiet = true,
            "-rq" | "-qr" => {
                recursive = true;
                quiet = true;
            }
            _ => positional.push(a.clone()),
        }
    }

    if positional.len() < 2 {
        ctx.eprintln_err("zip error: Nothing to do! (usage: zip [-r] archive.zip file...)");
        return 12;
    }

    let archive_name = &positional[0];
    let archive_path = ctx.resolve_path(archive_name);
    let file = match File::create(&archive_path) {
        Ok(f) => f,
        Err(e) => {
            ctx.eprintln_err(&format!("zip: {}: {}", archive_name, format_io_err(&e)));
            return 1;
        }
    };

    let mut zip = ZipWriter::new(file);
    let opts = SimpleFileOptions::default().compression_method(CompressionMethod::Deflated);

    for target in &positional[1..] {
        let wp = ctx.resolve_path(target);
        if !wp.exists() {
            ctx.eprintln_err(&format!("zip warning: name not matched: {}", target));
            continue;
        }
        if wp.is_dir() && recursive {
            for entry in WalkDir::new(&wp).into_iter().flatten() {
                let ep = entry.path();
                let rel = ep.strip_prefix(&wp).unwrap_or(ep);
                let name = format!(
                    "{}/{}",
                    target.trim_end_matches('/'),
                    rel.to_string_lossy().replace('\\', "/")
                )
                .trim_end_matches('/')
                .to_string();
                if name.is_empty() {
                    continue;
                }
                if ep.is_dir() {
                    let _ = zip.add_directory(format!("{}/", name), opts);
                } else if let Ok(data) = fs::read(ep) {
                    if zip.start_file(&name, opts).is_ok() {
                        let _ = zip.write_all(&data);
                        if !quiet {
                            ctx.writeln_out(&format!("  adding: {}", name));
                        }
                    }
                }
            }
        } else if wp.is_file() {
            let entry_name = target.replace('\\', "/");
            if let Ok(data) = fs::read(&wp) {
                if zip.start_file(&entry_name, opts).is_ok() {
                    let _ = zip.write_all(&data);
                    if !quiet {
                        ctx.writeln_out(&format!("  adding: {}", entry_name));
                    }
                }
            }
        }
    }

    if let Err(e) = zip.finish() {
        ctx.eprintln_err(&format!("zip: error finalizing archive: {}", e));
        return 1;
    }
    0
}
