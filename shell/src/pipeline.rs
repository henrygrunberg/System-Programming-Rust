use std::io::{self, ErrorKind, Write};
use std::ops::ControlFlow;
use std::process::{Child, Stdio};
use std::thread;

use crate::alias::{self, Aliases};
use crate::redirect::{self, Redirects};
use crate::{builtins, expand, external};

enum Stage {
    Finished(bool),
    Running(Child),
}

pub fn run(commands: &[&[&str]], aliases: &mut Aliases) -> ControlFlow<(), bool> {
    let mut stages = Vec::new();
    let mut stdin = Stdio::inherit();

    for (index, raw_words) in commands.iter().enumerate() {
        let pipes_to_next = index + 1 < commands.len();
        let (stage, next_stdin) = start(raw_words, aliases, stdin, pipes_to_next)?;
        stages.push(stage);
        stdin = next_stdin;
    }

    let mut succeeded = true;
    for stage in stages {
        succeeded = match stage {
            Stage::Finished(succeeded) => succeeded,
            Stage::Running(mut child) => child.wait().is_ok_and(|status| status.success()),
        };
    }
    ControlFlow::Continue(succeeded)
}

fn start(raw_words: &[&str], aliases: &mut Aliases, stdin: Stdio, pipes_to_next: bool) -> ControlFlow<(), (Stage, Stdio)> {
    let words = expand::expand_words(&alias::substitute(raw_words, aliases));

    let (words, redirects) = match redirect::split_redirects(words) {
        Ok(split) => split,
        Err(e) => {
            eprintln!("shell: {e}");
            return ControlFlow::Continue(failed());
        }
    };

    let Some((command, args)) = words.split_first() else {
        return ControlFlow::Continue((Stage::Finished(true), Stdio::null()));
    };

    let started = match command.as_str() {
        "exit" => return ControlFlow::Break(()),
        "cd" => run_builtin(redirects, pipes_to_next, |_, err| builtins::change_directory(args, err)),
        "ls" => run_builtin(redirects, pipes_to_next, |out, err| builtins::list_directory(args, out, err)),
        "alias" => run_builtin(redirects, pipes_to_next, |out, err| alias::run(args, aliases, out, err)),
        _ => start_external(command, args, stdin, redirects, pipes_to_next),
    };

    ControlFlow::Continue(started.unwrap_or_else(|e| {
        eprintln!("{command}: {e}");
        failed()
    }))
}

fn run_builtin(
    redirects: Redirects,
    pipes_to_next: bool,
    builtin: impl FnOnce(&mut dyn Write, &mut dyn Write) -> io::Result<bool>,
) -> io::Result<(Stage, Stdio)> {
    let pipes_output = pipes_to_next && redirects.stdout.is_none();
    let (mut stdout, mut stderr) = redirects.into_writers();
    let mut piped_output = Vec::new();
    let out: &mut dyn Write = if pipes_output { &mut piped_output } else { &mut stdout };

    let succeeded = builtin(out, &mut stderr)?;
    let next_stdin = if pipes_output { feed(piped_output)? } else { Stdio::null() };
    Ok((Stage::Finished(succeeded), next_stdin))
}

fn start_external(
    command: &str,
    args: &[String],
    stdin: Stdio,
    redirects: Redirects,
    pipes_to_next: bool,
) -> io::Result<(Stage, Stdio)> {
    match external::spawn(command, args, stdin, &redirects, pipes_to_next) {
        Ok(mut child) => {
            let next_stdin = child.stdout.take().map_or_else(Stdio::null, Stdio::from);
            Ok((Stage::Running(child), next_stdin))
        }
        Err(e) => {
            let (_, mut stderr) = redirects.into_writers();
            if e.kind() == ErrorKind::NotFound {
                writeln!(stderr, "{command}: command not found")?;
            } else {
                writeln!(stderr, "{command}: {e}")?;
            }
            Ok(failed())
        }
    }
}

fn feed(bytes: Vec<u8>) -> io::Result<Stdio> {
    let (reader, mut writer) = io::pipe()?;
    // Written from a thread: output larger than the pipe buffer would block until the next command reads it.
    thread::spawn(move || writer.write_all(&bytes));
    Ok(reader.into())
}

fn failed() -> (Stage, Stdio) {
    (Stage::Finished(false), Stdio::null())
}
