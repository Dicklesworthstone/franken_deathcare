//! The commands that a Markdown document shows: lines of a fenced block and code spans that start
//! with `fdcare` or with the first word of a verb.

use std::collections::BTreeSet;

/// One command as shown: the line it starts on, and its words after the program name.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Example {
    pub line: usize,
    pub args: Vec<String>,
}

/// Every command in `markdown`. `heads` holds the first word of each verb.
///
/// Usage notation is written out: `[--limit N]` is shown as given, and `a|b` gives one command for
/// each choice.
pub fn examples(markdown: &str, heads: &BTreeSet<&str>) -> Vec<Example> {
    let mut out = Vec::new();
    let mut fenced = false;
    let mut paragraph = String::new();
    let mut lines = markdown.lines().enumerate();
    while let Some((index, line)) = lines.next() {
        let text = line.trim();
        if text.starts_with("```") {
            spans(&paragraph, index, heads, &mut out);
            paragraph.clear();
            fenced = !fenced;
        } else if fenced {
            let mut command = text.to_owned();
            while command.ends_with('\\') {
                command.pop();
                command.push_str(lines.next().map_or("", |(_, more)| more.trim()));
            }
            // What follows one of these belongs to the shell.
            let words = command
                .split_whitespace()
                .take_while(|word| !matches!(*word, "|" | ">" | "#" | ";" | "&&"));
            add(words.collect(), index + 1, heads, &mut out);
        } else if text.is_empty() {
            spans(&paragraph, index, heads, &mut out);
            paragraph.clear();
        } else {
            paragraph.push_str(line);
            paragraph.push('\n');
        }
    }
    spans(&paragraph, markdown.lines().count(), heads, &mut out);
    out
}

/// The code spans of the paragraph that ends before line `end` (counted from 0).
fn spans(paragraph: &str, end: usize, heads: &BTreeSet<&str>, out: &mut Vec<Example>) {
    let first_line = end + 1 - paragraph.lines().count();
    let mut rest = paragraph;
    while let Some(open) = rest.find('`') {
        let ticks = rest[open..].bytes().take_while(|b| *b == b'`').count();
        let inside = &rest[open + ticks..];
        let Some(length) = closing(inside, ticks) else {
            rest = inside;
            continue;
        };
        let before = &paragraph[..paragraph.len() - inside.len()];
        let line = first_line + before.matches('\n').count();
        add(
            inside[..length].split_whitespace().collect(),
            line,
            heads,
            out,
        );
        rest = &inside[length + ticks..];
    }
}

/// Where the run of exactly `ticks` backticks that closes a span starts.
fn closing(text: &str, ticks: usize) -> Option<usize> {
    let mut at = 0;
    while let Some(found) = text[at..].find('`') {
        let start = at + found;
        let run = text[start..].bytes().take_while(|b| *b == b'`').count();
        if run == ticks {
            return Some(start);
        }
        at = start + run;
    }
    None
}

/// Adds what `words` show, if that is a command. `case` alone is a word about cases, `case show` a
/// command, and `world = "sim:W-demo"` a line of a configuration file.
fn add(mut words: Vec<&str>, line: usize, heads: &BTreeSet<&str>, out: &mut Vec<Example>) {
    let named = words.first() == Some(&"fdcare");
    if named {
        words.remove(0);
    }
    let command = match words[..] {
        [] => false,
        [_] => named,
        [head, next, ..] => {
            named
                || (heads.contains(head)
                    && next.starts_with(|c: char| c.is_ascii_lowercase() || c == '-'))
        }
    };
    if command {
        let all = written_out(&words).into_iter();
        out.extend(all.map(|args| Example { line, args }));
    }
}

/// Usage notation as commands: the first choice everywhere, then each other choice in its place.
fn written_out(words: &[&str]) -> Vec<Vec<String>> {
    let choices: Vec<Vec<String>> = words
        .iter()
        .map(|word| word.trim_matches(['[', ']']).replace('"', ""))
        .filter(|word| !matches!(word.as_str(), "" | "|" | "..." | "…"))
        .map(|word| {
            if word.contains('|') {
                let word = word.trim_matches(['<', '>']);
                word.split('|').map(str::to_owned).collect()
            } else {
                vec![word]
            }
        })
        .collect();
    let first: Vec<String> = choices.iter().map(|choice| choice[0].clone()).collect();
    let mut out = vec![first.clone()];
    for (at, choice) in choices.iter().enumerate() {
        for other in &choice[1..] {
            let mut args = first.clone();
            args[at].clone_from(other);
            out.push(args);
        }
    }
    out
}
