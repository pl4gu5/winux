use std::fs::File;
use std::io::{Read, Write};

use crate::commands::{has_help_flag, CommandContext};

pub fn run(args: &[String], ctx: &mut CommandContext<'_>) -> i32 {
    if has_help_flag(args) {
        ctx.writeln_out("Usage: curl [OPTIONS...] URL");
        ctx.writeln_out("Transfer data from or to a server (HTTP/HTTPS via pure-Rust client).");
        ctx.writeln_out("  -s, --silent        silent mode");
        ctx.writeln_out("  -i, --include       include response headers in output");
        ctx.writeln_out("  -I, --head          show document info only (HEAD request)");
        ctx.writeln_out("  -L, --location      follow redirects (default)");
        ctx.writeln_out("  -o, --output FILE   write output to FILE instead of stdout");
        ctx.writeln_out("  -X, --request CMD   specify HTTP method (GET, POST, PUT, DELETE, etc.)");
        ctx.writeln_out("  -H, --header LINE   pass custom header to server");
        ctx.writeln_out("  -d, --data DATA     HTTP POST data");
        ctx.writeln_out("      --help          display this help and exit");
        return 0;
    }

    let mut method = "GET".to_string();
    let mut include_headers = false;
    let mut head_only = false;
    let mut output_file: Option<String> = None;
    let mut headers: Vec<(String, String)> = Vec::new();
    let mut data: Option<String> = None;
    let mut url: Option<String> = None;
    let mut i = 0;

    while i < args.len() {
        let a = &args[i];
        match a.as_str() {
            "-s" | "--silent" | "-L" | "--location" | "-S" | "--show-error" | "-f" => {}
            "-i" | "--include" => include_headers = true,
            "-I" | "--head" => {
                head_only = true;
                method = "HEAD".to_string();
            }
            "-o" | "--output" if i + 1 < args.len() => {
                output_file = Some(args[i + 1].clone());
                i += 1;
            }
            "-X" | "--request" if i + 1 < args.len() => {
                method = args[i + 1].to_uppercase();
                i += 1;
            }
            "-H" | "--header" if i + 1 < args.len() => {
                if let Some((k, v)) = args[i + 1].split_once(':') {
                    headers.push((k.trim().to_string(), v.trim().to_string()));
                }
                i += 1;
            }
            "-d" | "--data" if i + 1 < args.len() => {
                data = Some(args[i + 1].clone());
                if method == "GET" {
                    method = "POST".to_string();
                }
                i += 1;
            }
            _ if !a.starts_with('-') => {
                url = Some(a.clone());
            }
            _ => {}
        }
        i += 1;
    }

    let Some(mut target_url) = url else {
        ctx.eprintln_err("curl: try 'curl --help' for more information");
        return 2;
    };
    if !target_url.contains("://") {
        target_url = format!("http://{}", target_url);
    }

    let mut req = ureq::request(&method, &target_url);
    for (k, v) in headers {
        req = req.set(&k, &v);
    }

    let resp_res = if let Some(body) = data {
        req.send_string(&body)
    } else {
        req.call()
    };

    let resp = match resp_res {
        Ok(r) => r,
        Err(ureq::Error::Status(_code, r)) => r,
        Err(e) => {
            ctx.eprintln_err(&format!("curl: {}", e));
            return 7;
        }
    };

    let mut header_text = String::new();
    if include_headers || head_only {
        header_text.push_str(&format!("HTTP/1.1 {} {}\n", resp.status(), resp.status_text()));
        for name in resp.headers_names() {
            if let Some(val) = resp.header(&name) {
                header_text.push_str(&format!("{}: {}\n", name, val));
            }
        }
        header_text.push('\n');
    }

    if let Some(out_name) = output_file {
        let path = ctx.resolve_path(&out_name);
        let mut file = match File::create(&path) {
            Ok(f) => f,
            Err(e) => {
                ctx.eprintln_err(&format!("curl: {}: {}", out_name, e));
                return 23;
            }
        };
        if !header_text.is_empty() {
            let _ = file.write_all(header_text.as_bytes());
        }
        if !head_only {
            let mut reader = resp.into_reader();
            let _ = std::io::copy(&mut reader, &mut file);
        }
        return 0;
    }

    if !header_text.is_empty() {
        ctx.write_out(header_text.as_bytes());
    }
    if !head_only {
        let mut reader = resp.into_reader();
        let mut buf = [0u8; 8192];
        loop {
            if ctx.is_cancelled() {
                return 130;
            }
            match reader.read(&mut buf) {
                Ok(0) => break,
                Ok(n) => {
                    if !ctx.write_out(&buf[..n]) {
                        break;
                    }
                }
                Err(_) => break,
            }
        }
    }
    0
}
