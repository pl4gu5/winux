use std::io::Cursor;

use crate::commands::{has_help_flag, CommandContext};
use crate::exec::dispatch::run_non_builtin;

pub fn run(args: &[String], ctx: &mut CommandContext<'_>) -> i32 {
    if has_help_flag(args) || (args.is_empty() && ctx.is_bare_interactive_stdin()) {
        ctx.writeln_out("Usage: xargs [OPTION]... [COMMAND [INITIAL-ARGS]]");
        ctx.writeln_out("Build and execute command lines from standard input.");
        ctx.writeln_out("  -n MAX   use at most MAX arguments per command line");
        ctx.writeln_out("  -I REP   replace occurrences of REP with input line");
        ctx.writeln_out("  -0       items are separated by a null, not whitespace");
        ctx.writeln_out("  -r       do not run command if input is empty");
        ctx.writeln_out("      --help  display this help and exit");
        return 0;
    }

    let mut max_args: Option<usize> = None;
    let mut replace_str: Option<String> = None;
    let mut null_sep = false;
    let mut no_run_empty = false;
    let mut cmd_parts = Vec::new();
    let mut i = 0;

    while i < args.len() {
        let a = &args[i];
        if !cmd_parts.is_empty() {
            cmd_parts.push(a.clone());
            i += 1;
            continue;
        }
        if a == "-n" && i + 1 < args.len() {
            max_args = args[i + 1].parse().ok();
            i += 2;
        } else if a == "-I" && i + 1 < args.len() {
            replace_str = Some(args[i + 1].clone());
            i += 2;
        } else if a == "-0" {
            null_sep = true;
            i += 1;
        } else if a == "-r" {
            no_run_empty = true;
            i += 1;
        } else {
            cmd_parts.push(a.clone());
            i += 1;
        }
    }

    if cmd_parts.is_empty() {
        cmd_parts.push("echo".to_string());
    }

    let mut input = String::new();
    let _ = ctx.stdin.read_to_string(&mut input);

    let items: Vec<String> = if null_sep {
        input
            .split('\0')
            .filter(|s| !s.is_empty())
            .map(|s| s.to_string())
            .collect()
    } else if replace_str.is_some() {
        input
            .lines()
            .filter(|s| !s.is_empty())
            .map(|s| s.to_string())
            .collect()
    } else {
        input
            .split_whitespace()
            .map(|s| s.to_string())
            .collect()
    };

    if items.is_empty() && no_run_empty {
        return 0;
    }

    let cmd = &cmd_parts[0];
    let base_args = &cmd_parts[1..];
    let mut rc = 0;

    if let Some(ref rep) = replace_str {
        for item in &items {
            let final_args: Vec<String> = base_args.iter().map(|a| a.replace(rep, item)).collect();
            let code = invoke(cmd, &final_args, ctx);
            if code != 0 {
                rc = code;
            }
        }
    } else if let Some(n) = max_args {
        for chunk in items.chunks(n.max(1)) {
            let mut final_args = base_args.to_vec();
            final_args.extend_from_slice(chunk);
            let code = invoke(cmd, &final_args, ctx);
            if code != 0 {
                rc = code;
            }
        }
    } else {
        let mut final_args = base_args.to_vec();
        final_args.extend(items);
        rc = invoke(cmd, &final_args, ctx);
    }
    rc
}

fn invoke(cmd: &str, args: &[String], ctx: &mut CommandContext<'_>) -> i32 {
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
    run_non_builtin(cmd, args, &mut sub_ctx)
}
