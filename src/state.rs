use std::collections::{BTreeMap, HashMap, HashSet};
use std::path::PathBuf;
use std::sync::{Arc, Mutex};

use crate::env::{build_initial_env, get_env};
use crate::mappings::MappingTable;
use crate::parser::ast::Statement;
use crate::path::to_windows_path;

/// Background job entry tracked for `jobs`, `fg`, and `bg`.
#[derive(Clone)]
pub struct Job {
    pub id: usize,
    pub command: String,
    pub handle: Arc<Mutex<Option<std::thread::JoinHandle<i32>>>>,
    pub done: Arc<std::sync::atomic::AtomicBool>,
    pub exit_code: Arc<Mutex<Option<i32>>>,
    pub child_pid: Arc<Mutex<Option<u32>>>,
}

/// Shell-defined function.
#[derive(Clone, Debug)]
pub struct ShellFunction {
    pub body: Vec<Statement>,
}

/// Core mutable state of the running shell session.
#[derive(Clone)]
pub struct ShellState {
    pub cwd: PathBuf,
    pub env: BTreeMap<String, String>,
    pub exported: HashSet<String>,
    pub aliases: BTreeMap<String, String>,
    pub functions: HashMap<String, ShellFunction>,
    pub last_status: i32,
    pub positional_args: Vec<String>,
    pub script_name: String,
    pub should_exit: Option<i32>,
    pub history: Vec<String>,
    pub jobs: Vec<Job>,
    pub next_job_id: usize,
    pub mappings: Arc<MappingTable>,
    pub interactive: bool,
    pub option_e: bool, // set -e (exit on error)
    pub option_x: bool, // set -x (trace commands)
    pub option_u: bool, // set -u (error on unset var)
    pub break_level: usize,
    pub continue_level: usize,
    pub return_code: Option<i32>,
    pub color_enabled: bool,
}

impl ShellState {
    pub fn new(interactive: bool) -> Self {
        let cwd = std::env::current_dir().unwrap_or_else(|_| PathBuf::from("C:\\"));
        let env = build_initial_env(&cwd);
        let exported: HashSet<String> = env.keys().cloned().collect();
        let mappings = Arc::new(MappingTable::load_default_and_user(&cwd, env.get("HOME").map(|s| s.as_str()).unwrap_or("/c")));
        let color_enabled = std::env::var("NO_COLOR").is_err() && crate::terminal::is_stdout_tty();

        Self {
            cwd,
            env,
            exported,
            aliases: BTreeMap::new(),
            functions: HashMap::new(),
            last_status: 0,
            positional_args: Vec::new(),
            script_name: "winux".to_string(),
            should_exit: None,
            history: Vec::new(),
            jobs: Vec::new(),
            next_job_id: 1,
            mappings,
            interactive,
            option_e: false,
            option_x: false,
            option_u: false,
            break_level: 0,
            continue_level: 0,
            return_code: None,
            color_enabled,
        }
    }

    pub fn home_linux(&self) -> String {
        get_env(&self.env, "HOME").unwrap_or("/c").to_string()
    }

    pub fn home_windows(&self) -> PathBuf {
        let h = self.home_linux();
        to_windows_path(&h, &self.cwd, &h)
    }

    pub fn user(&self) -> String {
        get_env(&self.env, "USER").unwrap_or("user").to_string()
    }

    pub fn hostname(&self) -> String {
        get_env(&self.env, "HOSTNAME").unwrap_or("windows").to_string()
    }

    pub fn get_var(&self, name: &str) -> Option<String> {
        match name {
            "?" => Some(self.last_status.to_string()),
            "$" => Some(std::process::id().to_string()),
            "#" => Some(self.positional_args.len().to_string()),
            "0" => Some(self.script_name.clone()),
            "@" | "*" => Some(self.positional_args.join(" ")),
            "PWD" => Some(crate::path::to_linux_path(&self.cwd)),
            _ => {
                if let Ok(idx) = name.parse::<usize>() {
                    if idx >= 1 {
                        return self.positional_args.get(idx - 1).cloned();
                    }
                }
                get_env(&self.env, name).map(|s| s.to_string())
            }
        }
    }

    pub fn set_var(&mut self, name: &str, value: String, export: bool) {
        self.env.insert(name.to_string(), value);
        if export {
            self.exported.insert(name.to_string());
        }
    }

    pub fn unset_var(&mut self, name: &str) {
        self.env.remove(name);
        self.exported.remove(name);
        self.functions.remove(name);
    }

    pub fn exported_env(&self) -> BTreeMap<String, String> {
        self.env
            .iter()
            .filter(|(k, _)| self.exported.contains(*k))
            .map(|(k, v)| (k.clone(), v.clone()))
            .collect()
    }

    pub fn resolve_path(&self, p: &str) -> PathBuf {
        to_windows_path(p, &self.cwd, &self.home_linux())
    }

    /// Reaps finished background jobs and prints notifications when interactive.
    pub fn reap_jobs(&mut self, notify: bool) {
        let mut remaining = Vec::new();
        for job in self.jobs.drain(..) {
            if job.done.load(std::sync::atomic::Ordering::SeqCst) {
                let code = *job.exit_code.lock().unwrap();
                if notify {
                    let status = if code == Some(0) {
                        "Done".to_string()
                    } else {
                        format!("Exit {}", code.unwrap_or(-1))
                    };
                    eprintln!("[{}]+  {}\t\t{}", job.id, status, job.command);
                }
            } else {
                remaining.push(job);
            }
        }
        self.jobs = remaining;
    }

    pub fn register_job(
        &mut self,
        command: String,
        handle: std::thread::JoinHandle<i32>,
        done: Arc<std::sync::atomic::AtomicBool>,
        exit_code: Arc<Mutex<Option<i32>>>,
    ) -> usize {
        let id = self.next_job_id;
        self.next_job_id += 1;
        self.jobs.push(Job {
            id,
            command,
            handle: Arc::new(Mutex::new(Some(handle))),
            done,
            exit_code,
            child_pid: Arc::new(Mutex::new(None)),
        });
        id
    }
}
