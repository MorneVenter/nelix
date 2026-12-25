//! Checks what the documentation says against the code: examples of config files, themes and
//! queries, and the names of `:` commands.

use std::{fs, path::Path};

use nelix_core::tree_sitter::query::Query;
use nelix_loader::config_file::mistakes::Mistake;
use nelix_term::commands::TYPABLE_COMMAND_MAP;

use crate::{DynError, path};

/// Pages that are about the commands of another editor too.
const OTHER_COMMANDS: &[&str] = &["from-vim.md"];

pub fn run() -> Result<(), DynError> {
    let root = path::project_root();
    let mut files = vec![root.join("README.md"), root.join("runtime/tutor")];
    for dir in ["book/src", "book/src/guides", "docs"] {
        for entry in fs::read_dir(root.join(dir))? {
            let path = entry?.path();
            if path.extension().is_some_and(|extension| extension == "md") {
                files.push(path);
            }
        }
    }
    files.sort();

    let mut checked = 0;
    let mut errors = 0;
    for file in files {
        let text = fs::read_to_string(&file)?.replace("\r\n", "\n");
        let name = file.strip_prefix(&root)?.display();
        let mut report = |line: usize, message: String| {
            errors += 1;
            eprintln!("{name}:{line}: {message}");
        };
        let (examples, prose) = split(&text);
        for example in &examples {
            let problems = check_example(example)?;
            checked += 1;
            for (line, message) in problems {
                report(example.line + line, message);
            }
        }
        let has_other_commands =
            |page: &&str| file.file_name().is_some_and(|name| name == Path::new(page));
        if OTHER_COMMANDS.iter().any(has_other_commands) {
            continue;
        }
        for (line, text) in prose {
            for command in typed_commands(text) {
                checked += 1;
                if !TYPABLE_COMMAND_MAP.contains_key(command) {
                    report(line, format!("there is no command `:{command}`"));
                }
            }
        }
    }
    if errors > 0 {
        return Err(format!("Docs check failed: {errors} mistake(s)").into());
    }
    println!("Docs check succeeded ({checked} examples and commands)");
    Ok(())
}

struct Example<'a> {
    /// The line of the opening fence, counted from 1.
    line: usize,
    /// What follows the fence, such as `toml` or `tsq,rust`.
    info: &'a str,
    text: String,
}

/// Takes the code blocks out of a page. The other lines come with their number.
fn split(page: &str) -> (Vec<Example<'_>>, Vec<(usize, &str)>) {
    let mut examples: Vec<Example> = Vec::new();
    let mut prose = Vec::new();
    // The indentation of the open fence, which the code in a list has too.
    let mut fence = None;
    for (index, line) in page.lines().enumerate() {
        let content = line.trim_start();
        match (fence, content.strip_prefix("```")) {
            (None, Some(info)) => {
                fence = Some(line.len() - content.len());
                examples.push(Example {
                    line: index + 1,
                    info: info.trim(),
                    text: String::new(),
                });
            }
            (Some(_), Some("")) => fence = None,
            (Some(indent), _) => {
                let example = examples.last_mut().expect("an open fence has an example");
                example.text += line.get(indent..).unwrap_or(content);
                example.text.push('\n');
            }
            (None, None) => prose.push((index + 1, line)),
        }
    }
    (examples, prose)
}

/// The mistakes in an example, each with its line counted from 1.
fn check_example(example: &Example) -> Result<Vec<(usize, String)>, DynError> {
    let (kind, detail) = example.info.split_once(',').unwrap_or((example.info, ""));
    let problems = match (kind, detail) {
        ("toml", "theme") => check_theme(&example.text)?,
        ("toml", "") => match example.text.parse::<toml::Table>() {
            Err(error) => vec![(0, error.message().to_owned())],
            Ok(table) => {
                let is_languages = ["language", "language-server", "grammar", "use-grammars"]
                    .iter()
                    .any(|key| table.contains_key(*key));
                let mistakes = if is_languages {
                    nelix_core::config::mistakes_in_languages(&example.text)
                } else {
                    nelix_term::config::mistakes_in(&example.text)
                };
                mistakes.iter().map(describe).collect()
            }
        },
        ("tsq", "") => vec![(0, "name the grammar, as in `tsq,rust`".to_owned())],
        ("tsq", grammar) => match nelix_loader::grammar::get_language(grammar)? {
            None => vec![(0, format!("the grammar `{grammar}` isn't built"))],
            Some(grammar) => match Query::new(grammar, &example.text, |_, _| Ok(())) {
                Ok(_) => Vec::new(),
                Err(error) => vec![(0, error.to_string())],
            },
        },
        _ => Vec::new(),
    };
    Ok(problems)
}

fn describe(mistake: &Mistake) -> (usize, String) {
    (mistake.line.unwrap_or(0), mistake.to_string())
}

fn check_theme(text: &str) -> Result<Vec<(usize, String)>, DynError> {
    let dir = tempfile::tempdir()?;
    fs::create_dir(dir.path().join("themes"))?;
    fs::write(dir.path().join("themes/example.toml"), text)?;
    let loader = nelix_view::theme::Loader::new(&[dir.path().to_owned(), path::runtime()]);
    Ok(match loader.load_with_warnings("example") {
        Ok((_, warnings)) => warnings.into_iter().map(|warning| (0, warning)).collect(),
        Err(error) => vec![(0, error.to_string())],
    })
}

/// The names of the `:` commands in the inline code of a line.
fn typed_commands(line: &str) -> impl Iterator<Item = &str> {
    line.split('`')
        .skip(1)
        .step_by(2)
        .filter_map(|code| code.strip_prefix(':'))
        .filter_map(|command| command.split([' ', '<', '\\']).next())
        .filter(|name| name.starts_with(|first: char| first.is_ascii_alphabetic()))
}

#[cfg(test)]
mod test {
    use super::*;

    fn problems(info: &str, text: &str) -> Vec<(usize, String)> {
        let page = format!("Some text.\n\n```{info}\n{text}\n```\n");
        let (examples, prose) = split(&page);
        assert_eq!(prose, [(1, "Some text."), (2, "")]);
        assert_eq!((examples.len(), examples[0].line), (1, 3));
        check_example(&examples[0]).unwrap()
    }

    #[test]
    fn mistakes_in_examples_are_found() {
        assert!(problems("toml", "[keys.normal]\na = \"undo\"").is_empty());
        assert_eq!(problems("toml", "[keys.normal]\na = \"undoo\"").len(), 1);
        assert_eq!(
            problems("toml", "[[language]]\nname = \"rust\"\nx = 1").len(),
            1
        );
        assert!(problems("toml,theme", "\"ui.text\" = \"red\"").is_empty());
        assert_eq!(problems("toml,theme", "\"ui.text\" = \"reddish\"").len(), 1);
        assert_eq!(problems("tsq", "(a) @b").len(), 1);
    }

    #[test]
    fn commands_are_found_in_inline_code() {
        let commands: Vec<_> =
            typed_commands("`:w!` or `:open a.txt`, `x`, `:123` and `:`").collect();
        assert_eq!(commands, ["w!", "open"]);
    }
}
