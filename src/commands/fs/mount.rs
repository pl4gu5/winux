use sysinfo::Disks;

use crate::commands::{has_help_flag, CommandContext};
use crate::path::to_linux_path;

pub fn run(args: &[String], ctx: &mut CommandContext<'_>) -> i32 {
    if has_help_flag(args) {
        ctx.writeln_out("Usage: mount");
        ctx.writeln_out("List mounted Windows drives and filesystems in Linux mount format.");
        ctx.writeln_out("Note: mounting new filesystems requires Windows diskpart / Mount-DiskImage.");
        ctx.writeln_out("      --help  display this help and exit");
        return 0;
    }

    if !args.is_empty() {
        ctx.eprintln_err("mount: mounting filesystems is not supported on native Windows (use 'diskpart' or PowerShell 'Mount-DiskImage' with sudo). Run 'mount' with no arguments to list drives.");
        return 1;
    }

    let disks = Disks::new_with_refreshed_list();
    for disk in disks.list() {
        let dev = disk.mount_point().to_string_lossy().trim_end_matches('\\').to_string();
        let mount_pt = to_linux_path(disk.mount_point());
        let fs_type = disk.file_system().to_string_lossy();
        let fs_display = if fs_type.is_empty() { "unknown" } else { fs_type.as_ref() };
        let ro_flag = if disk.is_read_only() { "ro" } else { "rw" };
        ctx.writeln_out(&format!("{} on {} type {} ({})", dev, mount_pt, fs_display, ro_flag));
    }
    0
}
