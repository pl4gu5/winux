use crate::commands::{has_help_flag, CommandContext};
use crate::exec::dispatch::{find_on_path, spawn_interactive_process};

pub fn run_nano(args: &[String], ctx: &mut CommandContext<'_>) -> i32 {
    run_editor("nano", args, ctx)
}

pub fn run_vim(args: &[String], ctx: &mut CommandContext<'_>) -> i32 {
    run_editor("vim", args, ctx)
}

fn run_editor(preferred: &str, args: &[String], ctx: &mut CommandContext<'_>) -> i32 {
    if has_help_flag(args) {
        ctx.writeln_out(&format!("Usage: {} [FILE]...", preferred));
        ctx.writeln_out("Opens the requested editor if installed on PATH, otherwise falls back to Notepad.");
        ctx.writeln_out("      --help  display this help and exit");
        return 0;
    }

    let home = ctx.home_linux();
    let win_args: Vec<String> = args
        .iter()
        .map(|a| {
            if a.starts_with('-') {
                a.clone()
            } else {
                ctx.resolve_path(a).to_string_lossy().to_string()
            }
        })
        .collect();

    let candidates: &[&str] = if preferred == "vim" {
        &["vim", "nvim", "vi", "nano", "code", "notepad.exe"]
    } else {
        &["nano", "vim", "nvim", "code", "notepad.exe"]
    };

    for &cand in candidates {
        if let Some(exe) = find_on_path(cand, &ctx.env, &ctx.cwd, &home) {
            if cand != preferred {
                ctx.eprintln_err(&format!(
                    "{}: not found on PATH; launching '{}' instead",
                    preferred, cand
                ));
            }
            return match spawn_interactive_process(&exe, &win_args, &ctx.cwd, &ctx.env) {
                Ok(code) => code,
                Err(e) => {
                    ctx.eprintln_err(&format!("{}: failed to launch '{}': {}", preferred, cand, e));
                    1
                }
            };
        }
    }

    ctx.eprintln_err(&format!("{}: no editor found on PATH", preferred));
    127
}
