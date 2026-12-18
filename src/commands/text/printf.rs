use crate::commands::{has_help_flag, CommandContext};

pub fn run(args: &[String], ctx: &mut CommandContext<'_>) -> i32 {
    if has_help_flag(args) || args.is_empty() {
        ctx.writeln_out("Usage: printf FORMAT [ARGUMENT]...");
        ctx.writeln_out("Print ARGUMENT(s) according to FORMAT.");
        ctx.writeln_out("Supported specifiers: %s %d %i %u %x %X %o %f %c %% (with width/precision)");
        ctx.writeln_out("Supported escapes:    \\n \\r \\t \\\\ \\a \\b \\e \\f \\v \\xNN \\0NNN");
        ctx.writeln_out("      --help  display this help and exit");
        return if args.is_empty() { 1 } else { 0 };
    }

    let format = &args[0];
    let mut arg_idx = 1usize;
    let mut output = String::new();

    loop {
        let start_idx = arg_idx;
        let consumed_any = format_once(format, args, &mut arg_idx, &mut output);
        if !consumed_any || arg_idx >= args.len() || arg_idx == start_idx {
            break;
        }
    }

    ctx.write_out(output.as_bytes());
    0
}

fn format_once(fmt: &str, args: &[String], idx: &mut usize, out: &mut String) -> bool {
    let chars: Vec<char> = fmt.chars().collect();
    let mut i = 0;
    let mut used_spec = false;

    while i < chars.len() {
        let c = chars[i];
        if c == '\\' {
            i += 1;
            if i >= chars.len() {
                out.push('\\');
                break;
            }
            match chars[i] {
                'n' => out.push('\n'),
                'r' => out.push('\r'),
                't' => out.push('\t'),
                '\\' => out.push('\\'),
                'a' => out.push('\x07'),
                'b' => out.push('\x08'),
                'e' => out.push('\x1b'),
                'f' => out.push('\x0c'),
                'v' => out.push('\x0b'),
                'x' => {
                    let mut hex = String::new();
                    for _ in 0..2 {
                        if i + 1 < chars.len() && chars[i + 1].is_ascii_hexdigit() {
                            i += 1;
                            hex.push(chars[i]);
                        }
                    }
                    if let Ok(v) = u8::from_str_radix(&hex, 16) {
                        out.push(v as char);
                    }
                }
                '0'..='7' => {
                    let mut oct = String::new();
                    oct.push(chars[i]);
                    for _ in 0..2 {
                        if i + 1 < chars.len() && ('0'..='7').contains(&chars[i + 1]) {
                            i += 1;
                            oct.push(chars[i]);
                        }
                    }
                    if let Ok(v) = u8::from_str_radix(&oct, 8) {
                        out.push(v as char);
                    }
                }
                other => {
                    out.push('\\');
                    out.push(other);
                }
            }
            i += 1;
            continue;
        }

        if c == '%' {
            i += 1;
            if i >= chars.len() {
                out.push('%');
                break;
            }
            if chars[i] == '%' {
                out.push('%');
                i += 1;
                continue;
            }

            let mut left_align = false;
            let mut zero_pad = false;
            while i < chars.len() && (chars[i] == '-' || chars[i] == '0' || chars[i] == '+' || chars[i] == ' ') {
                if chars[i] == '-' {
                    left_align = true;
                } else if chars[i] == '0' {
                    zero_pad = true;
                }
                i += 1;
            }

            let mut width_s = String::new();
            while i < chars.len() && chars[i].is_ascii_digit() {
                width_s.push(chars[i]);
                i += 1;
            }
            let width: Option<usize> = width_s.parse().ok();

            let mut prec: Option<usize> = None;
            if i < chars.len() && chars[i] == '.' {
                i += 1;
                let mut prec_s = String::new();
                while i < chars.len() && chars[i].is_ascii_digit() {
                    prec_s.push(chars[i]);
                    i += 1;
                }
                prec = Some(prec_s.parse().unwrap_or(0));
            }

            if i >= chars.len() {
                break;
            }
            let spec = chars[i];
            i += 1;
            used_spec = true;

            let raw_arg = args.get(*idx).map(|s| s.as_str()).unwrap_or("");
            *idx += 1;

            let formatted = match spec {
                's' => {
                    let s = if let Some(p) = prec {
                        raw_arg.chars().take(p).collect::<String>()
                    } else {
                        raw_arg.to_string()
                    };
                    pad_str(&s, width, left_align, ' ')
                }
                'c' => {
                    let ch = raw_arg.chars().next().unwrap_or('\0').to_string();
                    pad_str(&ch, width, left_align, ' ')
                }
                'd' | 'i' => {
                    let v = raw_arg.trim().parse::<i64>().unwrap_or(0);
                    pad_str(&v.to_string(), width, left_align, if zero_pad { '0' } else { ' ' })
                }
                'u' => {
                    let v = raw_arg.trim().parse::<u64>().unwrap_or(0);
                    pad_str(&v.to_string(), width, left_align, if zero_pad { '0' } else { ' ' })
                }
                'x' => {
                    let v = raw_arg.trim().parse::<u64>().unwrap_or(0);
                    pad_str(&format!("{:x}", v), width, left_align, if zero_pad { '0' } else { ' ' })
                }
                'X' => {
                    let v = raw_arg.trim().parse::<u64>().unwrap_or(0);
                    pad_str(&format!("{:X}", v), width, left_align, if zero_pad { '0' } else { ' ' })
                }
                'o' => {
                    let v = raw_arg.trim().parse::<u64>().unwrap_or(0);
                    pad_str(&format!("{:o}", v), width, left_align, if zero_pad { '0' } else { ' ' })
                }
                'f' | 'F' => {
                    let v = raw_arg.trim().parse::<f64>().unwrap_or(0.0);
                    let p = prec.unwrap_or(6);
                    pad_str(&format!("{:.*}", p, v), width, left_align, if zero_pad { '0' } else { ' ' })
                }
                other => format!("%{}", other),
            };
            out.push_str(&formatted);
            continue;
        }

        out.push(c);
        i += 1;
    }

    used_spec
}

fn pad_str(s: &str, width: Option<usize>, left: bool, fill: char) -> String {
    let Some(w) = width else {
        return s.to_string();
    };
    let len = s.chars().count();
    if len >= w {
        return s.to_string();
    }
    let pad: String = std::iter::repeat(fill).take(w - len).collect();
    if left {
        format!("{}{}", s, pad)
    } else {
        format!("{}{}", pad, s)
    }
}
