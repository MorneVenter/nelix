//! Icons from [Nerd Fonts](https://www.nerdfonts.com). Draw them only if
//! [`NerdFonts::is_enabled`](nelix_view::editor::NerdFonts::is_enabled) says so.

pub(super) const COMMAND: &str = "\u{f120}";
pub(super) const SEARCH: &str = "\u{f002}";
pub(super) const SHELL: &str = "\u{e795}";
pub(super) const INPUT: &str = "\u{f040}";

/// The icon of a file or folder. It is one column wide.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) struct Icon {
    pub glyph: &'static str,
    /// The theme scope with its color. Files of a similar kind share one.
    pub scope: &'static str,
}

const fn code(glyph: &'static str) -> Icon {
    let scope = "function";
    Icon { glyph, scope }
}

const fn markup(glyph: &'static str) -> Icon {
    let scope = "tag";
    Icon { glyph, scope }
}

const fn config(glyph: &'static str) -> Icon {
    let scope = "constant";
    Icon { glyph, scope }
}

const fn prose(glyph: &'static str) -> Icon {
    let scope = "string";
    Icon { glyph, scope }
}

const fn media(glyph: &'static str) -> Icon {
    let scope = "keyword";
    Icon { glyph, scope }
}

pub(super) const fn folder(is_open: bool) -> Icon {
    Icon {
        glyph: if is_open { "\u{f115}" } else { "\u{f114}" },
        scope: "ui.text.directory",
    }
}

/// The icon for a file with this name, which can be in any case.
pub(super) fn file(name: &str) -> Icon {
    let name = name.to_lowercase();
    if let Some(icon) = by_name(&name) {
        return icon;
    }
    let extension = name.rsplit_once('.').map(|(_, extension)| extension);
    extension.and_then(by_extension).unwrap_or(Icon {
        glyph: "\u{f15b}",
        scope: "ui.text",
    })
}

fn by_name(name: &str) -> Option<Icon> {
    Some(match name {
        "dockerfile"
        | "containerfile"
        | ".dockerignore"
        | "compose.yml"
        | "compose.yaml"
        | "docker-compose.yml"
        | "docker-compose.yaml" => config("\u{e7b0}"),
        ".gitignore" | ".gitattributes" | ".gitmodules" | ".gitconfig" | ".mailmap" => {
            config("\u{e702}")
        }
        "makefile" | "gnumakefile" | "justfile" | "cmakelists.txt" | ".editorconfig" => {
            config("\u{f013}")
        }
        "license" | "licence" | "license.md" | "license.txt" | "copying" | "notice" => {
            prose("\u{f24e}")
        }
        "package-lock.json" | "pnpm-lock.yaml" | "go.sum" => config("\u{f023}"),
        "go.mod" => config("\u{e627}"),
        "gemfile" | "rakefile" => code("\u{e739}"),
        ".bashrc" | ".bash_profile" | ".profile" | ".zshrc" | ".zshenv" => code(SHELL),
        ".vimrc" => code("\u{e62b}"),
        ".env" => config("\u{f084}"),
        _ => return None,
    })
}

