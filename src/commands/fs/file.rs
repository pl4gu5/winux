use std::fs::{self, File};
use std::io::Read;

use crate::commands::{format_io_err, has_help_flag, CommandContext};

pub fn run(args: &[String], ctx: &mut CommandContext<'_>) -> i32 {
    if has_help_flag(args) || args.is_empty() {
        ctx.writeln_out("Usage: file [OPTION]... FILE...");
        ctx.writeln_out("Determine type of FILEs.");
        ctx.writeln_out("  -b, --brief  do not prepend filenames to output lines");
        ctx.writeln_out("      --help   display this help and exit");
        return if args.is_empty() { 1 } else { 0 };
    }

    let mut brief = false;
    let mut files = Vec::new();
    for a in args {
        match a.as_str() {
            "-b" | "--brief" => brief = true,
            _ if a.starts_with('-') && a.len() > 1 => {
                ctx.eprintln_err(&format!("file: invalid option -- '{}'", &a[1..]));
                return 1;
            }
            _ => files.push(a.clone()),
        }
    }

    if files.is_empty() {
        ctx.eprintln_err("file: missing file operand");
        return 1;
    }

    let mut rc = 0;
    for f in &files {
        let path = ctx.resolve_path(f);
        let desc = match fs::symlink_metadata(&path) {
            Err(e) => {
                format!("cannot open `{}' ({})", f, format_io_err(&e))
            }
            Ok(meta) => {
                if meta.file_type().is_symlink() {
                    let target = fs::read_link(&path)
                        .map(|t| crate::path::to_linux_path(&t))
                        .unwrap_or_else(|_| "?".to_string());
                    format!("symbolic link to {}", target)
                } else if meta.is_dir() {
                    "directory".to_string()
                } else if meta.len() == 0 {
                    "empty".to_string()
                } else {
                    match File::open(&path) {
                        Ok(mut file) => {
                            let mut buf = [0u8; 4096];
                            let n = file.read(&mut buf).unwrap_or(0);
                            classify_bytes(&buf[..n])
                        }
                        Err(e) => {
                            rc = 1;
                            format!("cannot open `{}' ({})", f, format_io_err(&e))
                        }
                    }
                }
            }
        };

        if brief {
            ctx.writeln_out(&desc);
        } else {
            ctx.writeln_out(&format!("{}: {}", f, desc));
        }
    }
    rc
}

fn classify_bytes(b: &[u8]) -> String {
    if b.is_empty() {
        return "empty".to_string();
    }
    if b.starts_with(b"\x7fELF") {
        return "ELF executable/shared object".to_string();
    }
    if b.starts_with(b"MZ") {
        return "PE32/PE32+ executable (Windows)".to_string();
    }
    if b.starts_with(b"\x89PNG\r\n\x1a\n") {
        return "PNG image data".to_string();
    }
    if b.starts_with(&[0xFF, 0xD8, 0xFF]) {
        return "JPEG image data".to_string();
    }
    if b.starts_with(b"GIF87a") || b.starts_with(b"GIF89a") {
        return "GIF image data".to_string();
    }
    if b.starts_with(b"%PDF-") {
        return "PDF document".to_string();
    }
    if b.starts_with(b"PK\x03\x04") || b.starts_with(b"PK\x05\x06") {
        return "Zip archive data".to_string();
    }
    if b.starts_with(&[0x1F, 0x8B]) {
        return "gzip compressed data".to_string();
    }
    if b.starts_with(b"7z\xBC\xAF\x27\x1C") {
        return "7-zip archive data".to_string();
    }
    if b.starts_with(b"SQLite format 3\0") {
        return "SQLite 3.x database".to_string();
    }
    if b.starts_with(b"#!") {
        let first_line = String::from_utf8_lossy(
            b.split(|&c| c == b'\n').next().unwrap_or(b),
        );
        return format!("{} script, text executable", first_line.trim_end());
    }
    if b.starts_with(&[0xEF, 0xBB, 0xBF]) {
        return "UTF-8 Unicode (with BOM) text".to_string();
    }
    if b.contains(&0) {
        return "data".to_string();
    }
    if let Ok(s) = std::str::from_utf8(b) {
        let has_crlf = s.contains("\r\n");
        let is_ascii = s.is_ascii();
        let kind = if is_ascii { "ASCII text" } else { "UTF-8 Unicode text" };
        if has_crlf {
            format!("{}, with CRLF line terminators", kind)
        } else {
            kind.to_string()
        }
    } else {
        "data".to_string()
    }
}
