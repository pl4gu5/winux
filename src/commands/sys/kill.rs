use sysinfo::{Pid, System};

use crate::commands::{has_help_flag, CommandContext};

pub fn run(args: &[String], ctx: &mut CommandContext<'_>) -> i32 {
    if has_help_flag(args) {
        ctx.writeln_out("Usage: kill [-9 | -TERM | -KILL] PID...");
        ctx.writeln_out("Terminate processes by PID.");
        ctx.writeln_out("  -l    list signal names");
        ctx.writeln_out("  -9    force kill (same as TerminateProcess on Windows)");
        ctx.writeln_out("      --help  display this help and exit");
        return 0;
    }

    if args.is_empty() {
        ctx.eprintln_err("kill: usage: kill [-s sigspec | -signum] pid ...");
        return 2;
    }

    if args[0] == "-l" {
        ctx.writeln_out(" 1) SIGHUP   2) SIGINT   9) SIGKILL  15) SIGTERM");
        return 0;
    }

    let mut pids = Vec::new();
    let mut i = 0;
    while i < args.len() {
        let a = &args[i];
        if a == "-s" && i + 1 < args.len() {
            i += 2;
            continue;
        }
        if a.starts_with('-') {
            i += 1;
            continue;
        }
        match a.parse::<u32>() {
            Ok(p) => pids.push(p),
            Err(_) => {
                ctx.eprintln_err(&format!("kill: ({}) - arguments must be process or job IDs", a));
                return 1;
            }
        }
        i += 1;
    }

    let mut sys = System::new();
    sys.refresh_processes(sysinfo::ProcessesToUpdate::All, true);
    let mut rc = 0;
    for p in pids {
        let pid = Pid::from_u32(p);
        if let Some(proc_) = sys.process(pid) {
            if !proc_.kill() {
                ctx.eprintln_err(&format!("kill: ({}) - Operation not permitted", p));
                rc = 1;
            }
        } else {
            ctx.eprintln_err(&format!("kill: ({}) - No such process", p));
            rc = 1;
        }
    }
    rc
}
