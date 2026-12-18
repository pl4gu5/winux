use std::fs::File;

use crate::commands::{has_help_flag, CommandContext};

pub fn run(args: &[String], ctx: &mut CommandContext<'_>) -> i32 {
    if has_help_flag(args) {
        ctx.writeln_out("Usage: wget [OPTION]... [URL]...");
        ctx.writeln_out("Non-interactive network downloader (basic HTTP/HTTPS support).");
        ctx.writeln_out("  -O FILE  write documents to FILE ('-' for stdout)");
        ctx.writeln_out("  -q       quiet mode");
        ctx.writeln_out("      --help  display this help and exit");
        return 0;
    }

    let mut output_file: Option<String> = None;
    let mut quiet = false;
    let mut urls = Vec::new();
    let mut i = 0;
    while i < args.len() {
        match args[i].as_str() {
            "-O" if i + 1 < args.len() => {
                output_file = Some(args[i + 1].clone());
                i += 1;
            }
            "-q" | "--quiet" => quiet = true,
            u if !u.starts_with('-') => urls.push(u.to_string()),
            _ => {}
        }
        i += 1;
    }

    if urls.is_empty() {
        ctx.eprintln_err("wget: missing URL");
        return 1;
    }

    let mut rc = 0;
    for raw_url in urls {
        let url = if raw_url.contains("://") {
            raw_url.clone()
        } else {
            format!("http://{}", raw_url)
        };
        let default_name = url
            .rsplit('/')
            .next()
            .filter(|s| !s.is_empty())
            .unwrap_or("index.html")
            .split('?')
            .next()
            .unwrap_or("index.html")
            .to_string();

        if !quiet {
            ctx.eprintln_err(&format!("Downloading {} ...", url));
        }
        match ureq::get(&url).call() {
            Ok(resp) => {
                let target = output_file.as_deref().unwrap_or(&default_name);
                if target == "-" {
                    let mut reader = resp.into_reader();
                    let _ = std::io::copy(&mut reader, ctx.stdout);
                } else {
                    let path = ctx.resolve_path(target);
                    match File::create(&path) {
                        Ok(mut f) => {
                            let mut reader = resp.into_reader();
                            match std::io::copy(&mut reader, &mut f) {
                                Ok(n) => {
                                    if !quiet {
                                        ctx.eprintln_err(&format!("Saved '{}' ({} bytes)", target, n));
                                    }
                                }
                                Err(e) => {
                                    ctx.eprintln_err(&format!("wget: write error: {}", e));
                                    rc = 1;
                                }
                            }
                        }
                        Err(e) => {
                            ctx.eprintln_err(&format!("wget: {}: {}", target, e));
                            rc = 1;
                        }
                    }
                }
            }
            Err(e) => {
                ctx.eprintln_err(&format!("wget: failed: {}", e));
                rc = 1;
            }
        }
    }
    rc
}
