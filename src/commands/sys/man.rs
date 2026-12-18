use std::io::Cursor;

use crate::builtins::BUILTIN_NAMES;
use crate::commands::{all_native_names, has_help_flag, CommandContext};
use crate::exec::dispatch::run_non_builtin;

pub fn run(args: &[String], ctx: &mut CommandContext<'_>) -> i32 {
    if has_help_flag(args) || args.is_empty() {
        ctx.writeln_out("winux — LinuxShell for Windows");
        ctx.writeln_out("Usage: man COMMAND   (or: help [COMMAND])");
        ctx.writeln_out("");
        ctx.writeln_out("Built-in commands:");
        ctx.writeln_out(&format!("  {}", BUILTIN_NAMES.join(", ")));
        ctx.writeln_out("");
        ctx.writeln_out("Native Linux commands:");
        ctx.writeln_out(&format!("  {}", all_native_names().join(", ")));
        ctx.writeln_out("");
        let mapped: Vec<String> = ctx.mappings.commands.keys().cloned().collect();
        ctx.writeln_out("Mapped Windows commands (config/mappings.toml):");
        ctx.writeln_out(&format!("  {}", mapped.join(", ")));
        ctx.writeln_out("");
        ctx.writeln_out("Run `<command> --help` for detailed flags and usage.");
        return 0;
    }

    let topic = &args[0];
    let help_arg = vec!["--help".to_string()];
    let mut empty_in = Cursor::new(Vec::<u8>::new());
    let mut sub_ctx = CommandContext {
        stdin: &mut empty_in,
        stdout: ctx.stdout,
        stderr: ctx.stderr,
        cwd: ctx.cwd.clone(),
        env: ctx.env.clone(),
        cancel: ctx.cancel.clone(),
        color: ctx.color,
        stdout_is_tty: ctx.stdout_is_tty,
        stdin_is_tty: false,
        has_piped_stdin: false,
        direct_console: false,
        mappings: ctx.mappings.clone(),
    };
    let rc = run_non_builtin(topic, &help_arg, &mut sub_ctx);
    if rc == 127 {
        ctx.eprintln_err(&format!("No manual entry for {}", topic));
        return 16;
    }
    rc
}
