use std::process::Command;

fn winux_bin() -> &'static str {
    env!("CARGO_BIN_EXE_winux")
}

#[test]
fn cli_flag_c_executes_pipeline() {
    let out = Command::new(winux_bin())
        .args(["-c", "echo -e 'alpha\\nbeta\\ngamma' | grep beta"])
        .output()
        .expect("failed to execute winux");
    assert!(out.status.success());
    let stdout = String::from_utf8_lossy(&out.stdout).replace("\r\n", "\n");
    assert_eq!(stdout, "beta\n");
}

#[test]
fn cli_unknown_command_returns_127() {
    let out = Command::new(winux_bin())
        .args(["-c", "definitely_not_a_real_command_999"])
        .output()
        .expect("failed to execute winux");
    assert_eq!(out.status.code(), Some(127));
    let stderr = String::from_utf8_lossy(&out.stderr);
    assert!(stderr.contains("bash: definitely_not_a_real_command_999: command not found"));
}

#[test]
fn cli_runs_sh_script_file() {
    let dir = std::env::temp_dir().join(format!("winux_cli_{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    let script = dir.join("test.sh");
    std::fs::write(&script, "#!/bin/sh\necho \"arg1=$1\"\nfor x in a b; do echo $x; done\n").unwrap();

    let out = Command::new(winux_bin())
        .arg(script.to_str().unwrap())
        .arg("hello")
        .output()
        .expect("failed to execute winux script");
    assert!(out.status.success());
    let stdout = String::from_utf8_lossy(&out.stdout).replace("\r\n", "\n");
    assert!(stdout.contains("arg1=hello"));
    assert!(stdout.contains("a\nb\n"));

    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn cli_version_and_help() {
    let out = Command::new(winux_bin()).arg("--version").output().unwrap();
    assert!(out.status.success());
    assert!(String::from_utf8_lossy(&out.stdout).starts_with("winux "));

    let out = Command::new(winux_bin()).arg("--help").output().unwrap();
    assert!(out.status.success());
    assert!(String::from_utf8_lossy(&out.stdout).contains("Usage: winux"));
}
