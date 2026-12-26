# Releases

Pushing a version tag to GitHub releases Nelix. The
[release workflow](../.github/workflows/release.yml) builds it for every platform,
tests it, installs and starts every package, and then waits for one approval. After
that it publishes everything on
[GitHub Releases](https://github.com/MorneVenter/nelix/releases): archives, Debian
packages and AppImages, the source with all grammars, the install script, and checksums.

Homebrew and winget follow in [milestone 10](../ROADMAP.md#m10-package-managers). Dry runs
already try the files for them, but nothing is published there.

> [!IMPORTANT]
> `26.12` is a beta. The first proper release, in 2027, has to wait until milestones 1 to
> 9 in the [roadmap](../ROADMAP.md) are done.

- [Set up once](#set-up-once)
- [Try a release first](#try-a-release-first)
- [Release](#release)
- [If something fails](#if-something-fails)
- [Withdraw a bad release](#withdraw-a-bad-release)
- [Check a download](#check-a-download)

## Set up once

Only the owner of the repository can do this. Without it, a release stops before it
publishes anything.

In the repository settings, under Environments, create an environment named `release`.
Turn on "Required reviewers" and add yourself. Leave "Prevent self-review" off if you are
the only reviewer. Under "Deployment branches and tags", choose "Selected branches and
tags" and add the tag rule `[0-9]*`.

## Try a release first

A dry run does everything except publish. It runs every Wednesday, and for pull
requests that change how Nelix is packaged. To start one yourself, open
[Release](https://github.com/MorneVenter/nelix/actions/workflows/release.yml) in the
Actions tab and choose "Run workflow".

The packages of a dry run are at the bottom of its page, under Artifacts. Use them to
try a version before you release it. They already have the final version number, so
don't pass them on as a release.

A dry run can't try the signing, the approval and the upload.

## Release

Versions are the year and month, such as `27.05` for May 2027. A later fix for that
version is `27.05.1`. Tags have exactly this form. `Cargo.toml` needs three numbers
without leading zeros: `27.5.0` and `27.5.1`.

1. On a branch:
   - Set `version` under `[workspace.package]` in `Cargo.toml`, and run `cargo check`
     to update `Cargo.lock`.
   - In `CHANGELOG.md`, give the version its date: `# 27.05 (2027-05-28)`. The text
     below that heading becomes the release notes. For a beta, say so in the first line:
     its number and its tag look like any other. Compare it with the
     [changes since the last release](https://github.com/MorneVenter/nelix/compare).
     Leave out what users don't notice, such as refactoring and CI.
   - In `contrib/Nelix.appdata.xml`, add the version with the same date at the top of
     `<releases>`:

     ```xml
     <release version="27.05" date="2027-05-28"/>
     ```

   - Run `cargo xtask release-check 27.05`. It says what doesn't agree.
2. Merge the branch, and wait until the checks on `master` pass.
3. Tag that commit and push the tag:

   ```sh
   git switch master && git pull
   git tag -s -m "27.05" 27.05
   git push origin 27.05
   ```

   Without a signing key, use `-a` in place of `-s`.
4. After about an hour, GitHub asks you to approve the release. Open the run, look at
   the results, and choose "Review deployments" to approve or reject it.
5. When the run is done, check the
   [release page](https://github.com/MorneVenter/nelix/releases). A few minutes
   later, the [documentation site](https://morneventer.github.io/nelix/) shows the new
   version.

## If something fails

**Before the approval,** nothing is public.

- If it was a passing problem, such as a download that failed, open the run and choose
  "Re-run failed jobs".
- If Nelix or the release files need a change, delete the tag, merge the fix, and tag
  the new commit:

  ```sh
  git push --delete origin 27.05
  git tag --delete 27.05
  ```

**While publishing,** choose "Re-run failed jobs" and approve again. This is always
safe. The files on GitHub become public together, once all of them have arrived. A
release that is already public isn't changed.

Never move or reuse a tag after its release was public. Release a fix with the next
number instead.

## Withdraw a bad release

Release a fixed version if you can do that quickly. People who already installed the
bad one only get rid of it by updating. If it does harm, such as losing text, withdraw
it first:

1. **GitHub.** This removes the downloads. The release before it becomes the latest,
   which the install script then uses. The tag stays:

   ```sh
   gh release delete 27.05 --repo MorneVenter/nelix
   ```

2. **Documentation.** Run
   [Docs deploy](https://github.com/MorneVenter/nelix/actions/workflows/docs-deploy.yml)
   in the Actions tab, so that the site goes back to the release before it.
3. Say in `CHANGELOG.md`, below the heading of that version, that it was withdrawn and
   why. Then release the fix as `27.05.1`.

## Check a download

Nelix has no paid signing certificates, so macOS and Windows warn about files that were
downloaded in a browser. Every file has a checksum and a signed build record instead.
The record proves that this repository's release workflow built the file:

```sh
sha256sum --check --ignore-missing SHA256SUMS
gh attestation verify nelix-27.05-x86_64-linux.tar.xz --repo MorneVenter/nelix
```
