//! `draken tell` and `draken agent-hooks`: how a coding agent makes its monster move.

use std::env;
use std::fs::OpenOptions;
use std::io::{self, Write};
use std::os::unix::fs::OpenOptionsExt;

use toml::{Table, Value};

use crate::mood::{DONE, MARK_START, MARK_VARIABLE, NEEDS_YOU, TOLD, WORKING};

/// Not to make the device this process's own terminal, and not to wait when it takes nothing.
/// constant: O_NOCTTY and O_NONBLOCK as macOS defines them.
const FLAGS: i32 = 0x20000 | 0x0004;
/// How the device of a terminal begins. Nothing else is ever written to.
const DEVICES: &str = "/dev/tty"; // constant: the name macOS gives them

/// The words an agent can tell, for the help.
#[must_use]
pub fn words() -> String {
    TOLD.map(|(word, _)| word).join(", ")
}

/// Tells the terminal this process runs in how the agent feels. Outside Draken it does nothing.
///
/// # Errors
/// When the word is none of `words`, or the terminal takes nothing.
pub fn tell(word: &str) -> io::Result<()> {
    if !TOLD.iter().any(|(known, _)| *known == word) {
        return Err(io::Error::new(
            io::ErrorKind::InvalidInput,
            format!("say one of: {}", words()),
        ));
    }
    let (Some(token), device) = (env::var_os(MARK_VARIABLE), env::var("DRAKEN_TTY")) else {
        return Ok(());
    };
    // A shell other than zsh does not say which device it has; then it is the one of this process.
    let device = device.unwrap_or_else(|_| DEVICES.to_owned());
    if !device.starts_with(DEVICES) {
        return Ok(());
    }
    let mark = format!("\x1b]2;{MARK_START}{}:{word}\x07", token.to_string_lossy());
    OpenOptions::new()
        .write(true)
        .custom_flags(FLAGS)
        .open(device)?
        .write_all(mark.as_bytes())
}

/// What Claude Code has to be told once, for its settings file: which of its events is which word.
#[must_use]
pub fn agent_hooks(program: &str) -> String {
    let events = [
        ("Notification", NEEDS_YOU),
        ("UserPromptSubmit", WORKING),
        ("PostToolUse", WORKING),
        ("Stop", DONE),
    ];
    let quoted = program.replace('\'', r"'\''");
    let entry = |word: &str| {
        let hook = Table::from_iter([
            ("type".to_owned(), Value::from("command")),
            (
                "command".to_owned(),
                Value::from(format!("'{quoted}' tell {word}")),
            ),
        ]);
        Value::from(vec![Value::from(Table::from_iter([(
            "hooks".to_owned(),
            Value::from(vec![Value::from(hook)]),
        )]))])
    };
    let hooks: Table = events
        .iter()
        .map(|(event, word)| ((*event).to_owned(), entry(word)))
        .collect();
    let mut text = String::new();
    json(
        &Value::from(Table::from_iter([("hooks".to_owned(), Value::from(hooks))])),
        0,
        &mut text,
    );
    text.push('\n');
    text
}

/// Writes tables, lists and texts as JSON; nothing else is in the hooks.
fn json(value: &Value, depth: usize, into: &mut String) {
    let (open, close, parts): (char, char, Vec<(Option<&str>, &Value)>) = match value {
        Value::Table(table) => (
            '{',
            '}',
            table
                .iter()
                .map(|(name, value)| (Some(name.as_str()), value))
                .collect(),
        ),
        Value::Array(list) => ('[', ']', list.iter().map(|value| (None, value)).collect()),
        Value::String(text) => return quote(text, into),
        Value::Integer(_) | Value::Float(_) | Value::Boolean(_) | Value::Datetime(_) => {
            return quote(&value.to_string(), into);
        }
    };
    let line = |depth: usize| format!("\n{}", "  ".repeat(depth));
    into.push(open);
    for (index, (name, value)) in parts.iter().enumerate() {
        into.push_str(if index > 0 { "," } else { "" });
        into.push_str(&line(depth + 1));
        if let Some(name) = name {
            quote(name, into);
            into.push_str(": ");
        }
        json(value, depth + 1, into);
    }
    into.push_str(&line(depth));
    into.push(close);
}

fn quote(text: &str, into: &mut String) {
    into.push('"');
    for char in text.chars() {
        match char {
            '"' | '\\' => into.extend(['\\', char]),
            char if char.is_control() => into.push_str(&format!("\\u{:04x}", u32::from(char))),
            char => into.push(char),
        }
    }
    into.push('"');
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_hooks_are_quoted_for_the_shell_and_for_json() {
        let text = agent_hooks("/Users/o'neil/\"k\"/draken");
        assert!(
            text.contains(r#""command": "'/Users/o'\\''neil/\"k\"/draken' tell needs-you""#),
            "{text}"
        );
        assert_eq!(text.matches('{').count(), text.matches('}').count());
        assert_eq!(text.matches('[').count(), text.matches(']').count());
    }

    #[test]
    fn an_unknown_word_is_refused() {
        assert_eq!(
            tell("hungry").unwrap_err().kind(),
            io::ErrorKind::InvalidInput
        );
        assert_eq!(words(), "needs-you, working, done, failed, ready");
    }
}
