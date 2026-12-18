use std::path::{Component, Path, PathBuf};

/// Returns true if the given string looks like a Windows drive-rooted path, e.g. `C:\foo` or `C:/foo` or `C:`.
pub fn is_windows_drive_path(s: &str) -> bool {
    let bytes = s.as_bytes();
    if bytes.len() >= 2 && bytes[0].is_ascii_alphabetic() && bytes[1] == b':' {
        return bytes.len() == 2 || bytes[2] == b'\\' || bytes[2] == b'/';
    }
    false
}

/// Returns true if the given string looks like a Linux drive path such as `/c`, `/c/...`, `/mnt/c`, or `/mnt/c/...`.
pub fn parse_linux_drive_path(s: &str) -> Option<(char, &str)> {
    if !s.starts_with('/') {
        return None;
    }
    // Check /mnt/<drive>(/...)?
    if let Some(rest) = s.strip_prefix("/mnt/") {
        let bytes = rest.as_bytes();
        if !bytes.is_empty() && bytes[0].is_ascii_alphabetic() {
            if bytes.len() == 1 {
                return Some((bytes[0].to_ascii_uppercase() as char, ""));
            } else if bytes[1] == b'/' {
                return Some((bytes[0].to_ascii_uppercase() as char, &rest[2..]));
            }
        }
    }
    // Check /<drive>(/...)? where drive exists on Windows (or any single ASCII letter followed by / or end)
    let rest = &s[1..];
    let bytes = rest.as_bytes();
    if !bytes.is_empty() && bytes[0].is_ascii_alphabetic() {
        let drive = bytes[0].to_ascii_uppercase() as char;
        if bytes.len() == 1 {
            // Only treat bare `/x` as a drive if `X:\` exists on disk so flags like `/s` aren't misread.
            if drive_exists(drive) {
                return Some((drive, ""));
            }
        } else if bytes[1] == b'/' {
            // Treat `/c/...` as drive path if drive exists (or standard c/d/e etc.)
            if drive_exists(drive) {
                return Some((drive, &rest[2..]));
            }
        }
    }
    None
}

pub fn drive_exists(drive: char) -> bool {
    let root = format!("{}:\\", drive.to_ascii_uppercase());
    Path::new(&root).exists()
}

/// Converts a Windows `Path` (e.g. `C:\Users\me\foo`) into a Linux-style path (`/c/Users/me/foo`).
pub fn to_linux_path(p: &Path) -> String {
    let raw = p.to_string_lossy();
    let normalized = raw.replace('\\', "/");

    // Strip extended-length prefix \\?\
    let normalized = normalized
        .strip_prefix("//?/")
        .unwrap_or(&normalized);

    let bytes = normalized.as_bytes();
    if bytes.len() >= 2 && bytes[0].is_ascii_alphabetic() && bytes[1] == b':' {
        let drive = (bytes[0] as char).to_ascii_lowercase();
        let tail = normalized[2..].trim_start_matches('/');
        if tail.is_empty() {
            format!("/{drive}")
        } else {
            format!("/{drive}/{tail}")
        }
    } else {
        normalized.to_string()
    }
}

/// Formats a Windows path for the prompt, replacing `$HOME` prefix with `~`.
pub fn format_prompt_path(cwd: &Path, home: &Path) -> String {
    let cwd_l = to_linux_path(cwd);
    let home_l = to_linux_path(home);
    if cwd_l.eq_ignore_ascii_case(&home_l) {
        "~".to_string()
    } else if cwd_l.len() > home_l.len()
        && cwd_l[..home_l.len()].eq_ignore_ascii_case(&home_l)
        && cwd_l.as_bytes()[home_l.len()] == b'/'
    {
        format!("~{}", &cwd_l[home_l.len()..])
    } else {
        cwd_l
    }
}

/// Expands leading `~` or `~/...` against `home`.
pub fn expand_tilde(input: &str, home: &str) -> String {
    if input == "~" {
        return home.to_string();
    }
    if let Some(rest) = input.strip_prefix("~/").or_else(|| input.strip_prefix("~\\")) {
        let h = home.trim_end_matches(['/', '\\']);
        return format!("{}/{}", h, rest);
    }
    input.to_string()
}

/// Normalizes a Windows `PathBuf` lexically (resolves `.` and `..` without requiring existence).
pub fn normalize_path(path: &Path) -> PathBuf {
    let mut out = PathBuf::new();
    for comp in path.components() {
        match comp {
            Component::Prefix(p) => out.push(p.as_os_str()),
            Component::RootDir => out.push(comp.as_os_str()),
            Component::CurDir => {}
            Component::ParentDir => {
                if !out.pop() {
                    // keep root if at root
                }
            }
            Component::Normal(c) => out.push(c),
        }
    }
    out
}

