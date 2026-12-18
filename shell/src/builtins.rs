use std::io::{self, Write};

pub const NAMES: [&str; 6] = ["alias", "cd", "exit", "ls", "pwd", "wait"];

pub fn change_directory(args: &[String], err: &mut dyn Write) -> io::Result<bool> {
    let target_dir = match args {
        [] => match std::env::var("HOME") {
            Ok(home) => home,
            Err(e) => {
                writeln!(err, "cd: HOME: {e}")?;
                return Ok(false);
            }
        },
        [dir] => dir.clone(),
        _ => {
            writeln!(err, "cd: too many arguments")?;
            return Ok(false);
        }
    };

    if let Err(e) = std::env::set_current_dir(&target_dir) {
        writeln!(err, "cd: {target_dir}: {e}")?;
        return Ok(false);
    }
    Ok(true)
}

pub fn print_working_directory(out: &mut dyn Write) -> io::Result<bool> {
    writeln!(out, "{}", std::env::current_dir()?.display())?;
    Ok(true)
}

pub fn list_directory(args: &[String], out: &mut dyn Write, err: &mut dyn Write) -> io::Result<bool> {
    if args.is_empty() {
        return list_path(".", false, out, err);
    }

    let show_headers = args.len() > 1;
    let mut succeeded = true;
    for path in args {
        succeeded &= list_path(path, show_headers, out, err)?;
    }
    Ok(succeeded)
}

fn list_path(path: &str, show_header: bool, out: &mut dyn Write, err: &mut dyn Write) -> io::Result<bool> {
    match std::fs::metadata(path) {
        Err(e) => {
            writeln!(err, "ls: {path}: {e}")?;
            Ok(false)
        }
        Ok(metadata) if !metadata.is_dir() => {
            writeln!(out, "{path}")?;
            Ok(true)
        }
        Ok(_) => match read_entry_names(path) {
            Ok(names) => {
                if show_header {
                    writeln!(out, "{path}:")?;
                }
                for name in names {
                    writeln!(out, "{name}")?;
                }
                if show_header {
                    writeln!(out)?;
                }
                Ok(true)
            }
            Err(e) => {
                writeln!(err, "ls: {path}: {e}")?;
                Ok(false)
            }
        },
    }
}

fn read_entry_names(dir: &str) -> io::Result<Vec<String>> {
    let mut names = Vec::new();

    for entry in std::fs::read_dir(dir)? {
        let name = entry?.file_name().to_string_lossy().into_owned();
        if !name.starts_with('.') {
            names.push(name);
        }
    }

    names.sort_by_key(|name| name.to_lowercase());
    Ok(names)
}
