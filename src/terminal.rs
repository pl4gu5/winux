use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;
use windows_sys::Win32::System::Console::{
    GetConsoleMode, GetStdHandle, SetConsoleCP, SetConsoleCtrlHandler, SetConsoleMode,
    SetConsoleOutputCP, CTRL_C_EVENT, ENABLE_VIRTUAL_TERMINAL_INPUT,
    ENABLE_VIRTUAL_TERMINAL_PROCESSING, STD_ERROR_HANDLE, STD_INPUT_HANDLE, STD_OUTPUT_HANDLE,
};
use windows_sys::Win32::UI::Shell::ShellExecuteW;
use windows_sys::Win32::UI::WindowsAndMessaging::SW_SHOWNORMAL;

/// Global Ctrl+C cancellation flag checked by long-running commands and loops.
pub static INTERRUPTED: AtomicBool = AtomicBool::new(false);

/// Tracks whether a foreground command is currently executing so Ctrl+C interrupts it
/// instead of terminating the shell itself.
pub static FOREGROUND_ACTIVE: AtomicBool = AtomicBool::new(false);

unsafe extern "system" fn ctrl_handler(ctrl_type: u32) -> i32 {
    if ctrl_type == CTRL_C_EVENT {
        INTERRUPTED.store(true, Ordering::SeqCst);
        if FOREGROUND_ACTIVE.load(Ordering::SeqCst) {
            return 1; // handled, don't terminate shell
        }
        return 1; // handled (REPL handles Ctrl+C via rustyline)
    }
    0
}

pub fn install_ctrl_handler() {
    unsafe {
        let _ = SetConsoleCtrlHandler(Some(ctrl_handler), 1);
    }
}

/// Enables UTF-8 code pages (65001) and ANSI virtual terminal processing on Windows consoles.
pub fn init_console() {
    unsafe {
        // UTF-8 input and output
        SetConsoleOutputCP(65001);
        SetConsoleCP(65001);

        // Enable VT processing on stdout and stderr
        for std_handle in [STD_OUTPUT_HANDLE, STD_ERROR_HANDLE] {
            let handle = GetStdHandle(std_handle);
            if !handle.is_null() && handle != (-1isize as _) {
                let mut mode: u32 = 0;
                if GetConsoleMode(handle, &mut mode) != 0 {
                    let _ = SetConsoleMode(handle, mode | ENABLE_VIRTUAL_TERMINAL_PROCESSING);
                }
            }
        }

        // Keep VT input DISABLED so rustyline's ReadConsoleInputW receives native Win32 key events
        // (arrow keys, Home/End, Delete, etc.) instead of raw ESC [ D sequences.
        let stdin_handle = GetStdHandle(STD_INPUT_HANDLE);
        if !stdin_handle.is_null() && stdin_handle != (-1isize as _) {
            let mut mode: u32 = 0;
            if GetConsoleMode(stdin_handle, &mut mode) != 0 {
                let _ = SetConsoleMode(stdin_handle, mode & !ENABLE_VIRTUAL_TERMINAL_INPUT);
            }
        }
    }
}

/// Checks if stdout is attached to an interactive console/terminal.
pub fn is_stdout_tty() -> bool {
    unsafe {
        let handle = GetStdHandle(STD_OUTPUT_HANDLE);
        if handle.is_null() || handle == (-1isize as _) {
            return false;
        }
        let mut mode: u32 = 0;
        GetConsoleMode(handle, &mut mode) != 0
    }
}

/// Checks if stdin is attached to an interactive console/terminal.
pub fn is_stdin_tty() -> bool {
    unsafe {
        let handle = GetStdHandle(STD_INPUT_HANDLE);
        if handle.is_null() || handle == (-1isize as _) {
            return false;
        }
        let mut mode: u32 = 0;
        GetConsoleMode(handle, &mut mode) != 0
    }
}

/// Creates a per-command cancel flag that reflects both the global Ctrl+C flag and its own flag.
pub fn new_cancel_flag() -> Arc<AtomicBool> {
    INTERRUPTED.store(false, Ordering::SeqCst);
    Arc::new(AtomicBool::new(false))
}

pub fn is_cancelled(flag: &AtomicBool) -> bool {
    flag.load(Ordering::Relaxed) || INTERRUPTED.load(Ordering::Relaxed)
}

/// Triggers Windows UAC elevation for the given executable and arguments using ShellExecuteW("runas").
/// Returns Ok(()) if ShellExecuteW succeeded (hInstance > 32), or Err(message) otherwise.
pub fn run_elevated(exe: &str, args: &str, cwd: Option<&str>) -> Result<(), String> {
    use std::ffi::OsStr;
    use std::os::windows::ffi::OsStrExt;

    fn to_wide(s: &str) -> Vec<u16> {
        OsStr::new(s).encode_wide().chain(std::iter::once(0)).collect()
    }

    let verb = to_wide("runas");
    let file = to_wide(exe);
    let params = to_wide(args);
    let dir = cwd.map(to_wide);

    let res = unsafe {
        ShellExecuteW(
            std::ptr::null_mut(),
            verb.as_ptr(),
            file.as_ptr(),
            params.as_ptr(),
            dir.as_ref().map_or(std::ptr::null(), |d| d.as_ptr()),
            SW_SHOWNORMAL,
        )
    };

    let code = res as isize;
    if code > 32 {
        Ok(())
    } else if code == 5 {
        Err("sudo: elevation denied or cancelled by user".to_string())
    } else if code == 2 {
        Err(format!("sudo: {}: command not found", exe))
    } else {
        Err(format!("sudo: failed to launch elevated process (error code {})", code))
    }
}

/// Returns the terminal width in columns (default 80 if not a console).
pub fn terminal_width() -> usize {
    use windows_sys::Win32::System::Console::{
        GetConsoleScreenBufferInfo, CONSOLE_SCREEN_BUFFER_INFO,
    };
    unsafe {
        let handle = GetStdHandle(STD_OUTPUT_HANDLE);
        if handle.is_null() || handle == (-1isize as _) {
            return 80;
        }
        let mut info: CONSOLE_SCREEN_BUFFER_INFO = std::mem::zeroed();
        if GetConsoleScreenBufferInfo(handle, &mut info) != 0 {
            let w = (info.srWindow.Right - info.srWindow.Left + 1) as isize;
            if w > 0 {
                return w as usize;
            }
        }
    }
    80
}

/// Returns the terminal height in rows (default 24 if not a console).
pub fn terminal_height() -> usize {
    use windows_sys::Win32::System::Console::{
        GetConsoleScreenBufferInfo, CONSOLE_SCREEN_BUFFER_INFO,
    };
    unsafe {
        let handle = GetStdHandle(STD_OUTPUT_HANDLE);
        if handle.is_null() || handle == (-1isize as _) {
            return 24;
        }
        let mut info: CONSOLE_SCREEN_BUFFER_INFO = std::mem::zeroed();
        if GetConsoleScreenBufferInfo(handle, &mut info) != 0 {
            let h = (info.srWindow.Bottom - info.srWindow.Top + 1) as isize;
            if h > 0 {
                return h as usize;
            }
        }
    }
    24
}
