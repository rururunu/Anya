//! Helpers for spawning child processes without flashing a console on Windows.

use std::path::PathBuf;
use std::process::Command;

/// Format a resolved path for external programs such as Explorer and the Node CLI.
pub(crate) fn strip_verbatim_path(path: PathBuf) -> PathBuf {
    let text = path.to_string_lossy();
    if let Some(rest) = text.strip_prefix(r"\\?\UNC\") {
        PathBuf::from(format!(r"\\{rest}"))
    } else if let Some(rest) = text.strip_prefix(r"\\?\") {
        PathBuf::from(rest)
    } else if cfg!(windows) && text.contains('/') {
        PathBuf::from(text.replace('/', "\\"))
    } else {
        path
    }
}

/// Prevent Windows from allocating a visible console for console-subsystem children
/// (PowerShell, cmd, git, etc.) when Anya itself is a GUI app.
pub fn prepare_command(cmd: &mut Command) {
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        const CREATE_NO_WINDOW: u32 = 0x0800_0000;
        cmd.creation_flags(CREATE_NO_WINDOW);
    }
    // Prefer UTF-8 from Python and similar tools so Chinese output is not CP936.
    cmd.env("PYTHONIOENCODING", "utf-8");
    cmd.env("PYTHONUTF8", "1");
}

/// Build a PowerShell `-Command` script that forces UTF-8 stdout/stderr before
/// running `command`. Windows PowerShell defaults to the system ANSI code page.
pub fn powershell_utf8_command(command: &str) -> String {
    format!(
        "$OutputEncoding = [Console]::OutputEncoding = [System.Text.UTF8Encoding]::new($false); {command}"
    )
}

/// Configure a PowerShell invocation for agent tools.
pub fn prepare_powershell(cmd: &mut Command, command: &str) {
    let wrapped = powershell_utf8_command(command);
    cmd.args(["-NoProfile", "-NonInteractive", "-Command", &wrapped]);
    prepare_command(cmd);
}
