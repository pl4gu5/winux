use std::time::Duration;

use crate::commands::{has_help_flag, CommandContext};

pub fn run(args: &[String], ctx: &mut CommandContext<'_>) -> i32 {
    if has_help_flag(args) {
        ctx.writeln_out("Usage: sleep NUMBER[SUFFIX]...");
        ctx.writeln_out("Pause for NUMBER seconds. SUFFIX may be 's' (default), 'm', 'h', or 'd'.");
        ctx.writeln_out("      --help  display this help and exit");
        return 0;
    }
    if args.is_empty() {
        ctx.eprintln_err("sleep: missing operand");
        return 1;
    }

    let mut total_secs = 0.0f64;
    for a in args {
        let (num_s, mult) = if let Some(s) = a.strip_suffix('s') {
            (s, 1.0)
        } else if let Some(s) = a.strip_suffix('m') {
            (s, 60.0)
        } else if let Some(s) = a.strip_suffix('h') {
            (s, 3600.0)
        } else if let Some(s) = a.strip_suffix('d') {
            (s, 86400.0)
        } else {
            (a.as_str(), 1.0)
        };
        match num_s.parse::<f64>() {
            Ok(v) if v >= 0.0 => total_secs += v * mult,
            _ => {
                ctx.eprintln_err(&format!("sleep: invalid time interval '{}'", a));
                return 1;
            }
        }
    }

    let mut remaining = Duration::from_secs_f64(total_secs);
    let step = Duration::from_millis(50);
    while !remaining.is_zero() {
        if ctx.is_cancelled() {
            return 130;
        }
        let d = remaining.min(step);
        std::thread::sleep(d);
        remaining = remaining.saturating_sub(d);
    }
    0
}
