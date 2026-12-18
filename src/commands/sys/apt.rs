use crate::commands::{has_help_flag, CommandContext};
use crate::exec::dispatch::{find_on_path, run_external, spawn_interactive_process};

/// Built-in map from common Linux apt package names to (winget_id, scoop_name).
const PKG_MAP: &[(&str, &str, &str)] = &[
    ("nano", "GNU.Nano", "nano"),
    ("vim", "vim.vim", "vim"),
    ("neovim", "Neovim.Neovim", "neovim"),
    ("nvim", "Neovim.Neovim", "neovim"),
    ("git", "Git.Git", "git"),
    ("jq", "jqlang.jq", "jq"),
    ("ripgrep", "BurntSushi.ripgrep.MSVC", "ripgrep"),
    ("rg", "BurntSushi.ripgrep.MSVC", "ripgrep"),
    ("fd", "sharkdp.fd", "fd"),
    ("fd-find", "sharkdp.fd", "fd"),
    ("bat", "sharkdp.bat", "bat"),
    ("fzf", "junegunn.fzf", "fzf"),
    ("btop", "aristocratos.btop4win", "btop"),
    ("htop", "aristocratos.btop4win", "btop"),
    ("tree", "GnuWin32.Tree", "tree"),
    ("wget", "JernejSimoncic.Wget", "wget"),
    ("curl", "cURL.cURL", "curl"),
    ("ffmpeg", "Gyan.FFmpeg", "ffmpeg"),
    ("python3", "Python.Python.3.12", "python"),
    ("python", "Python.Python.3.12", "python"),
    ("nodejs", "OpenJS.NodeJS.LTS", "nodejs-lts"),
    ("node", "OpenJS.NodeJS.LTS", "nodejs-lts"),
    ("7zip", "7zip.7zip", "7zip"),
    ("p7zip-full", "7zip.7zip", "7zip"),
    ("zip", "GnuWin32.Zip", "zip"),
    ("unzip", "GnuWin32.UnZip", "unzip"),
    ("make", "GnuWin32.Make", "make"),
    ("cmake", "Kitware.CMake", "cmake"),
    ("gcc", "BrechtSanders.WinLibs.POSIX.UCRT", "gcc"),
    ("g++", "BrechtSanders.WinLibs.POSIX.UCRT", "gcc"),
    ("build-essential", "BrechtSanders.WinLibs.POSIX.UCRT", "gcc"),
    ("go", "GoLang.Go", "go"),
    ("golang", "GoLang.Go", "go"),
    ("rust", "Rustlang.Rustup", "rustup"),
    ("rustc", "Rustlang.Rustup", "rustup"),
    ("sqlite3", "SQLite.SQLite", "sqlite"),
    ("openssh-client", "Microsoft.OpenSSH.Beta", "openssh"),
    ("gh", "GitHub.cli", "gh"),
    ("less", "jftuga.less", "less"),
    ("grep", "GnuWin32.Grep", "grep"),
    ("sed", "GnuWin32.Sed", "sed"),
    ("gawk", "GnuWin32.Gawk", "gawk"),
];

pub fn lookup_package_alias(name: &str) -> Option<(&'static str, &'static str)> {
    let lower = name.to_lowercase();
    PKG_MAP
        .iter()
        .find(|(alias, _, _)| *alias == lower)
        .map(|(_, wg, sc)| (*wg, *sc))
}

