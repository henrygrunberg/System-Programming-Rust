mod alias;
mod builtins;
mod expand;
mod helper;
mod parser;
mod redirect;
mod shell;

use std::path::PathBuf;

use rustyline::Editor;
use rustyline::error::ReadlineError;
use rustyline::history::DefaultHistory;

use helper::ShellHelper;
use shell::Shell;

fn main() -> rustyline::Result<()> {
    let mut editor: Editor<ShellHelper, DefaultHistory> = Editor::with_helper(ShellHelper::new())?;
    let history_path = history_path();
    // No history file exists on the first run.
    let _ = editor.load_history(&history_path);
    let mut shell = Shell::default();

    loop {
        shell.reap_finished_jobs();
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

        let flow = shell.run_line(&line);
        editor.helper_mut().expect("the editor is created with a helper").aliases = shell.aliases.clone();
        if flow.is_break() {
            break;
        }
    }

    if let Err(e) = editor.save_history(&history_path) {
        eprintln!("shell: history: {e}");
    }
    std::process::exit(shell.last_status)
}

fn history_path() -> PathBuf {
    let home = std::env::var("HOME").unwrap_or_default();
    PathBuf::from(home).join(".shell_history")
}
