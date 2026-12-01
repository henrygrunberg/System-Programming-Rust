#[derive(Clone, Copy, PartialEq)]
pub enum Condition {
    Always,
    IfSucceeded,
    IfFailed,
}

impl Condition {
    pub fn is_met(self, previous_succeeded: bool) -> bool {
        match self {
            Condition::Always => true,
            Condition::IfSucceeded => previous_succeeded,
            Condition::IfFailed => !previous_succeeded,
        }
    }

    fn after(operator: &str) -> Option<Condition> {
        match operator {
            ";" => Some(Condition::Always),
            "&&" => Some(Condition::IfSucceeded),
            "||" => Some(Condition::IfFailed),
            _ => None,
        }
    }
}

pub struct Pipeline<'a> {
    pub condition: Condition,
    pub commands: Vec<&'a [&'a str]>,
}

pub fn is_operator(word: &str) -> bool {
    word == "|" || Condition::after(word).is_some()
}

pub fn parse<'a>(words: &'a [&'a str]) -> Result<Vec<Pipeline<'a>>, String> {
    let mut pipelines = Vec::new();
    let mut condition = Condition::Always;
    let mut start = 0;

    for (index, word) in words.iter().enumerate() {
        if let Some(next_condition) = Condition::after(word) {
            pipelines.push(pipeline(condition, &words[start..index])?);
            condition = next_condition;
            start = index + 1;
        }
    }

    let rest = &words[start..];
    // A trailing `;` (or an empty line) is fine, a trailing `&&` or `||` is not.
    if !rest.is_empty() || condition != Condition::Always {
        pipelines.push(pipeline(condition, rest)?);
    }
    Ok(pipelines)
}

fn pipeline<'a>(condition: Condition, words: &'a [&'a str]) -> Result<Pipeline<'a>, String> {
    let commands: Vec<_> = words.split(|word| *word == "|").collect();
    if commands.iter().any(|command| command.is_empty()) {
        return Err("syntax error: missing command".to_string());
    }
    Ok(Pipeline { condition, commands })
}
