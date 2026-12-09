//! Hands the window to a background copy of this binary so the shell gets its prompt back.
//!
//! The copy is a fresh exec, not a `fork()`: forking a process is unsafe on
//! macOS once anything has touched Cocoa.

use std::env;
use std::io::{self, Write};
use std::os::unix::process::CommandExt;
use std::process::{Command, Stdio};

const DETACHED_ENV: &str = "HOMO_DETACHED";

pub fn is_detached_child() -> bool {
    env::var_os(DETACHED_ENV).is_some()
}

/// Starts the background copy and returns without waiting for it.
///
/// The child inherits stdin, so pipe mode keeps streaming. When `stdin_payload`
/// is set, the child reads that text from stdin instead: this carries a remote
/// file that the parent already fetched while the terminal was still attached.
/// Its own process group keeps Ctrl-C in the shell away from the window.
pub fn spawn_detached(args: &[String], stdin_payload: Option<&str>) -> io::Result<()> {
    let mut command = Command::new(env::current_exe()?);
    command
        .args(args)
        .env(DETACHED_ENV, "1")
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .process_group(0);
    if stdin_payload.is_some() {
        command.stdin(Stdio::piped());
    }

    let mut child = command.spawn()?;
    if let (Some(payload), Some(mut pipe)) = (stdin_payload, child.stdin.take()) {
        pipe.write_all(payload.as_bytes())?;
    }
    Ok(())
}
