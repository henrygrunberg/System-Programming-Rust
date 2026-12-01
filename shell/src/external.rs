use std::io;
use std::process::{Child, Command, Stdio};

use crate::redirect::Redirects;

pub fn spawn(command: &str, args: &[String], stdin: Stdio, redirects: &Redirects, pipes_to_next: bool) -> io::Result<Child> {
    let mut process = Command::new(command);
    process.args(args).stdin(stdin);

    // Cloned, so the caller keeps the files to report a failed spawn into `2>`.
    if let Some(file) = &redirects.stdout {
        process.stdout(file.try_clone()?);
    } else if pipes_to_next {
        process.stdout(Stdio::piped());
    }
    if let Some(file) = &redirects.stderr {
        process.stderr(file.try_clone()?);
    }

    process.spawn()
}
