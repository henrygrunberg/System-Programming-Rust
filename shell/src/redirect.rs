use std::fs::{File, OpenOptions};
use std::io::{self, Write};

use crate::parser::Redirect;

#[derive(Default)]
pub struct Redirects {
    pub stdout: Option<File>,
    pub stderr: Option<File>,
}

impl Redirects {
    pub fn open(&mut self, redirect: &Redirect, path: &str) -> io::Result<()> {
        let file = OpenOptions::new().create(true).write(true).append(redirect.append).truncate(!redirect.append).open(path)?;
        if redirect.stderr {
            self.stderr = Some(file);
        } else {
            self.stdout = Some(file);
        }
        Ok(())
    }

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
