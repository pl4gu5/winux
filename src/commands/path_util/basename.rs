use crate::commands::{has_help_flag, CommandContext};

pub fn run(args: &[String], ctx: &mut CommandContext<'_>) -> i32 {
    if has_help_flag(args) {
        ctx.writeln_out("Usage: basename NAME [SUFFIX]");
        ctx.writeln_out("Print NAME with any leading directory components removed.");
        ctx.writeln_out("If specified, also remove a trailing SUFFIX.");
        ctx.writeln_out("      --help  display this help and exit");
        return 0;
    }
    let Some(name) = args.first() else {
        ctx.eprintln_err("basename: missing operand");
        return 1;
    };
    let suffix = args.get(1).map(|s| s.as_str()).unwrap_or("");
    let norm = name.replace('\\', "/");
    let trimmed = norm.trim_end_matches('/');
    let base = if trimmed.is_empty() {
        "/"
    } else {
        trimmed.rsplit('/').next().unwrap_or(trimmed)
    };
    let out = if !suffix.is_empty() && base != suffix && base.ends_with(suffix) {
        &base[..base.len() - suffix.len()]
    } else {
        base
    };
    ctx.writeln_out(out);
    0
}
