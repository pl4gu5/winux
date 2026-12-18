use chrono::{Local, Utc};

use crate::commands::{has_help_flag, CommandContext};

pub fn run(args: &[String], ctx: &mut CommandContext<'_>) -> i32 {
    if has_help_flag(args) {
        ctx.writeln_out("Usage: date [OPTION]... [+FORMAT]");
        ctx.writeln_out("Display the current time in the given FORMAT.");
        ctx.writeln_out("  -u, --utc  print Coordinated Universal Time (UTC)");
        ctx.writeln_out("      --help display this help and exit");
        return 0;
    }

    let utc = args.iter().any(|a| a == "-u" || a == "--utc");
    let fmt = args
        .iter()
        .find_map(|a| a.strip_prefix('+'))
        .unwrap_or("%a %b %e %H:%M:%S %Z %Y");

    let out = if utc {
        let now = Utc::now();
        now.format(fmt).to_string()
    } else {
        let now = Local::now();
        now.format(fmt).to_string()
    };
    ctx.writeln_out(&out);
    0
}
