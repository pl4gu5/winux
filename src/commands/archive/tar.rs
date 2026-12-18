use flate2::read::GzDecoder;
use flate2::write::GzEncoder;
use flate2::Compression;
use std::fs::{self, File};
use std::io::Read;
use tar::{Archive, Builder};

use crate::commands::{format_io_err, has_help_flag, CommandContext};

pub fn run(args: &[String], ctx: &mut CommandContext<'_>) -> i32 {
    if has_help_flag(args) {
        ctx.writeln_out("Usage: tar [OPTION]... [FILE]...");
        ctx.writeln_out("Create, list, or extract tar / tar.gz archives.");
        ctx.writeln_out("  -c, --create     create a new archive");
        ctx.writeln_out("  -x, --extract    extract files from an archive");
        ctx.writeln_out("  -t, --list       list the contents of an archive");
        ctx.writeln_out("  -z, --gzip       filter archive through gzip");
        ctx.writeln_out("  -f, --file=FILE  use archive file FILE");
        ctx.writeln_out("  -C DIR           change to directory DIR before extracting");
        ctx.writeln_out("  -v, --verbose    verbosely list files processed");
        ctx.writeln_out("      --help       display this help and exit");
        return 0;
    }

    let mut create = false;
    let mut extract = false;
    let mut list = false;
    let mut gzip = false;
    let mut verbose = false;
    let mut file_arg: Option<String> = None;
    let mut chdir: Option<String> = None;
    let mut targets = Vec::new();
    let mut i = 0;

    while i < args.len() {
        let a = &args[i];
        if a == "-f" && i + 1 < args.len() {
            file_arg = Some(args[i + 1].clone());
            i += 2;
            continue;
        }
        if a == "-C" && i + 1 < args.len() {
            chdir = Some(args[i + 1].clone());
            i += 2;
            continue;
        }
        if a.starts_with("--file=") {
            file_arg = Some(a["--file=".len()..].to_string());
        } else if a == "--create" {
            create = true;
        } else if a == "--extract" {
            extract = true;
        } else if a == "--list" {
            list = true;
        } else if a == "--gzip" {
            gzip = true;
        } else if a == "--verbose" {
            verbose = true;
        } else if (a.starts_with('-') && a.len() > 1) || (i == 0 && !a.contains('/') && a.chars().all(|c| "cxtzvf".contains(c))) {
            let flags = a.trim_start_matches('-');
            let chars: Vec<char> = flags.chars().collect();
            let mut ci = 0;
            while ci < chars.len() {
                match chars[ci] {
                    'c' => create = true,
                    'x' => extract = true,
                    't' => list = true,
                    'z' => gzip = true,
                    'v' => verbose = true,
                    'f' => {
                        let rest: String = chars[ci + 1..].iter().collect();
                        if !rest.is_empty() {
                            file_arg = Some(rest);
                            break;
                        } else if i + 1 < args.len() {
                            i += 1;
                            file_arg = Some(args[i].clone());
                            break;
                        }
                    }
                    other => {
                        ctx.eprintln_err(&format!("tar: invalid option -- '{}'", other));
                        return 2;
                    }
                }
                ci += 1;
            }
        } else {
            targets.push(a.clone());
        }
        i += 1;
    }

    let Some(archive_name) = file_arg else {
        ctx.eprintln_err("tar: refusing to read/write archive from/to terminal; specify -f FILE");
        return 2;
    };
    let archive_path = ctx.resolve_path(&archive_name);

    // Auto-detect gzip by extension when listing/extracting
    if !create && !gzip {
        let lower = archive_name.to_lowercase();
        if lower.ends_with(".gz") || lower.ends_with(".tgz") {
            gzip = true;
        }
    }

    if create {
        let out_file = match File::create(&archive_path) {
            Ok(f) => f,
            Err(e) => {
                ctx.eprintln_err(&format!("tar: {}: Cannot open: {}", archive_name, format_io_err(&e)));
                return 2;
            }
        };
        let res: std::io::Result<()> = if gzip {
            let enc = GzEncoder::new(out_file, Compression::default());
            let mut builder = Builder::new(enc);
            add_targets(&mut builder, &targets, verbose, ctx).and_then(|_| {
                let enc = builder.into_inner()?;
                enc.finish()?;
                Ok(())
            })
        } else {
            let mut builder = Builder::new(out_file);
            add_targets(&mut builder, &targets, verbose, ctx).and_then(|_| builder.finish())
        };
        if let Err(e) = res {
            ctx.eprintln_err(&format!("tar: {}: {}", archive_name, e));
            return 2;
        }
        return 0;
    }

    if extract || list {
        let in_file = match File::open(&archive_path) {
            Ok(f) => f,
            Err(e) => {
                ctx.eprintln_err(&format!("tar: {}: Cannot open: {}", archive_name, format_io_err(&e)));
                return 2;
            }
        };
        let reader: Box<dyn Read> = if gzip {
            Box::new(GzDecoder::new(in_file))
        } else {
            Box::new(in_file)
        };
        let mut archive = Archive::new(reader);

        if list {
            match archive.entries() {
                Ok(entries) => {
                    for entry in entries.flatten() {
                        if let Ok(p) = entry.path() {
                            ctx.writeln_out(&p.to_string_lossy().replace('\\', "/"));
                        }
                    }
                    return 0;
                }
                Err(e) => {
                    ctx.eprintln_err(&format!("tar: {}: {}", archive_name, e));
                    return 2;
                }
            }
        }

        let dest = if let Some(ref c) = chdir {
            ctx.resolve_path(c)
        } else {
            ctx.cwd.clone()
        };
        let _ = fs::create_dir_all(&dest);

        match archive.entries() {
            Ok(entries) => {
                for entry_res in entries {
                    let mut entry = match entry_res {
                        Ok(e) => e,
                        Err(e) => {
                            ctx.eprintln_err(&format!("tar: {}", e));
                            return 2;
                        }
                    };
                    if verbose {
                        if let Ok(p) = entry.path() {
                            ctx.writeln_out(&p.to_string_lossy().replace('\\', "/"));
                        }
                    }
                    if let Err(e) = entry.unpack_in(&dest) {
                        ctx.eprintln_err(&format!("tar: cannot unpack: {}", e));
                        return 2;
                    }
                }
                return 0;
            }
            Err(e) => {
                ctx.eprintln_err(&format!("tar: {}: {}", archive_name, e));
                return 2;
            }
        }
    }

    ctx.eprintln_err("tar: You must specify one of -c, -x, or -t");
    2
}

fn add_targets<W: std::io::Write>(
    builder: &mut Builder<W>,
    targets: &[String],
    verbose: bool,
    ctx: &mut CommandContext<'_>,
) -> std::io::Result<()> {
    for t in targets {
        let p = ctx.resolve_path(t);
        if p.is_dir() {
            if verbose {
                ctx.writeln_out(t);
            }
            builder.append_dir_all(t.trim_end_matches('/'), &p)?;
        } else {
            if verbose {
                ctx.writeln_out(t);
            }
            let mut f = File::open(&p)?;
            builder.append_file(t, &mut f)?;
        }
    }
    Ok(())
}
