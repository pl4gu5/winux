use std::io::Write;
use std::path::Path;

use crate::path::to_windows_path;

/// Implements POSIX `test` and `[ ... ]` for scripting conditions.
pub fn run_test(cmd: &str, args: &[String], stderr: &mut dyn Write, cwd: &Path, home: &str) -> i32 {
    let slice = if cmd == "[" {
        if args.last().map(|s| s.as_str()) != Some("]") {
            let _ = writeln!(stderr, "bash: [: missing `]'");
            return 2;
        }
        &args[..args.len() - 1]
    } else {
        args
    };

    match eval_expr(slice, cwd, home) {
        Ok(true) => 0,
        Ok(false) => 1,
        Err(e) => {
            let _ = writeln!(stderr, "bash: {}: {}", cmd, e);
            2
        }
    }
}

fn eval_expr(args: &[String], cwd: &Path, home: &str) -> Result<bool, String> {
    if args.is_empty() {
        return Ok(false);
    }

    // Handle -o (OR) lowest precedence
    if let Some(pos) = args.iter().position(|a| a == "-o") {
        let left = eval_expr(&args[..pos], cwd, home)?;
        let right = eval_expr(&args[pos + 1..], cwd, home)?;
        return Ok(left || right);
    }

    // Handle -a (AND)
    if let Some(pos) = args.iter().position(|a| a == "-a") {
        let left = eval_expr(&args[..pos], cwd, home)?;
        let right = eval_expr(&args[pos + 1..], cwd, home)?;
        return Ok(left && right);
    }

    // Handle negation `!`
    if args[0] == "!" {
        return Ok(!eval_expr(&args[1..], cwd, home)?);
    }

    // Handle parentheses
    if args[0] == "(" && args.last().map(|s| s.as_str()) == Some(")") {
        return eval_expr(&args[1..args.len() - 1], cwd, home);
    }

    match args.len() {
        1 => Ok(!args[0].is_empty()),
        2 => eval_unary(&args[0], &args[1], cwd, home),
        3 => eval_binary(&args[0], &args[1], &args[2]),
        _ => Err(format!("too many arguments: {}", args.join(" "))),
    }
}

fn eval_unary(op: &str, val: &str, cwd: &Path, home: &str) -> Result<bool, String> {
    let path = to_windows_path(val, cwd, home);
    match op {
        "-z" => Ok(val.is_empty()),
        "-n" => Ok(!val.is_empty()),
        "-e" => Ok(path.exists()),
        "-f" => Ok(path.is_file()),
        "-d" => Ok(path.is_dir()),
        "-L" | "-h" => Ok(std::fs::symlink_metadata(&path)
            .map(|m| m.file_type().is_symlink())
            .unwrap_or(false)),
        "-r" => Ok(path.exists()),
        "-w" => Ok(std::fs::metadata(&path)
            .map(|m| !m.permissions().readonly())
            .unwrap_or(false)),
        "-x" => {
            let ext = path.extension().and_then(|s| s.to_str()).unwrap_or("").to_lowercase();
            Ok(path.is_file() && matches!(ext.as_str(), "exe" | "cmd" | "bat" | "com" | "ps1" | "sh"))
        }
        "-s" => Ok(std::fs::metadata(&path).map(|m| m.len() > 0).unwrap_or(false)),
        _ => Err(format!("unary operator expected: {}", op)),
    }
}

fn eval_binary(a: &str, op: &str, b: &str) -> Result<bool, String> {
    match op {
        "=" | "==" => Ok(a == b),
        "!=" => Ok(a != b),
        "<" => Ok(a < b),
        ">" => Ok(a > b),
        "-eq" => Ok(parse_i64(a)? == parse_i64(b)?),
        "-ne" => Ok(parse_i64(a)? != parse_i64(b)?),
        "-lt" => Ok(parse_i64(a)? < parse_i64(b)?),
        "-le" => Ok(parse_i64(a)? <= parse_i64(b)?),
        "-gt" => Ok(parse_i64(a)? > parse_i64(b)?),
        "-ge" => Ok(parse_i64(a)? >= parse_i64(b)?),
        _ => Err(format!("binary operator expected: {}", op)),
    }
}

fn parse_i64(s: &str) -> Result<i64, String> {
    s.trim()
        .parse::<i64>()
        .map_err(|_| format!("integer expression expected: {}", s))
}
