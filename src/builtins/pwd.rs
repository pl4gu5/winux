use std::io::Write;
use std::path::Path;

use crate::path::to_linux_path;

pub fn run_pwd(args: &[String], cwd: &Path, stdout: &mut dyn Write, stderr: &mut dyn Write) -> i32 {
    if args.iter().any(|a| a == "--help") {
        let _ = writeln!(stdout, "Usage: pwd [-LP]\nPrint the name of the current working directory.");
        return 0;
    }
    let mut _physical = false;
    for arg in args {
        match arg.as_str() {
            "-P" | "--physical" => _physical = true,
            "-L" | "--logical" => _physical = false,
            _ if arg.starts_with('-') => {
                let _ = writeln!(stderr, "pwd: invalid option -- '{}'", &arg[1..]);
                return 2;
            }
            _ => {}
        }
    }
    let _ = writeln!(stdout, "{}", to_linux_path(cwd));
    0
}
