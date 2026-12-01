mod alias;
mod builtins;
mod chain;
mod expand;
mod external;
mod helper;
mod pipeline;
mod redirect;

use std::ops::ControlFlow;
use std::path::PathBuf;

use rustyline::Editor;
use rustyline::error::ReadlineError;
use rustyline::history::DefaultHistory;

use alias::Aliases;
use chain::Pipeline;
use helper::ShellHelper;

fn main() -> rustyline::Result<()> {
    let mut editor: Editor<ShellHelper, DefaultHistory> = Editor::with_helper(ShellHelper::new())?;
    let history_path = history_path();
    // No history file exists on the first run.
    let _ = editor.load_history(&history_path);

    loop {
        let line = match editor.readline("> ") {
            Ok(line) => line,
            Err(ReadlineError::Interrupted) => continue,
            Err(ReadlineError::Eof) => break,
            Err(e) => {
                eprintln!("shell: {e}");
                break;
            }
        };

        if !line.trim().is_empty() {
            editor.add_history_entry(line.as_str())?;
        }

        let aliases = &mut editor.helper_mut().expect("the editor is created with a helper").aliases;
        if run_line(&line, aliases).is_break() {
            break;
        }
    }

    editor.save_history(&history_path)
}

fn run_line(line: &str, aliases: &mut Aliases) -> ControlFlow<()> {
    let words: Vec<&str> = line.split_whitespace().collect();
    let pipelines = match chain::parse(&words) {
        Ok(pipelines) => pipelines,
        Err(e) => {
            eprintln!("shell: {e}");
            return ControlFlow::Continue(());
        }
    };

    let mut succeeded = true;
    for Pipeline { condition, commands } in pipelines {
        if condition.is_met(succeeded) {
            succeeded = pipeline::run(&commands, aliases)?;
        }
    }
    ControlFlow::Continue(())
}

fn history_path() -> PathBuf {
    let home = std::env::var("HOME").unwrap_or_default();
    PathBuf::from(home).join(".shell_history")
}
