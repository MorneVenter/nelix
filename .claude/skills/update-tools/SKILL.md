---
name: update-tools
description: Go over every pinned version in `nelix-tools/tools.toml` (language servers, linters, formatters, Node.js and Python), decide for each whether the latest stable release is right for Nelix, and update, check and report. Use when asked to update, bump or review tool or language server versions, or before a release.
---

# Update the tools that Nelix installs

People get these versions with the next release of Nelix, without choosing them. The goal is the newest version that works well for them, which isn't always the newest one. Look at every tool, decide with evidence, and leave a tool alone when in doubt.

This covers `nelix-tools/tools.toml` and `nelix-tools/locks`. Dependabot updates Rust crates and GitHub Actions, and grammars in `languages.toml` are a separate task.

## 1. Find the latest stable versions

List what is pinned:

```sh
grep -E '^(name|version|requires|npm|go|runtime) = ' nelix-tools/tools.toml
```

Then look up every tool, several at once. Never rely on memory for a version.

| Source | Latest version |
| --- | --- |
| GitHub releases | `git ls-remote --tags --refs --sort=-v:refname https://github.com/<owner>/<repo> '<pattern>'` |
| npm | `npm view <package> dist-tags.latest engines time.modified` |
| gopls | `curl -sS https://proxy.golang.org/golang.org/x/tools/gopls/@latest` |
| csharp-ls | `curl -sS https://api.nuget.org/v3-flatcontainer/csharp-ls/index.json` |
| jdtls | `curl -sS https://download.eclipse.org/jdtls/milestones/`, then `<version>/latest.txt` there for the file name |
| Node.js | `curl -sS https://nodejs.org/dist/index.json`, the newest entry where `lts` isn't `false` |
| Python | the newest tag of `astral-sh/python-build-standalone`, then `SHA256SUMS` among the files of that release, which lists the Python versions in it |

- The owner and repository are in the download address. Take the pattern from the address too, such as `'v*'`, `'[0-9]*'` or `'@biomejs/biome@*'`. Without one, old tags in another style can sort first: Ruff's `v0.4.10` comes before `0.17.8`.
- A tag isn't always a stable release. Leave out alpha, beta, rc, nightly and snapshot versions, and check that the tag has release files. clangd also has tags that are dates, for example.
- If a source can't be reached, say so in the report. Don't guess.

## 2. Decide

Read the release notes or changelog of everything between the pinned and the new version, not only the last one. Then choose one:

- **Update:** the normal result for patch and minor releases with nothing below against them.
- **Update to an older version than the latest:** when only the latest has a problem.
- **Hold:** keep the pinned version, for a reason you can name.

Reasons to hold, or to look for a version in between:

- **It needs a newer toolchain** than most people have. Java, .NET, Go and Rust aren't installed by Nelix, so raising `min-version` of a `[[program]]` takes the tool away from people. Raise it only once the newer toolchain is a long-term release that is widely installed.
- **It needs a newer runtime** than the pinned Node.js or Python. Compare `engines.node` of npm packages. Updating the runtime first may solve it.
- **A platform is gone.** Every platform in `downloads` needs a file in the new release. Dropping one takes the tool away from its users.
- **It breaks how Nelix uses it:** changed command names, arguments, settings or output, or removed language server features. Compare with the `[[language]]` entries in `tools.toml` and with `[language-server.*]` in `languages.toml`.
- **It behaves differently for users:** a formatter that changes its default style reformats people's files. That can be right, but needs a line in `CHANGELOG.md`.
- **It is very new.** Wait until a release is about three days old, longer for a `.0` of a major version, and look in its issue tracker for serious regressions. A fix for a security problem that affects Nelix users doesn't wait.
- **The license or publisher changed.** Stop and ask the user.

A security fix weighs in favor of updating. If it conflicts with a reason to hold, tell the user instead of deciding alone.

Special cases:

- **node:** stay on a long-term release line. Every npm tool runs on it.
- **python:** move to a new minor version, such as 3.14 to 3.15, only after it has had a few patch releases. jdtls runs on it.
- **jdtls and csharp-ls** are held for Java and .NET, as roadmap step 5.5.5 notes. Check whether that still applies: the readme of jdtls at the new tag names the Java version, and the folder `tools/net<version>` in the csharp-ls package names the .NET version.
- **typescript-language-server** has a second pin, `typescript`, in its `package.json` in `locks`. `tools-update` doesn't change that one. Update it by hand, and only to a version that the server supports. A new major version of TypeScript can lack the `tsserver` that the server starts.
- **golangci-lint and golangci-lint-langserver** have to work together. So do bash-language-server, shellcheck and shfmt.

## 3. Update

1. Change `version` in `tools.toml`. Correct the parts of addresses that `{version}` doesn't cover: the build date in the file name of jdtls, the release date of Python, which is in each address twice, and file names that the publisher changed.
2. When csharp-ls moves to another .NET, change `tools/net<version>` in `commands`, `min-version` of `dotnet`, and `dotnet-version` in `.github/workflows/tools-check.yml`. For jdtls, change `min-version` of `java` and `java-version`.
3. For a hold, write the reason in a comment above `version`, with what would end it. Remove a comment that no longer applies.
4. Fill in checksums, sizes and lock files. Always name the tools you changed: without names, this also renews the dependencies of tools you decided to leave alone.

   ```sh
   export NELIX_DISABLE_AUTO_GRAMMAR_BUILD=1
   cargo xtask tools-update <name> <name>
   ```

5. Read the diff. Only the chosen tools may change, and no checksum may change where the version and address didn't: that means the publisher replaced a file, so stop and tell the user. Look for unexpected new packages in the npm locks.

## 4. Check

```sh
cargo test -p nelix-tools
cargo xtask tools-check <name> <name>
```

- `tools-check` skips node and python without saying so. After updating one, name the tools that run on it: every `npm = true` tool for node, jdtls for python.
- Name tools that work together in one command. A server is tried only if all the tools it uses were named.
- It only proves that a server starts and a formatter formats. For a new major version or a changed server, also open a file with the `run-nelix` skill, and check diagnostics, completion and formatting.
- It covers this computer only, and fails if Go, Java or .NET is missing. Say which tools you couldn't try. `tools-check.yml` tries all of them on every platform in the pull request.

If a check fails, find out why. Fix it if Nelix has to adapt, otherwise go back to the pinned version and record a hold. Never loosen a check to let an update through.

## 5. Finish

1. Add a line to `CHANGELOG.md` only for what users notice, such as a new style of formatting or a newer Java. Routine updates don't need one.
2. Commit routine updates together, and each update that needed other changes by itself. Follow the `prepare-pr` skill, and open a pull request only if the user asked for one.
3. Report every tool, including those that didn't change, and use the same table in the pull request:

   | Tool | Pinned | Latest stable | Decision | Why |
   | --- | --- | --- | --- | --- |

   Below it, list what you couldn't look up or try, and any decision the user should make. If nothing needed an update, say so and don't commit anything.
