use std::io::Write;

use crate::exec::jobs;
use crate::state::ShellState;

pub fn run_jobs(args: &[String], state: &mut ShellState, stdout: &mut dyn Write) -> i32 {
    if args.iter().any(|a| a == "--help") {
        let _ = writeln!(stdout, "Usage: jobs\nDisplay status of background jobs.");
        return 0;
    }
    jobs::list_jobs(state, stdout)
}

pub fn run_fg(args: &[String], state: &mut ShellState, stderr: &mut dyn Write) -> i32 {
    if args.iter().any(|a| a == "--help") {
        let _ = writeln!(stderr, "Usage: fg [job_spec]\nMove job to the foreground.");
        return 0;
    }
    jobs::fg_job(state, args, stderr)
}

pub fn run_bg(args: &[String], state: &mut ShellState, stdout: &mut dyn Write, stderr: &mut dyn Write) -> i32 {
    if args.iter().any(|a| a == "--help") {
        let _ = writeln!(stdout, "Usage: bg [job_spec]\nResume job in the background.");
        return 0;
    }
    jobs::bg_job(state, args, stdout, stderr)
}
