> [!IMPORTANT]
> Releases are paused until every milestone in the [roadmap](../ROADMAP.md) is
> done. Pushing a tag doesn't publish anything. M6 replaces the process below.

## Checklist

Nelix releases are versioned in the Calendar Versioning scheme:
`YY.0M(.MICRO)`, for example, `27.05` for May of 2027, or in a patch release,
`27.05.1`. In these instructions we'll use `<tag>` as a placeholder for the tag
being published.

* Prepare the release on a branch and merge it. That branch should:
    * Update the version:
        * Update the `workspace.package.version` key in `Cargo.toml`. Cargo only accepts
          SemVer versions so a CalVer version of `27.05` for example must be formatted
          as `27.5.0`. Patch/bugfix releases should increment the SemVer patch number. A
          patch release for 27.05 would be `27.5.1`.
        * Run `cargo check` and commit the resulting change to `Cargo.lock`
    * Add changelog notes to `CHANGELOG.md`
    * Add new `<release>` entry in `contrib/Nelix.appdata.xml` with release information according to the [AppStream spec](https://www.freedesktop.org/software/appstream/docs/sect-Metadata-Releases.html)
* Tag and push
    * Switch to master and pull
    * `git tag -s -m "<tag>" -a <tag> && git push origin <tag>` (note the `-s` which signs the tag)
* Wait for the Release CI to finish
    * It will automatically turn the git tag into a GitHub release when it uploads artifacts
* Edit the new release
    * Use `<tag>` as the title
    * Link to the changelog

## Changelog Curation

The changelog is written by hand from the commits since the last release.
GitHub's compare view helps with this:

```
https://github.com/MorneVenter/nelix/compare/<previous tag>...master
```

Not every commit needs an entry. Small changes like dependency or documentation
updates, refactors, or CI changes can be left out.
