use std::io::Write;
use std::sync::atomic::Ordering;

use crate::state::ShellState;

pub fn list_jobs(state: &mut ShellState, stdout: &mut dyn Write) -> i32 {
    state.reap_jobs(false);
    for job in &state.jobs {
        let running = !job.done.load(Ordering::SeqCst);
        let status = if running {
            "Running".to_string()
        } else {
            let code = *job.exit_code.lock().unwrap();
            format!("Done ({})", code.unwrap_or(0))
        };
        let _ = writeln!(stdout, "[{}]+  {}\t\t{}", job.id, status, job.command);
    }
    0
}

pub fn fg_job(state: &mut ShellState, args: &[String], stderr: &mut dyn Write) -> i32 {
    let target_id = args
        .first()
        .and_then(|s| s.trim_start_matches('%').parse::<usize>().ok());

    let idx = if let Some(id) = target_id {
        state.jobs.iter().position(|j| j.id == id)
    } else {
        state.jobs.len().checked_sub(1)
    };

    let Some(idx) = idx else {
        let _ = writeln!(stderr, "bash: fg: current: no such job");
        return 1;
    };

    let job = state.jobs.remove(idx);
    let _ = writeln!(stderr, "{}", job.command);
    let handle_opt = job.handle.lock().unwrap().take();
    if let Some(handle) = handle_opt {
        handle.join().unwrap_or(1)
    } else {
        job.exit_code.lock().unwrap().unwrap_or(0)
    }
}

pub fn bg_job(state: &mut ShellState, args: &[String], stdout: &mut dyn Write, stderr: &mut dyn Write) -> i32 {
    let target_id = args
        .first()
        .and_then(|s| s.trim_start_matches('%').parse::<usize>().ok());

    let job = if let Some(id) = target_id {
        state.jobs.iter().find(|j| j.id == id)
    } else {
        state.jobs.last()
    };

    let Some(job) = job else {
        let _ = writeln!(stderr, "bash: bg: current: no such job");
        return 1;
    };
    let _ = writeln!(stdout, "[{}]+ {} &", job.id, job.command);
    0
}
