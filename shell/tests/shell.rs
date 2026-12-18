use std::fs;
use std::io::Write;
use std::path::{Path, PathBuf};
use std::process::{Command, Output, Stdio};

fn shell_binary() -> String {
    std::env::var("SHELL_UNDER_TEST").unwrap_or_else(|_| env!("CARGO_BIN_EXE_shell").to_string())
}

fn fresh_dir(test_name: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("shell-test-{test_name}-{}", std::process::id()));
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(&dir).unwrap();
    dir.canonicalize().unwrap()
}

fn run(dir: &Path, script: &str) -> Output {
    let mut child = Command::new(shell_binary())
        .current_dir(dir)
        .env("HOME", dir)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .unwrap();
    child.stdin.take().unwrap().write_all(script.as_bytes()).unwrap();
    child.wait_with_output().unwrap()
}

fn stdout(output: &Output) -> String {
    String::from_utf8_lossy(&output.stdout).trim().to_string()
}

#[test]
fn pwd_prints_current_directory() {
    let dir = fresh_dir("pwd");
    let output = run(&dir, "pwd\n");
    assert_eq!(stdout(&output), dir.to_str().unwrap());
    assert_eq!(output.status.code(), Some(0));
}

#[test]
fn cd_changes_directory() {
    let dir = fresh_dir("cd");
    fs::create_dir(dir.join("sub")).unwrap();
    let output = run(&dir, "cd sub\npwd\ncd ..\npwd\n");
    assert_eq!(stdout(&output), format!("{0}/sub\n{0}", dir.display()));
}

#[test]
fn cd_to_missing_directory_fails() {
    let dir = fresh_dir("cd_missing");
    let output = run(&dir, "cd missing\n");
    assert_eq!(output.status.code(), Some(1));
    assert!(!output.stderr.is_empty());
}

#[test]
fn ls_lists_sorted_names_without_hidden_files() {
    let dir = fresh_dir("ls");
    for name in ["b.txt", "a.txt", ".hidden"] {
        fs::write(dir.join(name), "").unwrap();
    }
    let output = run(&dir, "ls\n");
    assert_eq!(stdout(&output), "a.txt\nb.txt");
    assert_eq!(output.status.code(), Some(0));
}

#[test]
fn ls_of_missing_path_fails_on_stderr_only() {
    let dir = fresh_dir("ls_missing");
    let output = run(&dir, "ls missing\n");
    assert_eq!(stdout(&output), "");
    assert!(!output.stderr.is_empty());
    assert_eq!(output.status.code(), Some(1));
}

#[test]
fn alias_expands_recursively() {
    let dir = fresh_dir("alias_recursive");
    let output = run(&dir, "alias a=echo\nalias b=a\nalias c=\"b foo\"\nc\n");
    assert_eq!(stdout(&output), "foo");
}

#[test]
fn alias_prints_definitions() {
    let dir = fresh_dir("alias_print");
    let output = run(&dir, "alias hi=\"echo hi\"\nalias hi\n");
    assert_eq!(stdout(&output), "alias hi='echo hi'");
}

#[test]
fn redirects_write_and_append_to_files() {
    let dir = fresh_dir("redirect");
    run(&dir, "echo one > out.txt\necho two >> out.txt\nls missing 2> err.txt\nls missing 2>> err.txt\n");
    assert_eq!(fs::read_to_string(dir.join("out.txt")).unwrap(), "one\ntwo\n");
    assert_eq!(fs::read_to_string(dir.join("err.txt")).unwrap().lines().count(), 2);
}

#[test]
fn pipes_connect_builtins_and_external_commands() {
    let dir = fresh_dir("pipe");
    fs::write(dir.join("a.txt"), "").unwrap();
    fs::write(dir.join("b.txt"), "").unwrap();
    let output = run(&dir, "ls | sort -r | tr a-z A-Z\n");
    assert_eq!(stdout(&output), "B.TXT\nA.TXT");
}

#[test]
fn star_expands_to_matching_files() {
    let dir = fresh_dir("glob");
    for name in ["b.txt", "a.txt", "c.log"] {
        fs::write(dir.join(name), "").unwrap();
    }
    let output = run(&dir, "echo *.txt\necho *.md\n");
    assert_eq!(stdout(&output), "a.txt b.txt\n*.md");
}

#[test]
fn tilde_and_dot_slash_expand_to_paths() {
    let dir = fresh_dir("tilde");
    let output = run(&dir, "echo ~ ./file\n");
    assert_eq!(stdout(&output), format!("{0} {0}/file", dir.display()));
}

#[test]
fn quotes_and_variables() {
    let dir = fresh_dir("quotes");
    let output = run(&dir, "FOO=123\necho '$FOO  x' \"$FOO  x\" [$UNSET]\n");
    assert_eq!(stdout(&output), "$FOO  x 123  x []");
}

#[test]
fn and_or_and_semicolon_chaining() {
    let dir = fresh_dir("chaining");
    let output = run(&dir, "false && echo no; true || echo no; true && echo yes; false || echo also\n");
    assert_eq!(stdout(&output), "yes\nalso");
}

#[test]
fn exit_status_is_kept_in_question_mark() {
    let dir = fresh_dir("status");
    let output = run(&dir, "false; echo $?; false\n");
    assert_eq!(stdout(&output), "1");
    assert_eq!(output.status.code(), Some(1));
}

#[test]
fn exit_uses_given_code() {
    let dir = fresh_dir("exit");
    let output = run(&dir, "exit 3\necho unreachable\n");
    assert_eq!(stdout(&output), "");
    assert_eq!(output.status.code(), Some(3));
}

#[test]
fn wait_blocks_until_background_job_ends() {
    let dir = fresh_dir("wait");
    let output = run(&dir, "bash -c \"sleep 1; echo -n here\" &\nwait\necho -n \" there\"\n");
    assert_eq!(stdout(&output), "here there");
}

#[test]
fn background_job_does_not_block() {
    let dir = fresh_dir("background");
    let output = run(&dir, "bash -c \"sleep 1; echo -n late\" &\necho -n early\nwait\n");
    assert_eq!(stdout(&output), "earlylate");
    assert!(String::from_utf8_lossy(&output.stderr).starts_with('['));
}
