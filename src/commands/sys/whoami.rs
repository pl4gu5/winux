use crate::commands::{has_help_flag, CommandContext};

pub fn run(args: &[String], ctx: &mut CommandContext<'_>) -> i32 {
    if has_help_flag(args) {
        ctx.writeln_out("Usage: whoami");
        ctx.writeln_out("Print the user name associated with the current effective user ID.");
        ctx.writeln_out("      --help  display this help and exit");
        return 0;
    }
    let user = crate::env::get_env(&ctx.env, "USER")
        .or_else(|| crate::env::get_env(&ctx.env, "USERNAME"))
        .unwrap_or("user")
        .to_string();
    ctx.writeln_out(&user);
    0
}
