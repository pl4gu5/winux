use std::collections::BTreeMap;
use std::io::Write;

pub fn run_env(
    args: &[String],
    env: &BTreeMap<String, String>,
    stdout: &mut dyn Write,
    _stderr: &mut dyn Write,
) -> i32 {
    if args.iter().any(|a| a == "--help") {
        let _ = writeln!(stdout, "Usage: env [-i] [-u NAME] [NAME=VALUE ...]\nDisplay the environment.");
        return 0;
    }
    let mut map = if args.iter().any(|a| a == "-i") {
        BTreeMap::new()
    } else {
        env.clone()
    };
    let mut i = 0;
    while i < args.len() {
        if args[i] == "-i" {
            i += 1;
            continue;
        }
        if args[i] == "-u" && i + 1 < args.len() {
            map.remove(&args[i + 1]);
            i += 2;
            continue;
        }
        if let Some((k, v)) = args[i].split_once('=') {
            map.insert(k.to_string(), v.to_string());
        }
        i += 1;
    }
    for (k, v) in &map {
        if writeln!(stdout, "{}={}", k, v).is_err() {
            break;
        }
    }
    0
}
