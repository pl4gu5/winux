use crate::commands::{has_help_flag, CommandContext};

pub fn run(args: &[String], ctx: &mut CommandContext<'_>) -> i32 {
    if has_help_flag(args) {
        ctx.writeln_out("Usage: dirname NAME...");
        ctx.writeln_out("Output each NAME with its last non-slash component and trailing slashes removed.");
        ctx.writeln_out("      --help  display this help and exit");
        return 0;
    }
    if args.is_empty() {
        ctx.eprintln_err("dirname: missing operand");
        return 1;
    }
    for name in args {
        let norm = name.replace('\\', "/");
        let trimmed = norm.trim_end_matches('/');
        if trimmed.is_empty() {
            ctx.writeln_out("/");
        } else if let Some(pos) = trimmed.rfind('/') {
            let parent = trimmed[..pos].trim_end_matches('/');
            if parent.is_empty() {
                ctx.writeln_out("/");
            } else {
                ctx.writeln_out(parent);
            }
        } else {
            ctx.writeln_out(".");
        }
    }
    0
}
