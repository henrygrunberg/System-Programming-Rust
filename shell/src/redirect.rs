use std::fs::{File, OpenOptions};
use std::io::{self, Write};

pub struct Redirects {
    pub stdout: Option<File>,
    pub stderr: Option<File>,
}

impl Redirects {
    pub fn into_writers(self) -> (Box<dyn Write>, Box<dyn Write>) {
        (file_or(self.stdout, io::stdout()), file_or(self.stderr, io::stderr()))
    }
}

fn file_or(file: Option<File>, fallback: impl Write + 'static) -> Box<dyn Write> {
    match file {
        Some(file) => Box::new(file),
        None => Box::new(fallback),
    }
}

pub fn is_operator(word: &str) -> bool {
    matches!(word, ">" | ">>" | "2>" | "2>>")
}

pub fn split_redirects(words: Vec<String>) -> Result<(Vec<String>, Redirects), String> {
    let mut args = Vec::new();
    let mut redirects = Redirects { stdout: None, stderr: None };
    let mut words = words.into_iter();

    while let Some(word) = words.next() {
        if !is_operator(&word) {
            args.push(word);
            continue;
        }

        let Some(path) = words.next() else {
            return Err(format!("{word}: missing file name"));
        };
        let file = open_target(&path, word.ends_with(">>")).map_err(|e| format!("{path}: {e}"))?;

        if word.starts_with('2') {
            redirects.stderr = Some(file);
        } else {
            redirects.stdout = Some(file);
        }
    }

    Ok((args, redirects))
}

fn open_target(path: &str, append: bool) -> io::Result<File> {
    OpenOptions::new().create(true).write(true).append(append).truncate(!append).open(path)
}
