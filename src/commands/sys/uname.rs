use sysinfo::System;

use crate::commands::{has_help_flag, CommandContext};

pub fn run(args: &[String], ctx: &mut CommandContext<'_>) -> i32 {
    if has_help_flag(args) {
        ctx.writeln_out("Usage: uname [OPTION]...");
        ctx.writeln_out("Print certain system information.");
        ctx.writeln_out("  -a, --all              print all information");
        ctx.writeln_out("  -s, --kernel-name      print the OS/kernel name");
        ctx.writeln_out("  -n, --nodename         print the network node hostname");
        ctx.writeln_out("  -r, --kernel-release   print the OS release");
        ctx.writeln_out("  -v, --kernel-version   print the OS version");
        ctx.writeln_out("  -m, --machine          print the machine hardware name");
        ctx.writeln_out("  -o, --operating-system print the operating system");
        ctx.writeln_out("      --help             display this help and exit");
        return 0;
    }

    let mut all = false;
    let mut s = false;
    let mut n = false;
    let mut r = false;
    let mut v = false;
    let mut m = false;
    let mut o = false;

    for arg in args {
        match arg.as_str() {
            "--all" => all = true,
            "--kernel-name" => s = true,
            "--nodename" => n = true,
            "--kernel-release" => r = true,
            "--kernel-version" => v = true,
            "--machine" => m = true,
            "--operating-system" => o = true,
            _ if arg.starts_with('-') && arg.len() > 1 => {
                for ch in arg[1..].chars() {
                    match ch {
                        'a' => all = true,
                        's' => s = true,
                        'n' => n = true,
                        'r' => r = true,
                        'v' => v = true,
                        'm' | 'p' | 'i' => m = true,
                        'o' => o = true,
                        _ => {
                            ctx.eprintln_err(&format!("uname: invalid option -- '{}'", ch));
                            return 1;
                        }
                    }
                }
            }
            _ => {}
        }
    }

    if !all && !s && !n && !r && !v && !m && !o {
        s = true;
    }

    let host = System::host_name().unwrap_or_else(|| "windows".to_string());
    let release = System::os_version().unwrap_or_else(|| "10/11".to_string());
    let version = System::kernel_version().unwrap_or_else(|| "NT".to_string());
    let arch = {
        let a = System::cpu_arch();
        if a.is_empty() { std::env::consts::ARCH.to_string() } else { a }
    };

    let mut parts = Vec::new();
    if all || s {
        parts.push("Windows_NT".to_string());
    }
    if all || n {
        parts.push(host);
    }
    if all || r {
        parts.push(release);
    }
    if all || v {
        parts.push(version);
    }
    if all || m {
        parts.push(arch);
    }
    if all || o {
        parts.push("winux/Windows".to_string());
    }

    ctx.writeln_out(&parts.join(" "));
    0
}
