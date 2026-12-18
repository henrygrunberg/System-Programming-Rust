use std::collections::{BTreeMap, HashSet};
use std::io::{self, Write};

use crate::parser::{self, Part, Word};

pub type Aliases = BTreeMap<String, String>;

pub fn substitute(words: &[Word], aliases: &Aliases) -> Vec<Word> {
    let mut words = words.to_vec();
    let mut substituted_names = HashSet::new();

    // `substituted_names` stops self-referencing aliases like `alias ls='ls -a'` from looping forever.
    while let Some([Part::Unquoted(name)]) = words.first().map(Vec::as_slice)
        && let Some(value) = aliases.get(name)
        && substituted_names.insert(name.clone())
    {
        let mut replacement = parser::parse_words(value).expect("alias values are checked when defined");
        replacement.extend(words.drain(1..));
        words = replacement;
    }
    words
}

pub fn run(args: &[String], aliases: &mut Aliases, out: &mut dyn Write, err: &mut dyn Write) -> io::Result<bool> {
    if args.is_empty() {
        for (name, value) in aliases.iter() {
            writeln!(out, "alias {name}='{value}'")?;
        }
        return Ok(true);
    }

    let mut succeeded = true;
    for arg in args {
        match arg.split_once('=') {
            Some((name, value)) if is_valid_name(name) && parser::parse_words(value).is_ok() => {
                aliases.insert(name.to_string(), value.to_string());
            }
            Some(_) => {
                writeln!(err, "alias: {arg}: invalid alias")?;
                succeeded = false;
            }
            None => match aliases.get(arg) {
                Some(value) => writeln!(out, "alias {arg}='{value}'")?,
                None => {
                    writeln!(err, "alias: {arg}: not found")?;
                    succeeded = false;
                }
            },
        }
    }
    Ok(succeeded)
}

fn is_valid_name(name: &str) -> bool {
    !name.is_empty() && !name.contains(char::is_whitespace)
}
