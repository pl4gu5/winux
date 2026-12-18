use sysinfo::System;

use crate::commands::{has_help_flag, human_size, CommandContext};

pub fn run(args: &[String], ctx: &mut CommandContext<'_>) -> i32 {
    if has_help_flag(args) {
        ctx.writeln_out("Usage: free [OPTION]...");
        ctx.writeln_out("Display amount of free and used memory in the system.");
        ctx.writeln_out("  -h, --human  show human-readable output");
        ctx.writeln_out("  -m, --mebi   show output in mebibytes");
        ctx.writeln_out("  -g, --gibi   show output in gibibytes");
        ctx.writeln_out("      --help   display this help and exit");
        return 0;
    }

    let human = args.iter().any(|a| a == "-h" || a == "--human");
    let mebi = args.iter().any(|a| a == "-m" || a == "--mebi");
    let gibi = args.iter().any(|a| a == "-g" || a == "--gibi");

    let mut sys = System::new();
    sys.refresh_memory();

    let fmt = |bytes: u64| -> String {
        if human {
            human_size(bytes)
        } else if gibi {
            (bytes / (1024 * 1024 * 1024)).to_string()
        } else if mebi {
            (bytes / (1024 * 1024)).to_string()
        } else {
            (bytes / 1024).to_string()
        }
    };

    ctx.writeln_out(&format!(
        "{:<10} {:>10} {:>10} {:>10} {:>10}",
        "", "total", "used", "free", "available"
    ));
    ctx.writeln_out(&format!(
        "{:<10} {:>10} {:>10} {:>10} {:>10}",
        "Mem:",
        fmt(sys.total_memory()),
        fmt(sys.used_memory()),
        fmt(sys.free_memory()),
        fmt(sys.available_memory())
    ));
    ctx.writeln_out(&format!(
        "{:<10} {:>10} {:>10} {:>10} {:>10}",
        "Swap:",
        fmt(sys.total_swap()),
        fmt(sys.used_swap()),
        fmt(sys.free_swap()),
        "-"
    ));
    0
}
