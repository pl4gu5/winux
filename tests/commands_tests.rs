use std::fs;
use std::io::Cursor;
use std::path::PathBuf;
use std::sync::atomic::AtomicBool;
use std::sync::Arc;

use winux::exec::eval::eval_statements;
use winux::parser::parse;
use winux::state::ShellState;

fn run_in_dir(dir: &std::path::Path, script: &str) -> (i32, String, String) {
    let mut state = ShellState::new(false);
    state.cwd = dir.to_path_buf();
    state.color_enabled = false;
    let stmts = parse(script).expect("parse failed");
    let mut stdin = Cursor::new(Vec::<u8>::new());
    let mut stdout = Vec::<u8>::new();
    let mut stderr = Vec::<u8>::new();
    let cancel = Arc::new(AtomicBool::new(false));
    let code = eval_statements(&stmts, &mut state, &mut stdin, &mut stdout, &mut stderr, &cancel, false);
    (
        code,
        String::from_utf8_lossy(&stdout).replace("\r\n", "\n"),
        String::from_utf8_lossy(&stderr).replace("\r\n", "\n"),
    )
}

fn make_temp_dir(name: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("winux_test_{}_{}", name, std::process::id()));
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(&dir).unwrap();
    dir
}

#[test]
fn fs_commands_lifecycle() {
    let dir = make_temp_dir("fs");
    let (code, _, _) = run_in_dir(&dir, "mkdir -p a/b/c && touch a/hello.txt a/.hidden");
    assert_eq!(code, 0);

    let (code, out, _) = run_in_dir(&dir, "ls -a a");
    assert_eq!(code, 0);
    assert!(out.contains(".hidden"));
    assert!(out.contains("hello.txt"));
    assert!(out.contains("."));
    assert!(out.contains(".."));

    let (code, out, _) = run_in_dir(&dir, "ls -l a/hello.txt");
    assert_eq!(code, 0);
    assert!(out.contains("-rw-"));

    let (_, _, err) = run_in_dir(&dir, "ls nonexistent");
    assert!(err.contains("ls: cannot access 'nonexistent': No such file or directory"));

    let (code, _, _) = run_in_dir(&dir, "cp -r a a_copy && mv a_copy/hello.txt a_copy/renamed.txt");
    assert_eq!(code, 0);
    assert!(dir.join("a_copy/renamed.txt").exists());

    let (code, out, _) = run_in_dir(&dir, "find a_copy -name '*.txt'");
    assert_eq!(code, 0);
    assert!(out.contains("renamed.txt"));

    let (code, _, _) = run_in_dir(&dir, "rm -rf a a_copy");
    assert_eq!(code, 0);
    assert!(!dir.join("a").exists());
    assert!(!dir.join("a_copy").exists());

    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn text_commands_and_pipes() {
    let dir = make_temp_dir("text");
    fs::write(
        dir.join("sample.txt"),
        "alpha 10\nbeta 2\nERROR critical\nalpha 10\ngamma 30\nerror minor\n",
    )
    .unwrap();

    // cat | grep -i | wc -l
    let (code, out, _) = run_in_dir(&dir, "cat sample.txt | grep -i error | wc -l");
    assert_eq!(code, 0);
    assert_eq!(out.trim(), "2");

    // grep -n -v
    let (code, out, _) = run_in_dir(&dir, "grep -n -v -i error sample.txt");
    assert_eq!(code, 0);
    assert!(out.contains("1:alpha 10"));

    // head & tail
    let (_, out, _) = run_in_dir(&dir, "head -n 2 sample.txt");
    assert_eq!(out, "alpha 10\nbeta 2\n");
    let (_, out, _) = run_in_dir(&dir, "tail -n 1 sample.txt");
    assert_eq!(out, "error minor\n");

    // sort | uniq -c
    let (_, out, _) = run_in_dir(&dir, "sort sample.txt | uniq -c | grep alpha");
    assert!(out.trim().starts_with("2 alpha 10"));

    // cut & tr
    let (_, out, _) = run_in_dir(&dir, "echo 'a:b:c' | cut -d : -f 2");
    assert_eq!(out, "b\n");
    let (_, out, _) = run_in_dir(&dir, "echo 'hello' | tr a-z A-Z");
    assert_eq!(out, "HELLO\n");

    // sed
    let (_, out, _) = run_in_dir(&dir, "echo 'foo bar foo' | sed 's/foo/baz/g'");
    assert_eq!(out, "baz bar baz\n");

    // awk
    let (_, out, _) = run_in_dir(&dir, "echo 'alice 42 engineer' | awk '{print $1, $3}'");
    assert_eq!(out, "alice engineer\n");

    // diff
    fs::write(dir.join("d1.txt"), "line1\nline2\n").unwrap();
    fs::write(dir.join("d2.txt"), "line1\nlineX\n").unwrap();
    let (code, out, _) = run_in_dir(&dir, "diff -u d1.txt d2.txt");
    assert_eq!(code, 1);
    assert!(out.contains("-line2"));
    assert!(out.contains("+lineX"));

    let (code, _, _) = run_in_dir(&dir, "diff d1.txt d1.txt");
    assert_eq!(code, 0);

    // tee
    let (code, out, _) = run_in_dir(&dir, "echo 'teed!' | tee tee_out.txt");
    assert_eq!(code, 0);
    assert_eq!(out, "teed!\n");
    assert_eq!(fs::read_to_string(dir.join("tee_out.txt")).unwrap(), "teed!\n");

    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn path_util_and_sys_commands() {
    let dir = make_temp_dir("sys");
    let (_, out, _) = run_in_dir(&dir, "basename /c/foo/bar.txt .txt");
    assert_eq!(out, "bar\n");
    let (_, out, _) = run_in_dir(&dir, "dirname /c/foo/bar.txt");
    assert_eq!(out, "/c/foo\n");

    let (code, out, _) = run_in_dir(&dir, "uname -s");
    assert_eq!(code, 0);
    assert_eq!(out.trim(), "Windows_NT");

    let (code, out, _) = run_in_dir(&dir, "whoami");
    assert_eq!(code, 0);
    assert!(!out.trim().is_empty());

    let (code, out, _) = run_in_dir(&dir, "hostname");
    assert_eq!(code, 0);
    assert!(!out.trim().is_empty());

    let (code, out, _) = run_in_dir(&dir, "df -h");
    assert_eq!(code, 0);
    assert!(out.contains("Filesystem"));

    let (code, out, _) = run_in_dir(&dir, "free -h");
    assert_eq!(code, 0);
    assert!(out.contains("Mem:"));

    let (code, out, _) = run_in_dir(&dir, "ps");
    assert_eq!(code, 0);
    assert!(out.contains("PID"));

    let (code, out, _) = run_in_dir(&dir, "man ls");
    assert_eq!(code, 0);
    assert!(out.contains("Usage: ls"));

    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn archive_roundtrip_tar_and_zip() {
    let dir = make_temp_dir("arch");
    fs::write(dir.join("note.txt"), "archive content").unwrap();

    // tar.gz roundtrip
    let (code, _, _) = run_in_dir(&dir, "tar -czf pack.tar.gz note.txt");
    assert_eq!(code, 0);
    let (code, out, _) = run_in_dir(&dir, "tar -tzf pack.tar.gz");
    assert_eq!(code, 0);
    assert!(out.contains("note.txt"));
    fs::create_dir_all(dir.join("out_tar")).unwrap();
    let (code, _, _) = run_in_dir(&dir, "tar -xzf pack.tar.gz -C out_tar");
    assert_eq!(code, 0);
    assert_eq!(fs::read_to_string(dir.join("out_tar/note.txt")).unwrap(), "archive content");

    // zip/unzip roundtrip
    let (code, _, _) = run_in_dir(&dir, "zip -q pack.zip note.txt");
    assert_eq!(code, 0);
    let (code, out, _) = run_in_dir(&dir, "unzip -l pack.zip");
    assert_eq!(code, 0);
    assert!(out.contains("note.txt"));
    let (code, _, _) = run_in_dir(&dir, "unzip -q pack.zip -d out_zip");
    assert_eq!(code, 0);
    assert_eq!(fs::read_to_string(dir.join("out_zip/note.txt")).unwrap(), "archive content");

    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn scripting_vars_and_control_flow() {
    let dir = make_temp_dir("script");
    let script = r#"
        NAME=winux
        echo "hello $NAME"
        echo "len=${#NAME}"
        RESULT=$(echo nested)
        echo "res=$RESULT"
        if [ "$NAME" = "winux" ]; then echo matched; else echo nope; fi
        for i in one two three; do echo "item:$i"; done
        say() { echo "hi $1"; }
        say world
    "#;
    let (code, out, _) = run_in_dir(&dir, script);
    assert_eq!(code, 0);
    assert!(out.contains("hello winux"));
    assert!(out.contains("len=5"));
    assert!(out.contains("res=nested"));
    assert!(out.contains("matched"));
    assert!(out.contains("item:one"));
    assert!(out.contains("item:three"));
    assert!(out.contains("hi world"));

    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn exit_codes_and_redirections_and_fallback() {
    let dir = make_temp_dir("exit");
    let (code, out, _) = run_in_dir(&dir, "false || echo recovered");
    assert_eq!(code, 0);
    assert_eq!(out, "recovered\n");

    let (code, out, _) = run_in_dir(&dir, "true && echo ok; echo $?");
    assert_eq!(code, 0);
    assert_eq!(out, "ok\n0\n");

    let (code, _, err) = run_in_dir(&dir, "nonexistent_cmd_xyz_123");
    assert_eq!(code, 127);
    assert!(err.contains("bash: nonexistent_cmd_xyz_123: command not found"));

    let (code, _, _) = run_in_dir(&dir, "echo line1 > r.txt && echo line2 >> r.txt");
    assert_eq!(code, 0);
    assert_eq!(fs::read_to_string(dir.join("r.txt")).unwrap(), "line1\nline2\n");

    let (code, out, _) = run_in_dir(&dir, "cat < r.txt | wc -l");
    assert_eq!(code, 0);
    assert_eq!(out.trim(), "2");

    // chmod toggles read-only quietly without noisy warnings
    let (code, _, err) = run_in_dir(&dir, "chmod 444 r.txt");
    assert_eq!(code, 0);
    assert!(err.is_empty());
    assert!(fs::metadata(dir.join("r.txt")).unwrap().permissions().readonly());

    let (code, out, err) = run_in_dir(&dir, "chmod -v 644 r.txt");
    assert_eq!(code, 0);
    assert!(err.is_empty());
    assert!(out.contains("writable"));
    assert!(!fs::metadata(dir.join("r.txt")).unwrap().permissions().readonly());

    // chown handles missing files cleanly and never prints the old boilerplate banner
    let (code, _, err) = run_in_dir(&dir, "chown nobody nonexistent_owner_target.txt");
    assert_eq!(code, 1);
    assert!(err.contains("No such file or directory"));
    assert!(!err.contains("warning: Unix ownership semantics"));

    // stderr redirection (2> and 2>&1)
    let (_, out, err) = run_in_dir(&dir, "ls missing_file_xyz 2> err.txt");
    assert!(out.is_empty());
    assert!(err.is_empty());
    assert!(fs::read_to_string(dir.join("err.txt")).unwrap().contains("No such file or directory"));

    let (_, out, _) = run_in_dir(&dir, "ls missing_file_xyz 2>&1");
    assert!(out.contains("No such file or directory"));

    // type & which & xargs
    let (_, out, _) = run_in_dir(&dir, "type cd && type ls && which grep");
    assert!(out.contains("shell builtin"));
    assert!(out.contains("winux native command"));
    assert!(out.contains("/usr/bin/grep"));

    let (_, out, _) = run_in_dir(&dir, "echo 'one two three' | xargs -n 1 echo");
    assert_eq!(out, "one\ntwo\nthree\n");

    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn new_commands_rename_file_mount_realpath_printf() {
    let dir = make_temp_dir("new_cmds");
    fs::write(dir.join("foo.txt"), "hello world\n").unwrap();

    // file
    let (code, out, _) = run_in_dir(&dir, "file foo.txt");
    assert_eq!(code, 0);
    assert!(out.contains("ASCII text"));

    // realpath
    let (code, out, _) = run_in_dir(&dir, "realpath foo.txt");
    assert_eq!(code, 0);
    assert!(out.trim().ends_with("/foo.txt"));
    assert!(out.trim().starts_with('/'));

    // mount
    let (code, out, _) = run_in_dir(&dir, "mount");
    assert_eq!(code, 0);
    assert!(out.contains(" on /"));
    assert!(out.contains(" type "));

    // rename (util-linux and perl style)
    let (code, _, _) = run_in_dir(&dir, "rename foo bar foo.txt");
    assert_eq!(code, 0);
    assert!(dir.join("bar.txt").exists());
    let (code, _, _) = run_in_dir(&dir, "rename 's/bar/baz/' bar.txt");
    assert_eq!(code, 0);
    assert!(dir.join("baz.txt").exists());

    // printf
    let (code, out, _) = run_in_dir(&dir, "printf '%s=%03d (%.2f)\\n' score 7 3.14159");
    assert_eq!(code, 0);
    assert_eq!(out, "score=007 (3.14)\n");

    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn find_on_path_prefers_pathext_over_extensionless_script() {
    let dir = make_temp_dir("pathext");
    // Simulate VS Code's bin folder: extensionless POSIX script `code` + Windows `code.cmd`
    fs::write(dir.join("code"), "#!/usr/bin/env sh\necho posix\n").unwrap();
    fs::write(dir.join("code.cmd"), "@echo off\r\necho windows\r\n").unwrap();

    let mut env = std::collections::BTreeMap::new();
    env.insert("PATH".to_string(), winux::path::to_linux_path(&dir));
    env.insert("PATHEXT".to_string(), ".COM;.EXE;.BAT;.CMD".to_string());

    let resolved = winux::exec::dispatch::find_on_path("code", &env, &dir, "/c").unwrap();
    assert_eq!(
        resolved.extension().and_then(|s| s.to_str()).unwrap().to_lowercase(),
        "cmd"
    );

    // An extensionless non-PE script alone must NOT be picked up as a Windows executable
    fs::remove_file(dir.join("code.cmd")).unwrap();
    assert!(winux::exec::dispatch::find_on_path("code", &env, &dir, "/c").is_none());

    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn apt_help_and_package_aliases() {
    let dir = make_temp_dir("apt");
    let (code, out, _) = run_in_dir(&dir, "apt --help");
    assert_eq!(code, 0);
    assert!(out.contains("winget"));
    assert!(out.contains("scoop"));
    assert!(out.contains("Detected backends:"));

    assert_eq!(
        winux::commands::sys::apt::lookup_package_alias("nano"),
        Some(("GNU.Nano", "nano"))
    );
    assert_eq!(
        winux::commands::sys::apt::lookup_package_alias("jq"),
        Some(("jqlang.jq", "jq"))
    );
    assert_eq!(
        winux::commands::sys::apt::lookup_package_alias("ripgrep"),
        Some(("BurntSushi.ripgrep.MSVC", "ripgrep"))
    );

    let (code, out, _) = run_in_dir(&dir, "apt clean");
    assert_eq!(code, 0);
    assert!(out.contains("Nothing to clean"));

    for editor in ["nano", "vim", "gedit"] {
        let (code, out, _) = run_in_dir(&dir, &format!("{} --help", editor));
        assert_eq!(code, 0);
        assert!(out.contains("Notepad"), "{} --help should mention Notepad", editor);
    }

    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn bare_interactive_stdin_commands_print_usage_instead_of_hanging() {
    let dir = std::env::temp_dir();
    let mappings = Arc::new(winux::mappings::MappingTable::load_default());
    for name in ["tail", "wc", "head", "sort", "uniq", "tee", "xargs", "cat", "tr"] {
        let func = winux::commands::lookup(name).unwrap();
        let mut stdin = Cursor::new(Vec::<u8>::new());
        let mut stdout = Vec::new();
        let mut stderr = Vec::new();
        let mut ctx = winux::commands::CommandContext {
            stdin: &mut stdin,
            stdout: &mut stdout,
            stderr: &mut stderr,
            cwd: dir.clone(),
            env: std::collections::BTreeMap::new(),
            cancel: Arc::new(AtomicBool::new(false)),
            color: false,
            stdout_is_tty: true,
            stdin_is_tty: true,
            has_piped_stdin: false,
            direct_console: true,
            mappings: mappings.clone(),
        };
        let code = func(&[], &mut ctx);
        assert_eq!(code, 0, "{} should exit 0 with usage", name);
        let out = String::from_utf8_lossy(&stdout);
        assert!(out.contains("Usage:"), "{} should print Usage:", name);
    }
}
