use std::borrow::Cow;
use std::collections::BTreeSet;
use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};

use rustyline::completion::{Completer, FilenameCompleter, Pair};
use rustyline::highlight::{CmdKind, Highlighter};
use rustyline::hint::HistoryHinter;
use rustyline::{Context, Helper, Hinter, Validator};

use crate::alias::Aliases;
use crate::builtins;

const GREEN: &str = "\x1b[32m";
const RED: &str = "\x1b[31m";
const YELLOW: &str = "\x1b[33m";
const CYAN: &str = "\x1b[36m";
const DIM: &str = "\x1b[2m";
const RESET: &str = "\x1b[0m";

#[derive(Helper, Hinter, Validator)]
pub struct ShellHelper {
    pub aliases: Aliases,
    filename_completer: FilenameCompleter,
    #[rustyline(Hinter)]
    history_hinter: HistoryHinter,
}

impl ShellHelper {
    pub fn new() -> Self {
        Self { aliases: Aliases::new(), filename_completer: FilenameCompleter::new(), history_hinter: HistoryHinter::new() }
    }

    fn is_command(&self, name: &str) -> bool {
        if builtins::NAMES.contains(&name) || self.aliases.contains_key(name) {
            return true;
        }
        if name.contains('/') {
            return is_executable(Path::new(name));
        }
        path_dirs().iter().any(|dir| is_executable(&dir.join(name)))
    }

    fn command_names_starting_with(&self, prefix: &str) -> BTreeSet<String> {
        let executables = path_dirs()
            .into_iter()
            .filter_map(|dir| std::fs::read_dir(dir).ok())
            .flatten()
            .flatten()
            .filter(|entry| entry.file_name().to_string_lossy().starts_with(prefix))
            .filter(|entry| is_executable(&entry.path()))
            .map(|entry| entry.file_name().to_string_lossy().into_owned());

        builtins::NAMES
            .iter()
            .map(|name| name.to_string())
            .chain(self.aliases.keys().cloned())
            .filter(|name| name.starts_with(prefix))
            .chain(executables)
            .collect()
    }
}

impl Completer for ShellHelper {
    type Candidate = Pair;

    fn complete(&self, line: &str, pos: usize, ctx: &Context<'_>) -> rustyline::Result<(usize, Vec<Pair>)> {
        let before_cursor = &line[..pos];
        let word_start = before_cursor.trim_end_matches(|c: char| !c.is_whitespace()).len();
        let prefix = &before_cursor[word_start..];

        let is_command_position = before_cursor[..word_start].split_whitespace().next_back().is_none_or(is_separator);
        if !is_command_position || prefix.contains('/') {
            return self.filename_completer.complete(line, pos, ctx);
        }

        let candidates = self
            .command_names_starting_with(prefix)
            .into_iter()
            .map(|name| Pair { replacement: format!("{name} "), display: name })
            .collect();
        Ok((word_start, candidates))
    }
}

impl Highlighter for ShellHelper {
    fn highlight<'l>(&self, line: &'l str, _pos: usize) -> Cow<'l, str> {
        let mut highlighted = String::with_capacity(line.len());
        let mut expects_command = true;

        for piece in line.split_inclusive(char::is_whitespace) {
            let word = piece.trim_end();
            let spacing = &piece[word.len()..];

            let color = if word.is_empty() {
                None
            } else if is_separator(word) {
                expects_command = true;
                Some(CYAN)
            } else if expects_command {
                expects_command = false;
                Some(if self.is_command(word) { GREEN } else { RED })
            } else if is_redirect(word) {
                Some(YELLOW)
            } else {
                None
            };

            match color {
                Some(color) => highlighted.push_str(&format!("{color}{word}{RESET}")),
                None => highlighted.push_str(word),
            }
            highlighted.push_str(spacing);
        }

        Cow::Owned(highlighted)
    }

    fn highlight_hint<'h>(&self, hint: &'h str) -> Cow<'h, str> {
        Cow::Owned(format!("{DIM}{hint}{RESET}"))
    }

    // Without this, rustyline skips the redraw when a character is typed, so colors would lag behind.
    // Colors don't depend on the cursor, so moving it needs no redraw.
    fn highlight_char(&self, _line: &str, _pos: usize, kind: CmdKind) -> bool {
        kind != CmdKind::MoveCursor
    }
}

fn is_separator(word: &str) -> bool {
    matches!(word, ";" | "&&" | "||" | "|" | "&")
}

fn is_redirect(word: &str) -> bool {
    matches!(word, ">" | ">>" | "2>" | "2>>")
}

fn path_dirs() -> Vec<PathBuf> {
    match std::env::var_os("PATH") {
        Some(paths) => std::env::split_paths(&paths).collect(),
        None => Vec::new(),
    }
}

fn is_executable(path: &Path) -> bool {
    std::fs::metadata(path).is_ok_and(|metadata| metadata.is_file() && metadata.permissions().mode() & 0o111 != 0)
}
