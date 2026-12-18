use std::process::Command;

use crate::commands::{has_help_flag, CommandContext};

pub fn run(args: &[String], ctx: &mut CommandContext<'_>) -> i32 {
    if has_help_flag(args) || args.is_empty() {
        ctx.writeln_out("Usage: chown [OPTION]... OWNER[:GROUP] FILE...");
        ctx.writeln_out("Change file owner via Windows NTFS ACLs (icacls /setowner).");
        ctx.writeln_out("  -R, --recursive  operate on files and directories recursively");
        ctx.writeln_out("  -v, --verbose    output a diagnostic for every file processed");
        ctx.writeln_out("Note: changing ownership on NTFS typically requires running with 'sudo'.");
        ctx.writeln_out("      --help       display this help and exit");
        return if args.is_empty() { 1 } else { 0 };
    }

    let mut recursive = false;
    let mut verbose = false;
    let mut positional = Vec::new();
    for a in args {
        match a.as_str() {
            "-R" | "-r" | "--recursive" => recursive = true,
            "-v" | "--verbose" => verbose = true,
            "-Rv" | "-vR" | "-rv" | "-vr" => {
                recursive = true;
                verbose = true;
            }
            _ => positional.push(a.clone()),
        }
    }

    if positional.len() < 2 {
        ctx.eprintln_err("chown: missing operand");
        return 1;
    }

    let owner_spec = &positional[0];
    let owner = owner_spec.split(':').next().unwrap_or(owner_spec).trim();
    if owner.is_empty() {
        ctx.eprintln_err(&format!("chown: invalid spec: '{}'", owner_spec));
        return 1;
    }

    let mut rc = 0;
    for f in &positional[1..] {
        let path = ctx.resolve_path(f);
        if !path.exists() {
            ctx.eprintln_err(&format!("chown: cannot access '{}': No such file or directory", f));
            rc = 1;
            continue;
        }

        let mut cmd = Command::new("icacls");
        cmd.arg(&path).arg("/setowner").arg(owner);
        if recursive {
            cmd.arg("/T");
        }
        match cmd.output() {
            Ok(out) if out.status.success() => {
                if verbose {
                    ctx.writeln_out(&format!("changed ownership of '{}' to {}", f, owner));
                }
            }
            Ok(out) => {
                let msg = String::from_utf8_lossy(&out.stderr);
                let out_msg = String::from_utf8_lossy(&out.stdout);
                let combined = format!("{} {}", msg, out_msg).to_lowercase();
                if combined.contains("access is denied") || combined.contains("privilege") {
                    ctx.eprintln_err(&format!(
                        "chown: changing ownership of '{}': Operation not permitted (try 'sudo chown ...')",
                        f
                    ));
                } else if combined.contains("no mapping between account names") {
                    ctx.eprintln_err(&format!("chown: invalid user: '{}'", owner));
                } else {
                    ctx.eprintln_err(&format!(
                        "chown: changing ownership of '{}': failed",
                        f
                    ));
                }
                rc = 1;
            }
            Err(e) => {
                ctx.eprintln_err(&format!("chown: failed to invoke icacls: {}", e));
                rc = 1;
            }
        }
    }
    rc
}
