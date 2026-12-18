use sysinfo::System;

use crate::commands::{has_help_flag, human_size, CommandContext};

pub fn run(args: &[String], ctx: &mut CommandContext<'_>) -> i32 {
    if has_help_flag(args) {
        ctx.writeln_out("Usage: ps [OPTION]...");
        ctx.writeln_out("Report a snapshot of the current processes.");
        ctx.writeln_out("  -e, -A, aux   select all processes");
        ctx.writeln_out("  -f            do full-format listing");
        ctx.writeln_out("      --help    display this help and exit");
        return 0;
    }

    let full = args.iter().any(|a| a == "-f" || a == "-ef" || a == "aux" || a == "-aux");
    let mut sys = System::new();
    sys.refresh_processes(sysinfo::ProcessesToUpdate::All, true);

    let mut procs: Vec<_> = sys.processes().iter().collect();
    procs.sort_by_key(|(pid, _)| pid.as_u32());

    if full {
        ctx.writeln_out(&format!(
            "{:>7} {:>7} {:>6} {:>8} {}",
            "PID", "PPID", "%CPU", "RSS", "CMD"
        ));
    } else {
        ctx.writeln_out(&format!("{:>7} {:>10} {}", "PID", "MEM", "CMD"));
    }

    for (pid, p) in procs {
        let name = p.name().to_string_lossy();
        let mem = human_size(p.memory());
        let line = if full {
            let ppid = p.parent().map(|x| x.as_u32()).unwrap_or(0);
            format!(
                "{:>7} {:>7} {:>5.1}% {:>8} {}",
                pid.as_u32(),
                ppid,
                p.cpu_usage(),
                mem,
                name
            )
        } else {
            format!("{:>7} {:>10} {}", pid.as_u32(), mem, name)
        };
        if !ctx.writeln_out(&line) {
            break;
        }
    }
    0
}