pub fn run(args: &[String], ctx: &mut CommandContext<'_>) -> i32 {
    let home = ctx.home_linux();
    let has_winget = find_on_path("winget", &ctx.env, &ctx.cwd, &home).is_some();
    let has_scoop = find_on_path("scoop", &ctx.env, &ctx.cwd, &home).is_some();

    if has_help_flag(args) || args.is_empty() {
        ctx.writeln_out("Usage: apt <command> [OPTIONS] [PACKAGE...]");
        ctx.writeln_out("Windows package manager shim powered by winget (with scoop fallback).");
        ctx.writeln_out("");
        ctx.writeln_out("Commands:");
        ctx.writeln_out("  install [-y] PKG...   install native Windows packages via winget / scoop");
        ctx.writeln_out("  remove  [-y] PKG...   uninstall packages (alias: uninstall, purge)");
        ctx.writeln_out("  update                refresh winget / scoop package catalogs");
        ctx.writeln_out("  upgrade [-y] [PKG...] upgrade installed packages");
        ctx.writeln_out("  search  QUERY         search available packages");
        ctx.writeln_out("  show    PKG           show package details (alias: info)");
        ctx.writeln_out("  list    [--upgradable] list installed (or upgradable) packages");
        ctx.writeln_out("  autoremove | clean    no-op on Windows");
        ctx.writeln_out("  --help                display this help and exit");
        ctx.writeln_out("");
        ctx.writeln_out(&format!(
            "Detected backends: winget={}, scoop={}",
            if has_winget { "available" } else { "missing" },
            if has_scoop { "available" } else { "missing" }
        ));
        return if args.is_empty() { 1 } else { 0 };
    }

    let sub = args[0].to_lowercase();
    let rest = &args[1..];
    let yes = rest.iter().any(|a| a == "-y" || a == "--yes" || a == "-q");
    let pkgs: Vec<String> = rest
        .iter()
        .filter(|a| !a.starts_with('-'))
        .cloned()
        .collect();

    if !has_winget && !has_scoop {
        ctx.eprintln_err("apt: neither 'winget' nor 'scoop' was found on PATH.");
        ctx.eprintln_err("Run scripts/install.ps1 to install winget (App Installer), or install Scoop from https://scoop.sh.");
        return 127;
    }

    match sub.as_str() {
        "install" | "add" => {
            if pkgs.is_empty() {
                ctx.eprintln_err("apt: install requires at least one package name");
                return 1;
            }
            let mut rc = 0;
            for pkg in &pkgs {
                if pkg.eq_ignore_ascii_case("tmux") {
                    ctx.eprintln_err("apt: tmux has no native Windows build; use Windows Terminal split panes or WSL.");
                    rc = 1;
                    continue;
                }
                let code = install_one(pkg, yes, has_winget, has_scoop, ctx);
                if code != 0 {
                    rc = code;
                }
            }
            rc
        }
        "remove" | "uninstall" | "purge" => {
            if pkgs.is_empty() {
                ctx.eprintln_err("apt: remove requires at least one package name");
                return 1;
            }
            let mut rc = 0;
            for pkg in &pkgs {
                let code = remove_one(pkg, yes, has_winget, has_scoop, ctx);
                if code != 0 {
                    rc = code;
                }
            }
            rc
        }
        "update" => {
            let mut rc = 0;
            if has_winget {
                ctx.eprintln_err("Updating winget sources...");
                rc = run_mgr("winget", &["source".into(), "update".into()], ctx);
            }
            if has_scoop {
                ctx.eprintln_err("Updating scoop buckets...");
                let sc = run_mgr("scoop", &["update".into()], ctx);
                if rc == 0 {
                    rc = sc;
                }
            }
            rc
        }
        "upgrade" => {
            if pkgs.is_empty() {
                if has_winget {
                    let mut wargs = vec!["upgrade".into(), "--all".into()];
                    if yes {
                        wargs.push("--accept-source-agreements".into());
                        wargs.push("--accept-package-agreements".into());
                    }
                    run_mgr("winget", &wargs, ctx)
                } else {
                    run_mgr("scoop", &["update".into(), "*".into()], ctx)
                }
            } else {
                let mut rc = 0;
                for pkg in &pkgs {
                    let (wg_id, sc_name) = match lookup_package_alias(pkg) {
                        Some((w, s)) => (w.to_string(), s.to_string()),
                        None => (pkg.clone(), pkg.clone()),
                    };
                    let mut ok = false;
                    if has_winget {
                        let mut wargs = vec!["upgrade".into()];
                        if lookup_package_alias(pkg).is_some() {
                            wargs.extend(["--id".into(), wg_id, "--exact".into()]);
                        } else {
                            wargs.push(wg_id);
                        }
                        if yes {
                            wargs.extend([
                                "--accept-source-agreements".into(),
                                "--accept-package-agreements".into(),
                            ]);
                        }
                        if run_mgr("winget", &wargs, ctx) == 0 {
                            ok = true;
                        }
                    }
                    if !ok && has_scoop {
                        ctx.eprintln_err(&format!("apt: falling back to scoop for '{}'...", pkg));
                        if run_mgr("scoop", &["update".into(), sc_name], ctx) == 0 {
                            ok = true;
                        }
                    }
                    if !ok {
                        rc = 1;
                    }
                }
                rc
            }
        }
        "search" => {
            if pkgs.is_empty() {
                ctx.eprintln_err("apt: search requires a query");
                return 1;
            }
            let query = pkgs.join(" ");
            if has_winget {
                let code = run_mgr("winget", &["search".into(), query.clone()], ctx);
                if code == 0 {
                    return 0;
                }
            }
            if has_scoop {
                ctx.eprintln_err("apt: falling back to scoop search...");
                return run_mgr("scoop", &["search".into(), query], ctx);
            }
            1
        }
        "show" | "info" => {
            if pkgs.is_empty() {
                ctx.eprintln_err("apt: show requires a package name");
                return 1;
            }
            let pkg = &pkgs[0];
            let (wg_id, sc_name) = match lookup_package_alias(pkg) {
                Some((w, s)) => (w.to_string(), s.to_string()),
                None => (pkg.clone(), pkg.clone()),
            };
            if has_winget {
                let mut wargs = vec!["show".into()];
                if lookup_package_alias(pkg).is_some() {
                    wargs.extend(["--id".into(), wg_id, "--exact".into()]);
                } else {
                    wargs.push(wg_id);
                }
                let code = run_mgr("winget", &wargs, ctx);
                if code == 0 {
                    return 0;
                }
            }
            if has_scoop {
                ctx.eprintln_err("apt: falling back to scoop info...");
                return run_mgr("scoop", &["info".into(), sc_name], ctx);
            }
            1
        }
        "list" => {
            let upgradable = rest.iter().any(|a| a == "--upgradable" || a == "--upgradeable");
            if has_winget {
                let sub_cmd = if upgradable { "upgrade" } else { "list" };
                run_mgr("winget", &[sub_cmd.into()], ctx)
            } else if upgradable {
                run_mgr("scoop", &["status".into()], ctx)
            } else {
                run_mgr("scoop", &["list".into()], ctx)
            }
        }
        "autoremove" | "clean" | "autoclean" => {
            ctx.writeln_out("Nothing to clean (Windows winget/scoop manages package caches automatically).");
            0
        }
        other => {
            ctx.eprintln_err(&format!("E: Invalid operation {}", other));
            ctx.eprintln_err("Try 'apt --help' for usage.");
            100
        }
    }
}

