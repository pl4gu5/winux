use std::io::Write;

pub fn run_echo(args: &[String], stdout: &mut dyn Write) -> i32 {
    let mut newline = true;
    let mut interpret_escapes = false;
    let mut idx = 0;

    while idx < args.len() {
        let a = &args[idx];
        if a == "--help" && idx == 0 {
            let _ = writeln!(stdout, "Usage: echo [-neE] [arg ...]\nWrite arguments to standard output.");
            return 0;
        }
        if a.starts_with('-') && a.len() > 1 && a[1..].chars().all(|c| matches!(c, 'n' | 'e' | 'E')) {
            for c in a[1..].chars() {
                match c {
                    'n' => newline = false,
                    'e' => interpret_escapes = true,
                    'E' => interpret_escapes = false,
                    _ => {}
                }
            }
            idx += 1;
        } else {
            break;
        }
    }

    let mut out = String::new();
    let mut stop = false;
    for (i, arg) in args[idx..].iter().enumerate() {
        if i > 0 {
            out.push(' ');
        }
        if interpret_escapes {
            let (expanded, c_stop) = unescape(arg);
            out.push_str(&expanded);
            if c_stop {
                stop = true;
                break;
            }
        } else {
            out.push_str(arg);
        }
    }

    if newline && !stop {
        out.push('\n');
    }
    let _ = stdout.write_all(out.as_bytes());
    let _ = stdout.flush();
    0
}

fn unescape(s: &str) -> (String, bool) {
    let mut out = String::new();
    let mut chars = s.chars().peekable();
    while let Some(c) = chars.next() {
        if c == '\\' {
            match chars.next() {
                Some('n') => out.push('\n'),
                Some('r') => out.push('\r'),
                Some('t') => out.push('\t'),
                Some('\\') => out.push('\\'),
                Some('a') => out.push('\x07'),
                Some('b') => out.push('\x08'),
                Some('e') => out.push('\x1b'),
                Some('f') => out.push('\x0c'),
                Some('v') => out.push('\x0b'),
                Some('c') => return (out, true),
                Some('0') => {
                    let mut oct = String::new();
                    for _ in 0..3 {
                        if let Some(&d) = chars.peek() {
                            if ('0'..='7').contains(&d) {
                                oct.push(d);
                                chars.next();
                            } else {
                                break;
                            }
                        }
                    }
                    if let Ok(v) = u8::from_str_radix(&oct, 8) {
                        out.push(v as char);
                    } else {
                        out.push('\0');
                    }
                }
                Some('x') => {
                    let mut hex = String::new();
                    for _ in 0..2 {
                        if let Some(&d) = chars.peek() {
                            if d.is_ascii_hexdigit() {
                                hex.push(d);
                                chars.next();
                            } else {
                                break;
                            }
                        }
                    }
                    if let Ok(v) = u8::from_str_radix(&hex, 16) {
                        out.push(v as char);
                    } else {
                        out.push_str("\\x");
                    }
                }
                Some(other) => {
                    out.push('\\');
                    out.push(other);
                }
                None => out.push('\\'),
            }
        } else {
            out.push(c);
        }
    }
    (out, false)
}
