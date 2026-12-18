use crate::commands::{has_help_flag, CommandContext};

pub fn run(args: &[String], ctx: &mut CommandContext<'_>) -> i32 {
    if has_help_flag(args) || (args.is_empty() && ctx.is_bare_interactive_stdin()) {
        ctx.writeln_out("Usage: tr [OPTION]... SET1 [SET2]");
        ctx.writeln_out("Translate, squeeze, and/or delete characters from standard input.");
        ctx.writeln_out("  -d, --delete          delete characters in SET1, do not translate");
        ctx.writeln_out("  -s, --squeeze-repeats replace repeated characters with a single occurrence");
        ctx.writeln_out("  -c, --complement      use the complement of SET1");
        ctx.writeln_out("      --help            display this help and exit");
        return 0;
    }

    let mut delete = false;
    let mut squeeze = false;
    let mut complement = false;
    let mut sets = Vec::new();

    for arg in args {
        match arg.as_str() {
            "--delete" => delete = true,
            "--squeeze-repeats" => squeeze = true,
            "--complement" => complement = true,
            _ if arg.starts_with('-') && arg.len() > 1 => {
                for ch in arg[1..].chars() {
                    match ch {
                        'd' => delete = true,
                        's' => squeeze = true,
                        'c' | 'C' => complement = true,
                        _ => {
                            ctx.eprintln_err(&format!("tr: invalid option -- '{}'", ch));
                            return 1;
                        }
                    }
                }
            }
            _ => sets.push(arg.clone()),
        }
    }

    if sets.is_empty() {
        ctx.eprintln_err("tr: missing operand");
        return 1;
    }

    let set1 = expand_set(&sets[0]);
    let set2 = sets.get(1).map(|s| expand_set(s)).unwrap_or_default();

    let mut input = String::new();
    let _ = ctx.stdin.read_to_string(&mut input);

    let mut out = String::with_capacity(input.len());
    let mut prev: Option<char> = None;

    for ch in input.chars() {
        let in_set1 = set1.contains(&ch);
        let matches = if complement { !in_set1 } else { in_set1 };

        if delete && matches {
            continue;
        }

        let mapped = if !delete && !set2.is_empty() && matches {
            if let Some(pos) = set1.iter().position(|&c| c == ch) {
                set2[pos.min(set2.len() - 1)]
            } else {
                *set2.last().unwrap_or(&ch)
            }
        } else {
            ch
        };

        if squeeze && prev == Some(mapped) {
            let sq_set = if !delete && !set2.is_empty() { &set2 } else { &set1 };
            if sq_set.contains(&mapped) {
                continue;
            }
        }
        out.push(mapped);
        prev = Some(mapped);
    }

    ctx.write_out(out.as_bytes());
    0
}

fn expand_set(s: &str) -> Vec<char> {
    let mut out = Vec::new();
    let chars: Vec<char> = s.chars().collect();
    let mut i = 0;
    while i < chars.len() {
        if chars[i] == '[' && i + 2 < chars.len() && chars[i + 1] == ':' {
            if let Some(end) = s[i..].find(":]") {
                let class = &s[i + 2..i + end];
                match class {
                    "upper" => out.extend('A'..='Z'),
                    "lower" => out.extend('a'..='z'),
                    "digit" => out.extend('0'..='9'),
                    "alpha" => {
                        out.extend('A'..='Z');
                        out.extend('a'..='z');
                    }
                    "alnum" => {
                        out.extend('A'..='Z');
                        out.extend('a'..='z');
                        out.extend('0'..='9');
                    }
                    "space" => out.extend([' ', '\t', '\r', '\n', '\x0b', '\x0c']),
                    "blank" => out.extend([' ', '\t']),
                    _ => {}
                }
                i += end + 2;
                continue;
            }
        }
        if chars[i] == '\\' && i + 1 < chars.len() {
            let esc = match chars[i + 1] {
                'n' => '\n',
                'r' => '\r',
                't' => '\t',
                '\\' => '\\',
                other => other,
            };
            out.push(esc);
            i += 2;
            continue;
        }
        if i + 2 < chars.len() && chars[i + 1] == '-' {
            let start = chars[i] as u32;
            let end = chars[i + 2] as u32;
            if start <= end {
                for cp in start..=end {
                    if let Some(c) = char::from_u32(cp) {
                        out.push(c);
                    }
                }
                i += 3;
                continue;
            }
        }
        out.push(chars[i]);
        i += 1;
    }
    out
}
