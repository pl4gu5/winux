pub mod archive;
pub mod fs;
pub mod net;
pub mod path_util;
pub mod sys;
pub mod text;

use std::collections::BTreeMap;
use std::io::{self, Read, Write};
use std::path::PathBuf;
use std::sync::atomic::AtomicBool;
use std::sync::Arc;

use crate::mappings::MappingTable;
use crate::path::to_windows_path;

/// Execution context passed to every native Tier 2 command.
pub struct CommandContext<'a> {
    pub stdin: &'a mut dyn Read,
    pub stdout: &'a mut dyn Write,
    pub stderr: &'a mut dyn Write,
    pub cwd: PathBuf,
    pub env: BTreeMap<String, String>,
    pub cancel: Arc<AtomicBool>,
    pub color: bool,
    pub stdout_is_tty: bool,
    pub stdin_is_tty: bool,
    pub has_piped_stdin: bool,
    pub direct_console: bool,
    pub mappings: Arc<MappingTable>,
}

impl<'a> CommandContext<'a> {
    pub fn home_linux(&self) -> String {
        crate::env::get_env(&self.env, "HOME")
            .unwrap_or("/c")
            .to_string()
    }

    pub fn resolve_path(&self, p: &str) -> PathBuf {
        to_windows_path(p, &self.cwd, &self.home_linux())
    }

    pub fn is_cancelled(&self) -> bool {
        crate::terminal::is_cancelled(&self.cancel)
    }

    /// True when the command was typed directly at an interactive prompt with no pipe or `<` redirect.
    pub fn is_bare_interactive_stdin(&self) -> bool {
        self.stdin_is_tty && !self.has_piped_stdin
    }

    /// Writes bytes to stdout, returning `false` on BrokenPipe (Unix SIGPIPE behavior).
    pub fn write_out(&mut self, data: &[u8]) -> bool {
        match self.stdout.write_all(data) {
            Ok(()) => {
                let _ = self.stdout.flush();
                true
            }
            Err(e) if e.kind() == io::ErrorKind::BrokenPipe => false,
            Err(_) => false,
        }
    }

    pub fn writeln_out(&mut self, line: &str) -> bool {
        if !self.write_out(line.as_bytes()) {
            return false;
        }
        self.write_out(b"\n")
    }

    pub fn eprintln_err(&mut self, line: &str) {
        let _ = writeln!(self.stderr, "{}", line);
        let _ = self.stderr.flush();
    }
}

pub type CommandFn = fn(&[String], &mut CommandContext<'_>) -> i32;

/// Formats a byte count in human-readable units (e.g., 4.0K, 12M, 1.5G).
pub fn human_size(bytes: u64) -> String {
    const UNITS: &[&str] = &["", "K", "M", "G", "T", "P"];
    if bytes < 1024 {
        return format!("{}", bytes);
    }
    let mut val = bytes as f64;
    let mut unit = 0;
    while val >= 1024.0 && unit + 1 < UNITS.len() {
        val /= 1024.0;
        unit += 1;
    }
    if val < 10.0 {
        format!("{:.1}{}", val, UNITS[unit])
    } else {
        format!("{:.0}{}", val, UNITS[unit])
    }
}

/// Checks if a file has Windows hidden attribute or starts with `.`.
pub fn is_hidden(path: &std::path::Path, name: &str) -> bool {
    if name.starts_with('.') {
        return true;
    }
    #[cfg(windows)]
    {
        use std::os::windows::fs::MetadataExt;
        if let Ok(meta) = std::fs::symlink_metadata(path) {
            const FILE_ATTRIBUTE_HIDDEN: u32 = 0x2;
            return (meta.file_attributes() & FILE_ATTRIBUTE_HIDDEN) != 0;
        }
    }
    let _ = path;
    false
}

/// Returns true if a file looks executable on Windows (by extension).
pub fn is_executable(path: &std::path::Path) -> bool {
    if !path.is_file() {
        return false;
    }
    matches!(
        path.extension()
            .and_then(|s| s.to_str())
            .map(|s| s.to_lowercase())
            .as_deref(),
        Some("exe" | "cmd" | "bat" | "com" | "ps1" | "sh")
    )
}

/// Checks if `--help` is present in args (respecting `--` terminator).
pub fn has_help_flag(args: &[String]) -> bool {
    for a in args {
        if a == "--" {
            return false;
        }
        if a == "--help" {
            return true;
        }
    }
    false
}

pub fn format_io_err(e: &io::Error) -> String {
    crate::exec::eval::format_io_err(e)
}

const REGISTRY: &[(&str, CommandFn)] = &[
    // File & directory commands
    ("ls", fs::ls::run),
    ("cat", fs::cat::run),
    ("cp", fs::cp::run),
    ("mv", fs::mv::run),
    ("rm", fs::rm::run),
    ("mkdir", fs::mkdir::run),
    ("rmdir", fs::rmdir::run),
    ("touch", fs::touch::run),
    ("find", fs::find::run),
    ("stat", fs::stat::run),
    ("ln", fs::ln::run),
    ("du", fs::du::run),
    ("df", fs::df::run),
    ("file", fs::file::run),
    ("mount", fs::mount::run),
    ("rename", fs::rename::run),
    ("chmod", fs::chmod::run),
    ("chown", fs::chown::run),
    // Text processing commands
    ("grep", text::grep::run),
    ("head", text::head::run),
    ("tail", text::tail::run),
    ("wc", text::wc::run),
    ("sort", text::sort::run),
    ("uniq", text::uniq::run),
    ("cut", text::cut::run),
    ("tr", text::tr::run),
    ("sed", text::sed::run),
    ("awk", text::awk::run),
    ("diff", text::diff::run),
    ("tee", text::tee::run),
    ("xargs", text::xargs::run),
    ("printf", text::printf::run),
    // Path utilities
    ("basename", path_util::basename::run),
    ("dirname", path_util::dirname::run),
    ("realpath", path_util::realpath::run),
    // System / process / shell utilities
    ("apt", sys::apt::run),
    ("apt-get", sys::apt::run),
    ("date", sys::date::run),
    ("whoami", sys::whoami::run),
    ("hostname", sys::hostname::run),
    ("uname", sys::uname::run),
    ("clear", sys::clear::run),
    ("sleep", sys::sleep::run),
    ("kill", sys::kill::run),
    ("ps", sys::ps::run),
    ("top", sys::top::run),
    ("free", sys::free::run),
    ("sudo", sys::sudo::run),
    ("man", sys::man::run),
    ("help", sys::man::run),
    ("nano", sys::editor::run_nano),
    ("vim", sys::editor::run_vim),
    ("vi", sys::editor::run_vim),
    ("gedit", sys::editor::run_gedit),
    // Archives
    ("tar", archive::tar::run),
    ("zip", archive::zip::run),
    ("unzip", archive::unzip::run),
    // Network
    ("curl", net::curl::run),
    ("wget", net::wget::run),
    ("ping", net::ping::run),
];

pub fn lookup(name: &str) -> Option<CommandFn> {
    REGISTRY.iter().find(|(n, _)| *n == name).map(|(_, f)| *f)
}

pub fn is_native(name: &str) -> bool {
    lookup(name).is_some()
}

pub fn all_native_names() -> Vec<&'static str> {
    REGISTRY.iter().map(|(n, _)| *n).collect()
}
