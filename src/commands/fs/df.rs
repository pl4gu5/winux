use sysinfo::Disks;

use crate::commands::{has_help_flag, human_size, CommandContext};

pub fn run(args: &[String], ctx: &mut CommandContext<'_>) -> i32 {
    if has_help_flag(args) {
        ctx.writeln_out("Usage: df [OPTION]...");
        ctx.writeln_out("Show information about the file system on which each FILE resides, or all file systems.");
        ctx.writeln_out("  -h, --human-readable  print sizes in powers of 1024 (e.g., 1023M)");
        ctx.writeln_out("  -T, --print-type      print file system type");
        ctx.writeln_out("      --help            display this help and exit");
        return 0;
    }

    let human = args.iter().any(|a| a == "-h" || a == "--human-readable" || a == "-hT" || a == "-Th");
    let show_type = args.iter().any(|a| a == "-T" || a == "--print-type" || a == "-hT" || a == "-Th");

    let disks = Disks::new_with_refreshed_list();
    if show_type {
        ctx.writeln_out(&format!(
            "{:<12} {:<8} {:>8} {:>8} {:>8} {:>5} {}",
            "Filesystem", "Type", "Size", "Used", "Avail", "Use%", "Mounted on"
        ));
    } else {
        ctx.writeln_out(&format!(
            "{:<12} {:>8} {:>8} {:>8} {:>5} {}",
            "Filesystem",
            if human { "Size" } else { "1K-blocks" },
            "Used",
            "Avail",
            "Use%",
            "Mounted on"
        ));
    }

    for disk in disks.list() {
        let total = disk.total_space();
        let avail = disk.available_space();
        let used = total.saturating_sub(avail);
        let pct = if total > 0 {
            ((used as f64 / total as f64) * 100.0).round() as u64
        } else {
            0
        };
        let mount_win = disk.mount_point().to_string_lossy().to_string();
        let mount_linux = crate::path::to_linux_path(disk.mount_point());
        let fs_name = mount_win.trim_end_matches('\\').to_string();
        let fs_type = disk.file_system().to_string_lossy().to_string();

        let (sz_s, u_s, a_s) = if human {
            (human_size(total), human_size(used), human_size(avail))
        } else {
            (
                (total / 1024).to_string(),
                (used / 1024).to_string(),
                (avail / 1024).to_string(),
            )
        };

        if show_type {
            ctx.writeln_out(&format!(
                "{:<12} {:<8} {:>8} {:>8} {:>8} {:>4}% {}",
                fs_name, fs_type, sz_s, u_s, a_s, pct, mount_linux
            ));
        } else {
            ctx.writeln_out(&format!(
                "{:<12} {:>8} {:>8} {:>8} {:>4}% {}",
                fs_name, sz_s, u_s, a_s, pct, mount_linux
            ));
        }
    }
    0
}
