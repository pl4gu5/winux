use regex::{Regex, RegexBuilder};
use std::fs::{self, File};
use std::io::{BufRead, BufReader};

use crate::commands::{format_io_err, has_help_flag, CommandContext};

enum SedCmd {
    Subst {
        addr_line: Option<usize>,
        regex: Regex,
        replacement: String,
        global: bool,
        print: bool,
    },
    Delete {
        addr_line: Option<usize>,
        regex: Option<Regex>,
    },
    Print {
        addr_line: Option<usize>,
        regex: Option<Regex>,
    },
}

pub fn run(args: &[String], ctx: &mut CommandContext<'_>) -> i32 {
    if has_help_flag(args) {
        ctx.writeln_out("Usage: sed [OPTION]... {script} [input-file]...");
        ctx.writeln_out("Stream editor for filtering and transforming text (basic subset).");
        ctx.writeln_out("  -n, --quiet       suppress automatic printing of pattern space");
        ctx.writeln_out("  -i, --in-place    edit files in place");
        ctx.writeln_out("  -e SCRIPT         add the script to commands to be executed");
        ctx.writeln_out("  -E, -r            use extended regular expressions (default)");
        ctx.writeln_out("      --help        display this help and exit");
        ctx.writeln_out("Supported commands: s/pat/rep/[gip], /pat/d, /pat/p, Nd, Np, N,Ms/...");
        return 0;
    }

    let mut quiet = false;
    let mut in_place = false;
    let mut scripts = Vec::new();
    let mut files = Vec::new();
    let mut i = 0;

    while i < args.len() {
        let a = &args[i];
        if a == "-n" || a == "--quiet" || a == "--silent" {
            quiet = true;
        } else if a == "-i" || a == "--in-place" || a.starts_with("-i") {
            in_place = true;
        } else if a == "-E" || a == "-r" {
            // regex crate always supports extended syntax
        } else if a == "-e" && i + 1 < args.len() {
            scripts.push(args[i + 1].clone());
            i += 1;
        } else if scripts.is_empty() && !a.starts_with('-') {
            scripts.push(a.clone());
        } else {
            files.push(a.clone());
        }
        i += 1;
    }

    if scripts.is_empty() {
        ctx.eprintln_err("sed: no script specified");
        return 1;
    }

    let mut cmds = Vec::new();
    for s in &scripts {
        for part in s.split(';') {
            let p = part.trim();
            if p.is_empty() {
                continue;
            }
            match parse_sed_cmd(p) {
                Ok(c) => cmds.push(c),
                Err(e) => {
                    ctx.eprintln_err(&format!("sed: {}", e));
                    return 1;
                }
            }
        }
    }

    if files.is_empty() {
        let lines: Vec<String> = BufReader::new(&mut *ctx.stdin).lines().flatten().collect();
        let out = apply_sed(&lines, &cmds, quiet);
        for l in out {
            if !ctx.writeln_out(&l) {
                break;
            }
        }
        return 0;
    }

    let mut rc = 0;
    for f in &files {
        let path = ctx.resolve_path(f);
        let file = match File::open(&path) {
            Ok(fl) => fl,
            Err(e) => {
                ctx.eprintln_err(&format!("sed: can't read {}: {}", f, format_io_err(&e)));
                rc = 2;
                continue;
            }
        };
        let lines: Vec<String> = BufReader::new(file).lines().flatten().collect();
        let out = apply_sed(&lines, &cmds, quiet);
        if in_place {
            let joined = if out.is_empty() {
                String::new()
            } else {
                format!("{}\n", out.join("\n"))
            };
            if let Err(e) = fs::write(&path, joined) {
                ctx.eprintln_err(&format!("sed: can't write {}: {}", f, format_io_err(&e)));
                rc = 2;
            }
        } else {
            for l in out {
                if !ctx.writeln_out(&l) {
                    return 0;
                }
            }
        }
    }
    rc
}