fn by_extension(extension: &str) -> Option<Icon> {
    Some(match extension {
        "rs" => code("\u{e7a8}"),
        "py" | "pyi" | "ipynb" => code("\u{e73c}"),
        "js" | "mjs" | "cjs" => code("\u{e60c}"),
        "ts" | "mts" | "cts" => code("\u{e628}"),
        "jsx" | "tsx" => code("\u{e7ba}"),
        "go" => code("\u{e627}"),
        "c" => code("\u{e61e}"),
        "cpp" | "cc" | "cxx" | "c++" => code("\u{e61d}"),
        "h" | "hpp" | "hh" | "hxx" => code("\u{f0fd}"),
        "cs" => code("\u{f031b}"),
        "fs" | "fsi" | "fsx" => code("\u{e7a7}"),
        "java" | "jar" => code("\u{e738}"),
        "kt" | "kts" => code("\u{e634}"),
        "swift" => code("\u{e755}"),
        "scala" | "sc" => code("\u{e737}"),
        "rb" | "erb" | "gemspec" => code("\u{e739}"),
        "php" => code("\u{e608}"),
        "lua" => code("\u{e620}"),
        "pl" | "pm" => code("\u{e769}"),
        "zig" | "zon" => code("\u{e6a9}"),
        "hs" | "lhs" => code("\u{e777}"),
        "ex" | "exs" => code("\u{e62d}"),
        "erl" | "hrl" => code("\u{e7b1}"),
        "elm" => code("\u{e62c}"),
        "clj" | "cljs" | "cljc" | "edn" => code("\u{e768}"),
        "dart" => code("\u{e798}"),
        "r" | "rmd" => code("\u{f07d4}"),
        "jl" => code("\u{e624}"),
        "ml" | "mli" => code("\u{e67a}"),
        "vim" => code("\u{e62b}"),
        "sh" | "bash" | "zsh" | "fish" | "nu" => code(SHELL),
        "ps1" | "psm1" => code("\u{f0a0a}"),
        "scm" | "asm" | "s" | "wat" => code("\u{f1c9}"),

        "html" | "htm" => markup("\u{e736}"),
        "css" => markup("\u{e749}"),
        "scss" | "sass" => markup("\u{e603}"),
        "vue" => markup("\u{e6a0}"),
        "svelte" => markup("\u{e697}"),
        "xml" | "xsd" | "xsl" => markup("\u{f05c0}"),

        "json" | "jsonc" | "json5" => config("\u{e60b}"),
        "yaml" | "yml" => config("\u{e6a8}"),
        "toml" => config("\u{e6b2}"),
        "ini" | "conf" | "cfg" | "config" | "properties" => config("\u{f013}"),
        "nix" => config("\u{f313}"),
        "tf" | "tfvars" | "hcl" => config("\u{e69a}"),
        "graphql" | "gql" => config("\u{e662}"),
        "sql" | "db" | "sqlite" | "sqlite3" => config("\u{f1c0}"),
        "lock" => config("\u{f023}"),
        "pem" | "key" | "crt" | "pub" => config("\u{f084}"),

        "md" | "markdown" | "mdx" => prose("\u{e73e}"),
        "txt" | "log" | "rst" | "adoc" | "org" => prose("\u{f15c}"),
        "tex" | "bib" => prose("\u{e69b}"),
        "pdf" => prose("\u{f1c1}"),
        "doc" | "docx" | "odt" => prose("\u{f1c2}"),
        "xls" | "xlsx" | "ods" | "csv" | "tsv" => prose("\u{f1c3}"),
        "ppt" | "pptx" | "odp" => prose("\u{f1c4}"),

        "png" | "jpg" | "jpeg" | "gif" | "svg" | "webp" | "avif" | "bmp" | "ico" => {
            media("\u{f1c5}")
        }
        "mp3" | "wav" | "flac" | "ogg" | "m4a" => media("\u{f1c7}"),
        "mp4" | "mkv" | "mov" | "webm" | "avi" => media("\u{f1c8}"),
        "zip" | "tar" | "gz" | "xz" | "zst" | "bz2" | "7z" | "rar" => media("\u{f1c6}"),
        "ttf" | "otf" | "woff" | "woff2" => media("\u{f031}"),
        _ => return None,
    })
}

#[cfg(test)]
mod test {
    use super::*;

    #[test]
    fn a_whole_name_goes_before_the_extension() {
        assert_eq!(file("main.rs"), code("\u{e7a8}"));
        assert_eq!(file("a.b.RS"), file("main.rs"));
        assert_eq!(file("CMakeLists.txt"), file("Makefile"));
        assert_ne!(file("notes.txt"), file("Makefile"));
        assert_eq!(file("package-lock.json"), file("Cargo.lock"));
    }

    #[test]
    fn unknown_files_have_an_icon_too() {
        for name in ["", ".", "name", "name.", "a.unheard-of", ".rs.", "é.é"] {
            assert_eq!(file(name).scope, "ui.text", "{name}");
        }
    }
}