/// Resolves a user-supplied Linux or Windows path relative to `cwd` and `home` into a Windows `PathBuf`.
pub fn to_windows_path(input: &str, cwd: &Path, home: &str) -> PathBuf {
    if input.is_empty() {
        return cwd.to_path_buf();
    }
    let expanded = expand_tilde(input, home);

    // Special virtual device paths
    if expanded == "/dev/null" {
        return PathBuf::from("NUL");
    }

    // /c/... or /mnt/c/...
    if let Some((drive, tail)) = parse_linux_drive_path(&expanded) {
        let win_tail = tail.replace('/', "\\");
        let p = if win_tail.is_empty() {
            format!("{}:\\", drive)
        } else {
            format!("{}:\\{}", drive, win_tail)
        };
        return normalize_path(Path::new(&p));
    }

    // Windows drive path C:\... or C:/...
    if is_windows_drive_path(&expanded) {
        let win = expanded.replace('/', "\\");
        let win = if win.len() == 2 {
            format!("{}\\", win)
        } else {
            win
        };
        return normalize_path(Path::new(&win));
    }

    // Rooted POSIX path `/` maps to root of current drive
    if let Some(rest) = expanded.strip_prefix('/') {
        let cwd_s = cwd.to_string_lossy();
        let drive = if cwd_s.len() >= 2 && cwd_s.as_bytes()[1] == b':' {
            cwd_s.chars().next().unwrap_or('C').to_ascii_uppercase()
        } else {
            'C'
        };
        let win_tail = rest.replace('/', "\\");
        let p = format!("{}:\\{}", drive, win_tail);
        return normalize_path(Path::new(&p));
    }

    // Relative path
    let rel = expanded.replace('/', "\\");
    normalize_path(&cwd.join(rel))
}

/// Translates a path argument when invoking an external Windows executable (Tier 3 fallback).
/// Converts `/c/...`, `/mnt/c/...`, and `~/...` without mangling Windows flags like `/s` or `/v`.
pub fn translate_arg_for_external(arg: &str, home: &str) -> String {
    if arg == "~" || arg.starts_with("~/") {
        let expanded = expand_tilde(arg, home);
        return expanded.replace('/', "\\");
    }
    if let Some((drive, tail)) = parse_linux_drive_path(arg) {
        // Avoid converting single-letter Windows flags like `/c` when invoking `cmd /c`!
        if !arg.starts_with("/mnt/") && arg.len() == 2 {
            return arg.to_string();
        }
        let win_tail = tail.replace('/', "\\");
        return if win_tail.is_empty() {
            format!("{}:\\", drive)
        } else {
            format!("{}:\\{}", drive, win_tail)
        };
    }
    arg.to_string()
}

/// Returns true if an unquoted string contains glob metacharacters `*`, `?`, or `[`.
pub fn has_glob_meta(s: &str) -> bool {
    s.contains('*') || s.contains('?') || s.contains('[')
}

/// Matches a filename/segment against a shell glob pattern (case-insensitive on Windows).
/// Supports `*`, `?`, and `[...]` character classes (including `[!a-z]` and `[^a-z]`).
pub fn glob_match(pattern: &str, text: &str, case_insensitive: bool) -> bool {
    let p: Vec<char> = if case_insensitive {
        pattern.to_lowercase().chars().collect()
    } else {
        pattern.chars().collect()
    };
    let t: Vec<char> = if case_insensitive {
        text.to_lowercase().chars().collect()
    } else {
        text.chars().collect()
    };
    glob_match_inner(&p, &t)
}

fn glob_match_inner(p: &[char], t: &[char]) -> bool {
    let (mut pi, mut ti) = (0usize, 0usize);
    let mut star_pi: Option<usize> = None;
    let mut star_ti: usize = 0;

    while ti < t.len() {
        if pi < p.len() {
            match p[pi] {
                '?' => {
                    pi += 1;
                    ti += 1;
                    continue;
                }
                '*' => {
                    star_pi = Some(pi);
                    star_ti = ti;
                    pi += 1;
                    continue;
                }
                '[' => {
                    if let Some((matched, next_pi)) = match_char_class(&p[pi..], t[ti]) {
                        if matched {
                            pi += next_pi;
                            ti += 1;
                            continue;
                        }
                    } else if p[pi] == t[ti] {
                        pi += 1;
                        ti += 1;
                        continue;
                    }
                }
                c if c == t[ti] => {
                    pi += 1;
                    ti += 1;
                    continue;
                }
                _ => {}
            }
        }
        if let Some(sp) = star_pi {
            star_ti += 1;
            ti = star_ti;
            pi = sp + 1;
        } else {
            return false;
        }
    }

    while pi < p.len() && p[pi] == '*' {
        pi += 1;
    }
    pi == p.len()
}

