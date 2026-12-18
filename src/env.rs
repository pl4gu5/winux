use std::collections::BTreeMap;
use std::path::Path;

use crate::path::{to_linux_path, to_windows_path};

/// Converts a Windows `;`-separated PATH string into a Linux-style `:`-separated PATH string.
pub fn windows_path_to_linux(win_path: &str) -> String {
    win_path
        .split(';')
        .filter(|s| !s.is_empty())
        .map(|entry| to_linux_path(Path::new(entry)))
        .collect::<Vec<_>>()
        .join(":")
}

/// Converts a Linux-style `:`-separated PATH string back into a Windows `;`-separated PATH string.
pub fn linux_path_to_windows(linux_path: &str, cwd: &Path, home: &str) -> String {
    let mut parts = Vec::new();
    let chars: Vec<char> = linux_path.chars().collect();
    let mut start = 0;
    let mut i = 0;
    while i < chars.len() {
        if chars[i] == ':' {
            // Avoid splitting on Windows drive prefix like `C:\` or `C:/`
            let seg = &linux_path[start..i];
            if seg.len() == 1
                && seg.as_bytes()[0].is_ascii_alphabetic()
                && i + 1 < chars.len()
                && (chars[i + 1] == '\\' || chars[i + 1] == '/')
            {
                i += 1;
                continue;
            }
            if !seg.is_empty() {
                parts.push(to_windows_path(seg, cwd, home).to_string_lossy().to_string());
            }
            start = i + 1;
        }
        i += 1;
    }
    let last = &linux_path[start..];
    if !last.is_empty() {
        parts.push(to_windows_path(last, cwd, home).to_string_lossy().to_string());
    }
    parts.join(";")
}

/// Initializes a Linux-friendly environment map from the current Windows process environment.
pub fn build_initial_env(cwd: &Path) -> BTreeMap<String, String> {
    let mut env = BTreeMap::new();
    for (k, v) in std::env::vars() {
        // Normalize PATH to `:`-separated Linux paths internally
        if k.eq_ignore_ascii_case("PATH") {
            env.insert("PATH".to_string(), windows_path_to_linux(&v));
        } else {
            env.insert(k, v);
        }
    }

    // Standard Linux variables
    let home_win = std::env::var("USERPROFILE")
        .or_else(|_| {
            let d = std::env::var("HOMEDRIVE").unwrap_or_else(|_| "C:".to_string());
            let p = std::env::var("HOMEPATH").unwrap_or_else(|_| "\\".to_string());
            Ok::<String, std::env::VarError>(format!("{}{}", d, p))
        })
        .unwrap_or_else(|_| "C:\\".to_string());
    let home_linux = to_linux_path(Path::new(&home_win));
    env.entry("HOME".to_string()).or_insert(home_linux);

    let user = std::env::var("USERNAME")
        .or_else(|_| std::env::var("USER"))
        .unwrap_or_else(|_| "user".to_string());
    env.entry("USER".to_string()).or_insert_with(|| user.clone());
    env.entry("LOGNAME".to_string()).or_insert(user);

    let host = std::env::var("COMPUTERNAME")
        .or_else(|_| std::env::var("HOSTNAME"))
        .unwrap_or_else(|_| "windows".to_string());
    env.entry("HOSTNAME".to_string()).or_insert(host);

    env.insert("PWD".to_string(), to_linux_path(cwd));
    env.entry("OLDPWD".to_string()).or_insert_with(|| to_linux_path(cwd));
    env.entry("SHELL".to_string()).or_insert_with(|| {
        std::env::current_exe()
            .map(|p| to_linux_path(&p))
            .unwrap_or_else(|_| "winux".to_string())
    });
    env.entry("TERM".to_string()).or_insert_with(|| "xterm-256color".to_string());
    env.entry("LANG".to_string()).or_insert_with(|| "en_US.UTF-8".to_string());
    env
}

/// Converts the virtual environment map into key-value pairs suitable for spawning a Windows child process.
pub fn env_for_child(env: &BTreeMap<String, String>, cwd: &Path) -> Vec<(String, String)> {
    let home = env.get("HOME").map(|s| s.as_str()).unwrap_or("/c");
    env.iter()
        .map(|(k, v)| {
            if k == "PATH" {
                ("PATH".to_string(), linux_path_to_windows(v, cwd, home))
            } else {
                (k.clone(), v.clone())
            }
        })
        .collect()
}

/// Case-insensitive environment lookup helper (exact match first, then ASCII-case-insensitive for Windows vars).
pub fn get_env<'a>(env: &'a BTreeMap<String, String>, key: &str) -> Option<&'a str> {
    if let Some(v) = env.get(key) {
        return Some(v.as_str());
    }
    env.iter()
        .find(|(k, _)| k.eq_ignore_ascii_case(key))
        .map(|(_, v)| v.as_str())
}
