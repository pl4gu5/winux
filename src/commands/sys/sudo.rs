use crate::commands::{has_help_flag, CommandContext};
use crate::path::translate_arg_for_external;

pub fn run(args: &[String], ctx: &mut CommandContext<'_>) -> i32 {
    if has_help_flag(args) {
        ctx.writeln_out("Usage: sudo COMMAND [ARG]...");
        ctx.writeln_out("Run COMMAND with elevated Windows Administrator privileges via UAC.");
        ctx.writeln_out("Note: Elevated processes open in a new console window (stdout is not captured).");
        ctx.writeln_out("      --help  display this help and exit");
        return 0;
    }

    if args.is_empty() {
        ctx.eprintln_err("usage: sudo <command> [args...]");
        return 1;
    }

    let cmd = &args[0];
    let home = ctx.home_linux();
    let cwd_s = ctx.cwd.to_string_lossy().to_string();

    // If running a winux native/builtin command, re-launch winux.exe -c "..." elevated
    let (exe, params) = if crate::commands::is_native(cmd) || crate::builtins::is_builtin(cmd) {
        let self_exe = std::env::current_exe()
            .map(|p| p.to_string_lossy().to_string())
            .unwrap_or_else(|_| "winux.exe".to_string());
        let joined = args
            .iter()
            .map(|a| {
                if a.contains(' ') {
                    format!("\"{}\"", a.replace('"', "\\\""))
                } else {
                    a.clone()
                }
            })
            .collect::<Vec<_>>()
            .join(" ");
        (self_exe, format!("-c \"{}\"", joined.replace('"', "\\\"")))
    } else {
        let translated = args[1..]
            .iter()
            .map(|a| {
                let t = translate_arg_for_external(a, &home);
                if t.contains(' ') {
                    format!("\"{}\"", t)
                } else {
                    t
                }
            })
            .collect::<Vec<_>>()
            .join(" ");
        (cmd.clone(), translated)
    };

    match crate::terminal::run_elevated(&exe, &params, Some(&cwd_s)) {
        Ok(()) => {
            ctx.eprintln_err("sudo: launched elevated process (check UAC window)");
            0
        }
        Err(e) => {
            ctx.eprintln_err(&e);
            1
        }
    }
}
