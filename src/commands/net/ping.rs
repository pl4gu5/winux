use crate::commands::{has_help_flag, CommandContext};
use crate::exec::dispatch::run_external;

/// Translates Linux `ping` flags (e.g. `-c N`, `-W ms`) to Windows `ping.exe` flags (`-n N`, `-w ms`).
pub fn run(args: &[String], ctx: &mut CommandContext<'_>) -> i32 {
    if has_help_flag(args) {
        ctx.writeln_out("Usage: ping [-c count] [-W timeout_ms] host");
        ctx.writeln_out("Send ICMP ECHO_REQUEST to network hosts (wraps Windows ping.exe with Linux flags).");
        ctx.writeln_out("  -c COUNT    stop after sending COUNT packets (default: 4)");
        ctx.writeln_out("  -W TIMEOUT  time to wait for a response, in milliseconds");
        ctx.writeln_out("  -4 / -6     force IPv4 or IPv6");
        ctx.writeln_out("      --help  display this help and exit");
        return 0;
    }

    let mut win_args = Vec::new();
    let mut i = 0;
    while i < args.len() {
        match args[i].as_str() {
            "-c" if i + 1 < args.len() => {
                win_args.push("-n".to_string());
                win_args.push(args[i + 1].clone());
                i += 2;
                continue;
            }
            "-W" if i + 1 < args.len() => {
                win_args.push("-w".to_string());
                win_args.push(args[i + 1].clone());
                i += 2;
                continue;
            }
            "-s" if i + 1 < args.len() => {
                win_args.push("-l".to_string());
                win_args.push(args[i + 1].clone());
                i += 2;
                continue;
            }
            "-t" => {
                win_args.push("-t".to_string());
            }
            "-4" | "-6" => {
                win_args.push(args[i].clone());
            }
            other => win_args.push(other.to_string()),
        }
        i += 1;
    }

    run_external("ping.exe", &win_args, ctx, true)
}
