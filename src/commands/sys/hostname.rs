use crate::commands::{has_help_flag, CommandContext};

pub fn run(args: &[String], ctx: &mut CommandContext<'_>) -> i32 {
    if has_help_flag(args) {
        ctx.writeln_out("Usage: hostname");
        ctx.writeln_out("Show the system's host name.");
        ctx.writeln_out("      --help  display this help and exit");
        return 0;
    }
    let host = crate::env::get_env(&ctx.env, "HOSTNAME")
        .or_else(|| crate::env::get_env(&ctx.env, "COMPUTERNAME"))
        .unwrap_or("windows")
        .to_string();
    ctx.writeln_out(&host);
    0
}