/// Parses a `[...]` class at the start of `p`. Returns `Some((matched, consumed_chars))`
/// or `None` if unclosed `[`.
fn match_char_class(p: &[char], ch: char) -> Option<(bool, usize)> {
    if p.len() < 2 || p[0] != '[' {
        return None;
    }
    let mut i = 1;
    let negate = if p[i] == '!' || p[i] == '^' {
        i += 1;
        true
    } else {
        false
    };
    let mut matched = false;
    let start = i;
    while i < p.len() {
        if p[i] == ']' && i > start {
            return Some((if negate { !matched } else { matched }, i + 1));
        }
        if i + 2 < p.len() && p[i + 1] == '-' && p[i + 2] != ']' {
            if ch >= p[i] && ch <= p[i + 2] {
                matched = true;
            }
            i += 3;
        } else {
            if ch == p[i] {
                matched = true;
            }
            i += 1;
        }
    }
    None
}

/// Expands a shell glob pattern relative to `cwd` and `home`.
/// Returns sorted Linux-style (or relative, matching input style) paths.
/// If nothing matches, returns the original pattern unchanged (standard Bash behavior).
pub fn expand_glob(pattern: &str, cwd: &Path, home: &str) -> Vec<String> {
    if !has_glob_meta(pattern) {
        return vec![pattern.to_string()];
    }

    let expanded_tilde = expand_tilde(pattern, home);
    let normalized_pat = expanded_tilde.replace('\\', "/");

    // Determine base dir and relative pattern segments
    let (base_dir, prefix_str, pat_tail) = if let Some((drive, tail)) = parse_linux_drive_path(&normalized_pat) {
        let base = PathBuf::from(format!("{}:\\", drive));
        let prefix = if normalized_pat.starts_with("/mnt/") {
            format!("/mnt/{}/", drive.to_ascii_lowercase())
        } else {
            format!("/{}/", drive.to_ascii_lowercase())
        };
        (base, prefix, tail.to_string())
    } else if is_windows_drive_path(&normalized_pat) {
        let drive = normalized_pat.chars().next().unwrap().to_ascii_lowercase();
        let base = PathBuf::from(format!("{}:\\", drive.to_ascii_uppercase()));
        let tail = normalized_pat[2..].trim_start_matches('/').to_string();
        (base, format!("/{}/", drive), tail)
    } else if let Some(tail) = normalized_pat.strip_prefix('/') {
        let cwd_s = cwd.to_string_lossy();
        let drive = cwd_s.chars().next().unwrap_or('C').to_ascii_uppercase();
        (PathBuf::from(format!("{}:\\", drive)), "/".to_string(), tail.to_string())
    } else {
        (cwd.to_path_buf(), String::new(), normalized_pat.clone())
    };

    let segments: Vec<&str> = pat_tail.split('/').filter(|s| !s.is_empty()).collect();
    if segments.is_empty() {
        return vec![pattern.to_string()];
    }

    let mut results = Vec::new();
    collect_glob(&base_dir, &prefix_str, &segments, 0, &mut results);

    if results.is_empty() {
        vec![pattern.to_string()]
    } else {
        results.sort_by_key(|a| a.to_lowercase());
        results
    }
}

fn collect_glob(
    dir: &Path,
    display_prefix: &str,
    segments: &[&str],
    idx: usize,
    out: &mut Vec<String>,
) {
    if idx >= segments.len() {
        return;
    }
    let seg = segments[idx];
    let is_last = idx + 1 == segments.len();

    if !has_glob_meta(seg) {
        let next_path = dir.join(seg);
        if next_path.exists() {
            let next_display = if display_prefix.is_empty() || display_prefix.ends_with('/') {
                format!("{}{}", display_prefix, seg)
            } else {
                format!("{}/{}", display_prefix, seg)
            };
            if is_last {
                out.push(next_display);
            } else if next_path.is_dir() {
                collect_glob(&next_path, &next_display, segments, idx + 1, out);
            }
        }
        return;
    }

    let match_hidden = seg.starts_with('.');
    let Ok(entries) = std::fs::read_dir(dir) else {
        return;
    };

    for entry in entries.flatten() {
        let name = entry.file_name().to_string_lossy().to_string();
        if name.starts_with('.') && !match_hidden {
            continue;
        }
        if glob_match(seg, &name, true) {
            let next_path = entry.path();
            let next_display = if display_prefix.is_empty() || display_prefix.ends_with('/') {
                format!("{}{}", display_prefix, name)
            } else {
                format!("{}/{}", display_prefix, name)
            };
            if is_last {
                out.push(next_display);
            } else if next_path.is_dir() {
                collect_glob(&next_path, &next_display, segments, idx + 1, out);
            }
        }
    }
}