fn install_one(
    pkg: &str,
    yes: bool,
    has_winget: bool,
    has_scoop: bool,
    ctx: &mut CommandContext<'_>,
) -> i32 {
    let aliased = lookup_package_alias(pkg);
    let (wg_id, sc_name) = match aliased {
        Some((w, s)) => (w.to_string(), s.to_string()),
        None => (pkg.to_string(), pkg.to_string()),
    };

    if has_winget {
        let mut wargs = vec!["install".to_string()];
        if aliased.is_some() {
            wargs.extend(["--id".to_string(), wg_id.clone(), "--exact".to_string()]);
        } else {
            wargs.push(wg_id.clone());
        }
        wargs.extend([
            "--accept-source-agreements".to_string(),
            "--accept-package-agreements".to_string(),
        ]);
        if yes {
            wargs.push("--silent".to_string());
        }
        ctx.eprintln_err(&format!("apt: installing '{}' via winget ({})...", pkg, wg_id));
        let code = run_mgr("winget", &wargs, ctx);
        if code == 0 {
            ctx.eprintln_err("apt: note: restart winux if the newly installed tool updated PATH.");
            return 0;
        }
        if has_scoop {
            ctx.eprintln_err(&format!(
                "apt: winget failed (exit {}); falling back to scoop ({})...",
                code, sc_name
            ));
        } else {
            return code;
        }
    }

    if has_scoop {
        ctx.eprintln_err(&format!("apt: installing '{}' via scoop ({})...", pkg, sc_name));
        let code = run_mgr("scoop", &["install".to_string(), sc_name], ctx);
        if code == 0 {
            ctx.eprintln_err("apt: note: restart winux if the newly installed tool updated PATH.");
        }
        return code;
    }

    1
}

fn remove_one(
    pkg: &str,
    yes: bool,
    has_winget: bool,
    has_scoop: bool,
    ctx: &mut CommandContext<'_>,
) -> i32 {
    let aliased = lookup_package_alias(pkg);
    let (wg_id, sc_name) = match aliased {
        Some((w, s)) => (w.to_string(), s.to_string()),
        None => (pkg.to_string(), pkg.to_string()),
    };

    if has_winget {
        let mut wargs = vec!["uninstall".to_string()];
        if aliased.is_some() {
            wargs.extend(["--id".to_string(), wg_id.clone(), "--exact".to_string()]);
        } else {
            wargs.push(wg_id.clone());
        }
        if yes {
            wargs.push("--silent".to_string());
        }
        ctx.eprintln_err(&format!("apt: removing '{}' via winget ({})...", pkg, wg_id));
        let code = run_mgr("winget", &wargs, ctx);
        if code == 0 {
            return 0;
        }
        if has_scoop {
            ctx.eprintln_err(&format!(
                "apt: winget failed (exit {}); falling back to scoop ({})...",
                code, sc_name
            ));
        } else {
            return code;
        }
    }

    if has_scoop {
        return run_mgr("scoop", &["uninstall".to_string(), sc_name], ctx);
    }
    1
}

fn run_mgr(mgr: &str, args: &[String], ctx: &mut CommandContext<'_>) -> i32 {
    let home = ctx.home_linux();
    if ctx.direct_console {
        if let Some(exe) = find_on_path(mgr, &ctx.env, &ctx.cwd, &home) {
            return match spawn_interactive_process(&exe, args, &ctx.cwd, &ctx.env) {
                Ok(code) => code,
                Err(e) => {
                    ctx.eprintln_err(&format!("apt: failed to launch {}: {}", mgr, e));
                    1
                }
            };
        }
        ctx.eprintln_err(&format!("apt: {} not found on PATH", mgr));
        return 127;
    }
    run_external(mgr, args, ctx, true)
}
