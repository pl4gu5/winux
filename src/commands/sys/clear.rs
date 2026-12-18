use crate::commands::{has_help_flag, CommandContext};

pub fn run(args: &[String], ctx: &mut CommandContext<'_>) -> i32 {
    if has_help_flag(args) {
        ctx.writeln_out("Usage: clear");
        ctx.writeln_out("Clear the terminal screen.");
        ctx.writeln_out("      --help  display this help and exit");
        return 0;
    }
    // ANSI escape: clear entire screen + scrollback and move cursor home
    ctx.write_out(b"\x1b[2J\x1b[3J\x1b[H");
    0
}
