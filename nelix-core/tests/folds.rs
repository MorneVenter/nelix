//! What folds in each language that has a fold query.

use nelix_core::{Rope, Syntax, config::default_lang_loader, folding::find_folds};

/// Checks the folds of `marked` without its marks: `▸` for a line that folds the ones below it,
/// and `│` for each fold that hides a line.
#[track_caller]
fn check(language: &str, marked: &str) {
    let loader = default_lang_loader();
    let id = loader
        .language_for_name(language)
        .unwrap_or_else(|| panic!("no language {language}"));
    let marked = marked.strip_prefix('\n').unwrap_or(marked);
    let source: String = marked
        .split_inclusive('\n')
        .map(|line| line.trim_start_matches(['▸', '│']))
        .collect();
    let text = Rope::from(source);
    let text = text.slice(..);
    // Longer than usual, because a busy computer can take long to load embedded languages.
    let timeout = std::time::Duration::from_secs(60);
    let syntax = Syntax::with_timeout(text, id, timeout, &loader)
        .expect("the language should have a grammar");
    let folds = find_folds(text, Some(&syntax), &loader, 0..text.len_lines(), 4);

    let actual: String = text
        .lines()
        .enumerate()
        .map(|(number, line)| {
            let hiding = folds
                .iter()
                .filter(|fold| fold.header < number && number <= fold.last_hidden)
                .count();
            let is_header = folds.iter().any(|fold| fold.header == number);
            let marker = if is_header { "▸" } else { "" };
            format!("{}{marker}{line}", "│".repeat(hiding))
        })
        .collect();
    assert!(
        marked == actual,
        "wrong folds in {language}\n--- expected\n{marked}\n--- actual\n{actual}"
    );
}

#[test]
fn rust() {
    check(
        "rust",
        r#"
▸use std::{
│    fmt,
│};
│use std::io;

▸use std::{
│    mem,
};

▸/// Documentation
│/// goes on here.
▸fn main() {
│▸    if true {
││        one();
│▸    } else {
││        two();
│    }
│▸    match x {
││        1 => (),
││        _ => (),
│    }
}

▸struct Point {
│    x: i32,
}

fn short() {}
"#,
    );
}

#[test]
fn python() {
    check(
        "python",
        r#"
▸import os
│import sys

▸class Greeter:
│▸    def greet(self):
││▸        if self.name:
│││            print("hello")
││▸        else:
│││            pass

▸names = [
│    "a",
│    "b",
]
"#,
    );
}

#[test]
fn typescript() {
    check(
        "typescript",
        r#"
▸interface Shape {
│    area: number;
}

▸class Square implements Shape {
│▸    get area() {
││        return 4;
│    }
}

▸enum Color {
│    Red,
}
"#,
    );
    check(
        "tsx",
        r#"
▸const App = () => {
│▸    return (
││▸        <div>
│││            <b>text</b>
││        </div>
│    );
};
"#,
    );
}

#[test]
fn javascript() {
    check(
        "javascript",
        r#"
▸/*
│ * A comment
│ */
let after = 1; // Not a part of
// this comment.
▸function greet(name) {
│▸    switch (name) {
││▸        case "a":
│││            return 1;
│    }
│▸    const options = {
││        loud: true,
│    };
}
"#,
    );
    check(
        "jsx",
        r#"
▸const App = () => {
│▸    return (
││▸        <div>
│││            <b>text</b>
││        </div>
│    );
};
"#,
    );
}

#[test]
fn go() {
    check(
        "go",
        r#"
package main

▸import (
│	"fmt"
│	"os"
)

▸type Point struct {
│	X int
}

▸func main() {
│▸	for {
││		fmt.Println()
│	}
}
"#,
    );
}

#[test]
fn c() {
    check(
        "c",
        r#"
▸#include <stdio.h>
│#include <stdlib.h>

▸struct point {
│    int x;
};

▸int main(void)
│{
│▸    while (1) {
││        puts("x");
│    }
│    return 0;
}
"#,
    );
}

#[test]
fn cpp() {
    check(
        "cpp",
        r#"
▸namespace shapes {
│
│▸class Square {
││public:
││▸    int area() {
│││        return 4;
││    }
│};

}
"#,
    );
}

#[test]
fn java() {
    check(
        "java",
        r#"
▸import java.util.List;
│import java.util.Map;

▸class Greeter {
│▸    void greet() {
││▸        try {
│││            run();
││▸        } catch (Exception e) {
│││            stop();
││        }
│    }
}
"#,
    );
}

#[test]
fn c_sharp() {
    check(
        "c-sharp",
        r#"
▸using System;
│using System.Text;

▸class Greeter
│{
│▸    void Greet()
││    {
││        Run();
│    }
}
"#,
    );
}

#[test]
fn lua() {
    check(
        "lua",
        r#"
▸local function greet(name)
│▸  if name then
││    print(name)
││▸  else
│││    print("nobody")
│  end
end

▸local options = {
│  loud = true,
}
"#,
    );
}

#[test]
fn bash() {
    check(
        "bash",
        r#"
▸greet() {
│▸    if [ -n "$1" ]; then
││        echo "$1"
│    fi
│▸    for name in a b; do
││        echo "$name"
│    done
}
"#,
    );
}

#[test]
fn html() {
    check(
        "html",
        r#"
▸<html>
│▸  <body>
││    <p>text</p>
││▸    <ul>
│││      <li>item</li>
││    </ul>
│  </body>
</html>
"#,
    );
}

#[test]
fn css() {
    check(
        "css",
        r#"
▸body {
│  color: red;
}

▸@media print {
│▸  p {
││    color: black;
│  }
}
"#,
    );
}

#[test]
fn json() {
    check(
        "json",
        r#"
▸{
│▸  "list": [
││    1,
││    2
│  ],
│▸  "object": {
││    "key": null
│  }
}
"#,
    );
}

#[test]
fn yaml() {
    check(
        "yaml",
        r#"
▸first:
│▸  nested:
││    key: value
│  other: 1
▸list:
│  - a
│  - b
"#,
    );
}

#[test]
fn other_languages_fold_by_indentation() {
    check(
        "ruby",
        r#"
▸def greet
│▸  if name
││    puts name
│  end
end
"#,
    );
}

/// Searching these for folds is slow, so they are treated differently.
#[test]
fn very_long_lines() {
    let line = "call();".repeat(500);
    let marked = format!(
        "{line}\n▸{line}call({{\n│    a: 1,\n}});\n▸{line}/* a\n│ * comment\n│ */\n▸if (a) {{\n│    {line}\n}}\n"
    );
    check("javascript", &marked);
}
