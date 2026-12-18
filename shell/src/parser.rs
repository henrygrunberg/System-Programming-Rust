use pest::Parser;
use pest::iterators::Pair;
use pest_derive::Parser;

#[derive(Parser)]
#[grammar = "shell.pest"]
struct ShellParser;

#[derive(Clone, Copy)]
pub enum Condition {
    Always,
    IfSucceeded,
    IfFailed,
}

pub struct Pipeline {
    pub condition: Condition,
    pub commands: Vec<Command>,
    pub background: bool,
}

#[derive(Default)]
pub struct Command {
    pub assignments: Vec<(String, Word)>,
    pub words: Vec<Word>,
    pub redirects: Vec<Redirect>,
}

pub struct Redirect {
    pub stderr: bool,
    pub append: bool,
    pub target: Word,
}

pub type Word = Vec<Part>;

#[derive(Clone)]
pub enum Part {
    Unquoted(String),
    Quoted(String),
    Variable(String),
}

pub fn parse(line: &str) -> Result<Vec<Pipeline>, String> {
    let parsed = ShellParser::parse(Rule::line, line).map_err(|e| e.to_string())?.next().expect("a parse always yields `line`");

    let mut pipelines: Vec<Pipeline> = Vec::new();
    let mut condition = Condition::Always;
    for pair in parsed.into_inner() {
        match pair.as_rule() {
            Rule::pipeline => {
                pipelines.push(Pipeline { condition, commands: pair.into_inner().map(command).collect(), background: false })
            }
            Rule::and => condition = Condition::IfSucceeded,
            Rule::or => condition = Condition::IfFailed,
            Rule::then => condition = Condition::Always,
            Rule::background => {
                pipelines.last_mut().expect("`&` always follows a pipeline").background = true;
                condition = Condition::Always;
            }
            Rule::EOI => {}
            _ => unreachable!(),
        }
    }
    Ok(pipelines)
}

pub fn parse_words(text: &str) -> Result<Vec<Word>, String> {
    let words = ShellParser::parse(Rule::words, text).map_err(|e| e.to_string())?.next().expect("a parse always yields `words`");
    Ok(words.into_inner().filter(|pair| pair.as_rule() == Rule::word).map(word).collect())
}

fn command(pair: Pair<Rule>) -> Command {
    let mut command = Command::default();
    for argument in pair.into_inner() {
        match argument.as_rule() {
            Rule::assignment => command.assignments.push(assignment(argument)),
            Rule::redirect => command.redirects.push(redirect(argument)),
            Rule::word => command.words.push(word(argument)),
            _ => unreachable!(),
        }
    }
    command
}

fn assignment(pair: Pair<Rule>) -> (String, Word) {
    let mut inner = pair.into_inner();
    let name = inner.next().expect("an assignment starts with a name").as_str().to_string();
    let value = inner.next().map(word).unwrap_or_default();
    (name, value)
}

fn redirect(pair: Pair<Rule>) -> Redirect {
    let mut inner = pair.into_inner();
    let operator = inner.next().expect("a redirect starts with an operator").as_str();
    let target = word(inner.next().expect("a redirect ends with a target"));
    Redirect { stderr: operator.starts_with('2'), append: operator.ends_with(">>"), target }
}

fn word(pair: Pair<Rule>) -> Word {
    pair.into_inner()
        .map(|part| match part.as_rule() {
            Rule::unquoted => Part::Unquoted(part.as_str().to_string()),
            Rule::variable => Part::Variable(part.as_str()[1..].to_string()),
            Rule::escape => Part::Quoted(part.as_str()[1..].to_string()),
            Rule::single_quoted_text | Rule::double_quoted_text => Part::Quoted(part.as_str().to_string()),
            _ => unreachable!(),
        })
        .collect()
}
