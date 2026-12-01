use std::collections::BTreeMap;
use std::io::{self, Write};

pub type Aliases = BTreeMap<String, String>;

pub fn substitute<'a>(words: &[&'a str], aliases: &'a Aliases) -> Vec<&'a str> {
    let Some((first, rest)) = words.split_first() else {
        return Vec::new();
    };

    match aliases.get(*first) {
        Some(value) => value.split_whitespace().chain(rest.iter().copied()).collect(),
        None => words.to_vec(),
    }
}

pub fn run(args: &[String], aliases: &mut Aliases, out: &mut dyn Write, err: &mut dyn Write) -> io::Result<bool> {
    if args.is_empty() {
        for (name, value) in aliases.iter() {
            writeln!(out, "alias {name}='{value}'")?;
        }
        return Ok(true);
    }

    // The line is split on whitespace, so `ll='ls -la'` arrives as `ll='ls` and `-la'`.
    let definition = args.join(" ");
    match definition.split_once('=') {
        Some((name, _)) if name.is_empty() || name.contains(' ') => {
            writeln!(err, "alias: {definition}: invalid alias name")?;
            Ok(false)
        }
        Some((name, value)) => {
            let value = value.trim_matches(['\'', '"']);
            aliases.insert(name.to_string(), value.to_string());
            Ok(true)
        }
        None => match aliases.get(&definition) {
            Some(value) => {
                writeln!(out, "alias {definition}='{value}'")?;
                Ok(true)
            }
            None => {
                writeln!(err, "alias: {definition}: not found")?;
                Ok(false)
            }
        },
    }
}
