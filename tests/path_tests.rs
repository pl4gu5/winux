use std::path::Path;
use winux::env::{linux_path_to_windows, windows_path_to_linux};
use winux::mappings::MappingTable;
use winux::path::{
    expand_tilde, format_prompt_path, glob_match, to_linux_path, to_windows_path,
    translate_arg_for_external,
};

#[test]
fn win_to_linux_conversion() {
    assert_eq!(to_linux_path(Path::new(r"C:\Users\me\projects")), "/c/Users/me/projects");
    assert_eq!(to_linux_path(Path::new(r"C:\")), "/c");
}

#[test]
fn linux_to_win_conversion() {
    let cwd = Path::new(r"C:\Temp");
    assert_eq!(
        to_windows_path("/c/Users/me", cwd, "/c/Users/me"),
        Path::new(r"C:\Users\me")
    );
    assert_eq!(
        to_windows_path("/mnt/c/Users/me", cwd, "/c/Users/me"),
        Path::new(r"C:\Users\me")
    );
    assert_eq!(
        to_windows_path("~/docs/a b.txt", cwd, "/c/Users/me"),
        Path::new(r"C:\Users\me\docs\a b.txt")
    );
    assert_eq!(
        to_windows_path("../sub/file.rs", Path::new(r"C:\proj\src"), "/c/Users/me"),
        Path::new(r"C:\proj\sub\file.rs")
    );
    assert_eq!(
        to_windows_path(r"C:\Windows\System32", cwd, "/c/Users/me"),
        Path::new(r"C:\Windows\System32")
    );
}

#[test]
fn prompt_path_tilde_formatting() {
    assert_eq!(format_prompt_path(Path::new(r"C:\Users\me"), Path::new(r"C:\Users\me")), "~");
    assert_eq!(
        format_prompt_path(Path::new(r"C:\Users\me\projects"), Path::new(r"C:\Users\me")),
        "~/projects"
    );
    assert_eq!(
        format_prompt_path(Path::new(r"C:\Windows"), Path::new(r"C:\Users\me")),
        "/c/Windows"
    );
}

#[test]
fn tilde_expansion() {
    assert_eq!(expand_tilde("~", "/c/Users/me"), "/c/Users/me");
    assert_eq!(expand_tilde("~/work", "/c/Users/me"), "/c/Users/me/work");
    assert_eq!(expand_tilde("/tmp", "/c/Users/me"), "/tmp");
}

#[test]
fn external_arg_translation_preserves_windows_flags() {
    assert_eq!(translate_arg_for_external("/s", "/c/Users/me"), "/s");
    assert_eq!(translate_arg_for_external("/c", "/c/Users/me"), "/c");
    assert_eq!(translate_arg_for_external("/c/Users/me", "/c/Users/me"), r"C:\Users\me");
    assert_eq!(translate_arg_for_external("/mnt/c/Windows", "/c/Users/me"), r"C:\Windows");
    assert_eq!(translate_arg_for_external("~/file.txt", "/c/Users/me"), r"/c/Users/me/file.txt".replace('/', "\\"));
}

#[test]
fn glob_matching_cases() {
    assert!(glob_match("*.rs", "MAIN.RS", true));
    assert!(!glob_match("*.rs", "MAIN.RS", false));
    assert!(glob_match("file?.txt", "file1.txt", true));
    assert!(glob_match("[a-c]*.log", "beta.log", true));
    assert!(!glob_match("[a-c]*.log", "zeta.log", true));
    assert!(glob_match("[!a-c]*.log", "zeta.log", true));
}

#[test]
fn env_path_roundtrip() {
    let win = r"C:\Windows\System32;C:\Program Files\Git\cmd";
    let linux = windows_path_to_linux(win);
    assert_eq!(linux, "/c/Windows/System32:/c/Program Files/Git/cmd");
    let back = linux_path_to_windows(&linux, Path::new(r"C:\"), "/c/Users/me");
    assert_eq!(back, win);
}

#[test]
fn mappings_table_translates_flags() {
    let table = MappingTable::load_default();
    let (target, args) = table.translate_args("ifconfig", &[]).unwrap();
    assert_eq!(target, "ipconfig");
    assert_eq!(args, vec!["/all"]);

    let (target, args) = table.translate_args("traceroute", &["-n".into(), "8.8.8.8".into()]).unwrap();
    assert_eq!(target, "tracert");
    assert_eq!(args, vec!["-d", "8.8.8.8"]);

    let (target, args) = table.translate_args("ip", &["addr".into()]).unwrap();
    assert_eq!(target, "ipconfig");
    assert_eq!(args, vec!["/all"]);
}