fn parse_sed_cmd(s: &str) -> Result<SedCmd, String> {
    // Optional leading line number address
    let digits_end = s.find(|c: char| !c.is_ascii_digit()).unwrap_or(s.len());
    let (addr_line, rest) = if digits_end > 0 {
        (s[..digits_end].parse::<usize>().ok(), &s[digits_end..])
    } else {
        (None, s)
    };

    if rest == "d" {
        return Ok(SedCmd::Delete {
            addr_line,
            regex: None,
        });
    }
    if rest == "p" {
        return Ok(SedCmd::Print {
            addr_line,
            regex: None,
        });
    }

    // s<delim>pat<delim>rep<delim>flags
    if let Some(after_s) = rest.strip_prefix('s') {
        let mut chars = after_s.chars();
        let delim = chars.next().ok_or("unterminated `s' command")?;
        let parts = split_unescaped(&after_s[delim.len_utf8()..], delim);
        if parts.len() < 2 {
            return Err("unterminated `s' command".to_string());
        }
        let pat = &parts[0];
        let rep = &parts[1];
        let flags = parts.get(2).map(|s| s.as_str()).unwrap_or("");
        let global = flags.contains('g');
        let icase = flags.contains('i') || flags.contains('I');
        let print = flags.contains('p');
        let regex = RegexBuilder::new(pat)
            .case_insensitive(icase)
            .build()
            .map_err(|e| format!("invalid regex '{}': {}", pat, e))?;
        return Ok(SedCmd::Subst {
            addr_line,
            regex,
            replacement: rep.replace("&", "$0"),
            global,
            print,
        });
    }

    // /pattern/d or /pattern/p
    if let Some(after_slash) = rest.strip_prefix('/') {
        let parts = split_unescaped(after_slash, '/');
        if parts.len() >= 2 {
            let pat = &parts[0];
            let action = parts[1].trim();
            let regex = Regex::new(pat).map_err(|e| format!("invalid regex '{}': {}", pat, e))?;
            if action == "d" {
                return Ok(SedCmd::Delete {
                    addr_line: None,
                    regex: Some(regex),
                });
            }
            if action == "p" {
                return Ok(SedCmd::Print {
                    addr_line: None,
                    regex: Some(regex),
                });
            }
        }
    }

    Err(format!("unsupported command: '{}'", s))
}

fn split_unescaped(s: &str, delim: char) -> Vec<String> {
    let mut parts = Vec::new();
    let mut cur = String::new();
    let mut chars = s.chars();
    while let Some(c) = chars.next() {
        if c == '\\' {
            if let Some(n) = chars.next() {
                if n == delim {
                    cur.push(n);
                } else {
                    cur.push('\\');
                    cur.push(n);
                }
            } else {
                cur.push('\\');
            }
        } else if c == delim {
            parts.push(cur);
            cur = String::new();
        } else {
            cur.push(c);
        }
    }
    parts.push(cur);
    parts
}

fn apply_sed(lines: &[String], cmds: &[SedCmd], quiet: bool) -> Vec<String> {
    let mut out = Vec::new();
    for (idx, line) in lines.iter().enumerate() {
        let line_no = idx + 1;
        let mut space = line.clone();
        let mut deleted = false;

        for cmd in cmds {
            match cmd {
                SedCmd::Subst {
                    addr_line,
                    regex,
                    replacement,
                    global,
                    print,
                } => {
                    if addr_line.map_or(true, |n| n == line_no) && regex.is_match(&space) {
                        space = if *global {
                            regex.replace_all(&space, replacement.as_str()).to_string()
                        } else {
                            regex.replace(&space, replacement.as_str()).to_string()
                        };
                        if *print {
                            out.push(space.clone());
                        }
                    }
                }
                SedCmd::Delete { addr_line, regex } => {
                    let hit = addr_line.map_or(true, |n| n == line_no)
                        && regex.as_ref().map_or(true, |r| r.is_match(&space));
                    if hit {
                        deleted = true;
                        break;
                    }
                }
                SedCmd::Print { addr_line, regex } => {
                    let hit = addr_line.map_or(true, |n| n == line_no)
                        && regex.as_ref().map_or(true, |r| r.is_match(&space));
                    if hit {
                        out.push(space.clone());
                    }
                }
            }
        }

        if !deleted && !quiet {
            out.push(space);
        }
    }
    out
}
