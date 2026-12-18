use std::collections::HashMap;
use std::io::{self, ErrorKind, Write};
use std::ops::ControlFlow;
use std::os::unix::process::ExitStatusExt;
use std::process::{self, Child, Stdio};
use std::thread;

use crate::alias::{self, Aliases};
use crate::parser::{self, Command, Condition, Pipeline, Redirect, Word};
use crate::redirect::Redirects;
use crate::{builtins, expand};

#[derive(Default)]
pub struct Shell {
    pub aliases: Aliases,
    pub last_status: i32,
    variables: HashMap<String, String>,
    jobs: Vec<Child>,
}

enum Stage {
    Finished(i32),
    Running(Child),
}

impl Shell {
    pub fn run_line(&mut self, line: &str) -> ControlFlow<()> {
        let pipelines = match parser::parse(line) {
            Ok(pipelines) => pipelines,
            Err(e) => {
                eprintln!("shell: syntax error\n{e}");
                self.last_status = 2;
                return ControlFlow::Continue(());
            }
        };

        for pipeline in &pipelines {
            let should_run = match pipeline.condition {
                Condition::Always => true,
                Condition::IfSucceeded => self.last_status == 0,
                Condition::IfFailed => self.last_status != 0,
            };
            if should_run {
                // On `exit`, `?` returns before this assignment, so the status set by `exit` is kept.
                self.last_status = self.run_pipeline(pipeline)?;
            }
        }
        ControlFlow::Continue(())
    }

    pub fn reap_finished_jobs(&mut self) {
        self.jobs.retain_mut(|job| {
            let running = matches!(job.try_wait(), Ok(None));
            if !running {
                eprintln!("[{}] done", job.id());
            }
            running
        });
    }

    fn run_pipeline(&mut self, pipeline: &Pipeline) -> ControlFlow<(), i32> {
        let mut stdin = if pipeline.background { Stdio::null() } else { Stdio::inherit() };
        let mut stages = Vec::new();

        for (index, command) in pipeline.commands.iter().enumerate() {
            let pipes_to_next = index + 1 < pipeline.commands.len();
            let (stage, next_stdin) = self.start(command, stdin, pipes_to_next)?;
            stages.push(stage);
            stdin = next_stdin;
        }

        let mut status = 0;
        for stage in stages {
            status = match stage {
                Stage::Finished(status) => status,
                Stage::Running(child) if pipeline.background => {
                    eprintln!("[{}]", child.id());
                    self.jobs.push(child);
                    0
                }
                Stage::Running(child) => wait_for(child),
            };
        }
        ControlFlow::Continue(status)
    }

    fn start(&mut self, command: &Command, stdin: Stdio, pipes_to_next: bool) -> ControlFlow<(), (Stage, Stdio)> {
        for (name, value) in &command.assignments {
            let value = expand::substitute_variables(value, |name| self.variable(name));
            self.variables.insert(name.clone(), value);
        }

        let words: Vec<String> =
            alias::substitute(&command.words, &self.aliases).iter().flat_map(|word| self.expand(word)).collect();
        let Some((name, args)) = words.split_first() else {
            return ControlFlow::Continue((Stage::Finished(0), Stdio::null()));
        };

        let redirects = match self.open_redirects(&command.redirects) {
            Ok(redirects) => redirects,
            Err(e) => {
                eprintln!("shell: {e}");
                return ControlFlow::Continue(failed());
            }
        };

        let started = match name.as_str() {
            "exit" => {
                self.last_status = args.first().map_or(self.last_status, |code| code.parse().unwrap_or(2));
                return ControlFlow::Break(());
            }
            "cd" => run_builtin(redirects, pipes_to_next, |_, err| builtins::change_directory(args, err)),
            "ls" => run_builtin(redirects, pipes_to_next, |out, err| builtins::list_directory(args, out, err)),
            "pwd" => run_builtin(redirects, pipes_to_next, |out, _| builtins::print_working_directory(out)),
            "alias" => run_builtin(redirects, pipes_to_next, |out, err| alias::run(args, &mut self.aliases, out, err)),
            "wait" => {
                for job in self.jobs.drain(..) {
                    wait_for(job);
                }
                Ok((Stage::Finished(0), Stdio::null()))
            }
            _ => start_external(name, args, stdin, redirects, pipes_to_next),
        };

        ControlFlow::Continue(started.unwrap_or_else(|e| {
            eprintln!("{name}: {e}");
            failed()
        }))
    }

    fn variable(&self, name: &str) -> String {
        match name {
            "?" => self.last_status.to_string(),
            _ => self.variables.get(name).cloned().or_else(|| std::env::var(name).ok()).unwrap_or_default(),
        }
    }

    fn expand(&self, word: &Word) -> Vec<String> {
        expand::expand(word, |name| self.variable(name))
    }

    fn open_redirects(&self, redirects: &[Redirect]) -> Result<Redirects, String> {
        let mut opened = Redirects::default();
        for redirect in redirects {
            let path = match self.expand(&redirect.target).as_slice() {
                [path] => path.clone(),
                _ => return Err("ambiguous redirect".to_string()),
            };
            opened.open(redirect, &path).map_err(|e| format!("{path}: {e}"))?;
        }
        Ok(opened)
    }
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

    let status = if builtin(out, &mut stderr)? { 0 } else { 1 };
    let next_stdin = if pipes_output { feed(piped_output)? } else { Stdio::null() };
    Ok((Stage::Finished(status), next_stdin))
}

fn start_external(
    command: &str,
    args: &[String],
    stdin: Stdio,
    redirects: Redirects,
    pipes_to_next: bool,
) -> io::Result<(Stage, Stdio)> {
    let mut external = process::Command::new(command);
    external.args(args).stdin(stdin);
    // Cloned, so `redirects` keeps the `2>` file to report a failed spawn into.
    if let Some(file) = &redirects.stdout {
        external.stdout(file.try_clone()?);
    } else if pipes_to_next {
        external.stdout(Stdio::piped());
    }
    if let Some(file) = &redirects.stderr {
        external.stderr(file.try_clone()?);
    }

    match external.spawn() {
        Ok(mut child) => {
            let next_stdin = child.stdout.take().map_or_else(Stdio::null, Stdio::from);
            Ok((Stage::Running(child), next_stdin))
        }
        Err(e) => {
            let (_, mut stderr) = redirects.into_writers();
            if e.kind() == ErrorKind::NotFound {
                writeln!(stderr, "{command}: command not found")?;
                Ok((Stage::Finished(127), Stdio::null()))
            } else {
                writeln!(stderr, "{command}: {e}")?;
                Ok((Stage::Finished(126), Stdio::null()))
            }
        }
    }
}

fn wait_for(mut child: Child) -> i32 {
    match child.wait() {
        Ok(status) => status.code().unwrap_or_else(|| 128 + status.signal().unwrap_or_default()),
        Err(e) => {
            eprintln!("shell: {e}");
            1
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
    (Stage::Finished(1), Stdio::null())
}
