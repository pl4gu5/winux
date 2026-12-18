use std::time::Duration;
use sysinfo::System;

use crate::commands::{has_help_flag, human_size, CommandContext};

pub fn run(args: &[String], ctx: &mut CommandContext<'_>) -> i32 {
    if has_help_flag(args) {
        ctx.writeln_out("Usage: top [-b] [-n ITERATIONS]");
        ctx.writeln_out("Display Linux-style summary of system CPU, memory, and top processes.");
        ctx.writeln_out("  -b, --batch   batch mode (print and exit)");
        ctx.writeln_out("  -n N          exit after N iterations (default: 1 in batch/pipe mode)");
        ctx.writeln_out("      --help    display this help and exit");
        return 0;
    }

    let mut batch = !ctx.stdout_is_tty;
    let mut iterations: Option<usize> = None;
    let mut i = 0;
    while i < args.len() {
        if args[i] == "-b" || args[i] == "--batch" {
            batch = true;
        } else if args[i] == "-n" && i + 1 < args.len() {
            iterations = args[i + 1].parse().ok();
            i += 1;
        }
        i += 1;
    }

    let max_iter = iterations.unwrap_or(if batch { 1 } else { 5 });
    let mut sys = System::new_all();
    sys.refresh_all();
    std::thread::sleep(Duration::from_millis(250));

    for round in 0..max_iter {
        if ctx.is_cancelled() {
            return 130;
        }
        sys.refresh_cpu_all();
        sys.refresh_memory();
        sys.refresh_processes(sysinfo::ProcessesToUpdate::All, true);

        if !batch {
            ctx.write_out(b"\x1b[2J\x1b[H");
        }

        let cpu_avg: f32 = if sys.cpus().is_empty() {
            0.0
        } else {
            sys.cpus().iter().map(|c| c.cpu_usage()).sum::<f32>() / sys.cpus().len() as f32
        };

        ctx.writeln_out(&format!(
            "top - {} processes | CPU: {:.1}% | Mem: {} / {}",
            sys.processes().len(),
            cpu_avg,
            human_size(sys.used_memory()),
            human_size(sys.total_memory())
        ));
        ctx.writeln_out(&format!(
            "{:>7} {:>6} {:>9} {}",
            "PID", "%CPU", "MEM", "COMMAND"
        ));

        let mut procs: Vec<_> = sys.processes().iter().collect();
        procs.sort_by(|a, b| {
            b.1.cpu_usage()
                .partial_cmp(&a.1.cpu_usage())
                .unwrap_or(std::cmp::Ordering::Equal)
                .then_with(|| b.1.memory().cmp(&a.1.memory()))
        });

        let rows = crate::terminal::terminal_height().saturating_sub(4).clamp(5, 25);
        for (pid, p) in procs.into_iter().take(rows) {
            ctx.writeln_out(&format!(
                "{:>7} {:>5.1}% {:>9} {}",
                pid.as_u32(),
                p.cpu_usage(),
                human_size(p.memory()),
                p.name().to_string_lossy()
            ));
        }

        if round + 1 < max_iter {
            std::thread::sleep(Duration::from_secs(1));
        }
    }
    0
}
