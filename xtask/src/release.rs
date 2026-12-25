//! Checks that a release is ready, and writes the files that package managers need for it.
//! The release workflow runs these; see `docs/releases.md`.

mod channels;

use std::{collections::BTreeMap, fmt, fs, path::Path};

use sha2::{Digest, Sha256};

use crate::{DynError, path::project_root};

const REPOSITORY: &str = "https://github.com/MorneVenter/nelix";

/// What every release contains besides `install.sh`, written as the part after `nelix-<version>-`.
const PACKAGES: [&str; 13] = [
    "aarch64-linux.AppImage",
    "aarch64-linux.AppImage.zsync",
    "aarch64-linux.deb",
    "aarch64-linux.tar.xz",
    "aarch64-macos.tar.xz",
    "aarch64-windows.zip",
    "source.tar.xz",
    "x86_64-linux.AppImage",
    "x86_64-linux.AppImage.zsync",
    "x86_64-linux.deb",
    "x86_64-linux.tar.xz",
    "x86_64-macos.tar.xz",
    "x86_64-windows.zip",
];

/// A version as people see it and as tags are named: `27.05` or `27.05.1`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct Version {
    year: u32,
    month: u32,
    patch: u32,
}

impl Version {
    /// Reads the SemVer form that Cargo needs, such as `27.5.0`.
    fn from_cargo(version: &str) -> Option<Self> {
        let mut numbers = version.split('.').map(|number| number.parse().ok());
        let version = Self {
            year: numbers.next()??,
            month: numbers.next()??,
            patch: numbers.next()??,
        };
        (numbers.next().is_none() && (1..=12).contains(&version.month)).then_some(version)
    }
}

impl fmt::Display for Version {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        write!(f, "{}.{:02}", self.year, self.month)?;
        if self.patch > 0 {
            write!(f, ".{}", self.patch)?;
        }
        Ok(())
    }
}

/// The section of the changelog about one version.
#[derive(Debug, PartialEq, Eq)]
struct Entry<'a> {
    /// `None` while it is marked `unreleased`.
    date: Option<&'a str>,
    notes: &'a str,
}

impl<'a> Entry<'a> {
    fn find(changelog: &'a str, version: Version) -> Result<Self, String> {
        let heading = format!("\n# {version} (");
        let (_, rest) = changelog
            .split_once(&heading)
            .ok_or_else(|| format!("CHANGELOG.md has no heading '# {version} (<date>)'"))?;
        let (line, rest) = rest.split_once('\n').unwrap_or((rest, ""));
        let date = match line.trim_end().strip_suffix(')') {
            Some("unreleased") => None,
            Some(date) if is_date(date) => Some(date),
            _ => {
                return Err(format!(
                    "The heading of {version} in CHANGELOG.md needs a date such as (2027-05-28), or (unreleased)"
                ));
            }
        };
        let notes = rest.split("\n# ").next().unwrap_or_default().trim();
        if notes.is_empty() {
            return Err(format!("CHANGELOG.md says nothing about {version}"));
        }
        Ok(Self { date, notes })
    }
}

fn is_date(text: &str) -> bool {
    text.len() == 10
        && text.bytes().enumerate().all(|(i, byte)| match i {
            4 | 7 => byte == b'-',
            _ => byte.is_ascii_digit(),
        })
}

/// The date of a version in the AppStream file.
fn appstream_date(appstream: &str, version: Version) -> Option<&str> {
    let version = format!("version=\"{version}\"");
    let tag = appstream
        .split("<release ")
        .skip(1)
        .filter_map(|rest| rest.split('>').next())
        .find(|tag| tag.contains(&version))?;
    tag.split_once("date=\"")?.1.split('"').next()
}

/// The version of the workspace, if everything that names it agrees. With a tag, it must also be
/// ready to publish.
fn agreed_version(
    cargo: &str,
    changelog: &str,
    appstream: &str,
    tag: Option<&str>,
) -> Result<Version, String> {
    let version = Version::from_cargo(cargo).ok_or_else(|| {
        format!("The version in Cargo.toml is {cargo}, but it must look like 27.5.0")
    })?;
    if let Some(tag) = tag
        && tag != version.to_string()
    {
        return Err(format!(
            "The tag is {tag}, but Cargo.toml has {cargo}, which is released as {version}"
        ));
    }
    let entry = Entry::find(changelog, version)?;
    let listed = appstream_date(appstream, version);
    match (entry.date, listed) {
        (Some(date), Some(listed)) if date == listed => Ok(version),
        (None, None) if tag.is_none() => Ok(version),
        (None, _) => Err(format!(
            "CHANGELOG.md says that {version} is unreleased. Give it a date, and use the same one in contrib/Nelix.appdata.xml"
        )),
        (Some(date), None) => Err(format!(
            "contrib/Nelix.appdata.xml needs <release version=\"{version}\" date=\"{date}\"/>"
        )),
        (Some(date), Some(listed)) => Err(format!(
            "{version} is dated {date} in CHANGELOG.md but {listed} in contrib/Nelix.appdata.xml"
        )),
    }
}

fn read(path: &str) -> Result<String, DynError> {
    let text = fs::read_to_string(project_root().join(path))
        .map_err(|err| format!("Failed to read {path}: {err}"))?;
    Ok(text.replace("\r\n", "\n"))
}

fn workspace_version(tag: Option<&str>) -> Result<Version, DynError> {
    let cargo: toml::Value = toml::from_str(&read("Cargo.toml")?)?;
    let cargo = cargo["workspace"]["package"]["version"]
        .as_str()
        .ok_or("Cargo.toml has no version")?;
    let changelog = read("CHANGELOG.md")?;
    let appstream = read("contrib/Nelix.appdata.xml")?;
    Ok(agreed_version(cargo, &changelog, &appstream, tag)?)
}

/// Prints the version if the release files agree on it.
pub fn check(mut args: impl Iterator<Item = String>) -> Result<(), DynError> {
    println!("{}", workspace_version(args.next().as_deref())?);
    Ok(())
}

/// Completes a directory with all packages: adds the install script and the checksums, and writes
/// the release notes and the files for package managers to `channels`.
pub fn files(mut args: impl Iterator<Item = String>) -> Result<(), DynError> {
    let dir = args.next().ok_or("Give the directory with the packages")?;
    let dir = Path::new(&dir);
    let version = workspace_version(None)?;

    let mut expected: Vec<_> = PACKAGES
        .iter()
        .map(|package| format!("nelix-{version}-{package}"))
        .collect();
    let mut found = fs::read_dir(dir)?
        .map(|entry| Ok(entry?.file_name().to_string_lossy().into_owned()))
        .collect::<Result<Vec<_>, std::io::Error>>()?;
    found.sort();
    if found != expected {
        return Err(format!("Expected the files {expected:#?}, but found {found:#?}").into());
    }

    let script = read("contrib/install.sh")?;
    fs::write(
        dir.join("install.sh"),
        channels::install_script(&script, version)?,
    )?;
    expected.push("install.sh".into());

    let mut sums = BTreeMap::new();
    for name in expected {
        let mut hasher = Sha256::new();
        hasher.update(fs::read(dir.join(&name))?);
        let sum: String = hasher
            .finalize()
            .iter()
            .map(|byte| format!("{byte:02x}"))
            .collect();
        sums.insert(name, sum);
    }
    let list: String = sums
        .iter()
        .map(|(name, sum)| format!("{sum}  {name}\n"))
        .collect();
    fs::write(dir.join("SHA256SUMS"), list)?;

    let changelog = read("CHANGELOG.md")?;
    let notes = Entry::find(&changelog, version)?.notes;
    let channels = dir.join("channels");
    fs::create_dir_all(channels.join("winget"))?;
    fs::write(channels.join("notes.md"), format!("{notes}\n"))?;
    fs::write(channels.join("nelix.rb"), channels::formula(version, &sums))?;
    for (name, text) in channels::winget(version, &sums) {
        fs::write(channels.join("winget").join(name), text)?;
    }
    Ok(())
}

#[cfg(test)]
mod test {
    use super::*;

    const CHANGELOG: &str = "<!--\n# YY.0M (YYYY-0M-0D)\n-->\n\n# 27.05 (2027-05-28)\n\nFixes:\n\n- One\n\n# 26.12 (unreleased)\n\nOld\n";
    const APPSTREAM: &str = r#"<releases>
        <release version="27.05.1" date="2027-06-01"/>
        <release date="2027-05-28" version="27.05">
    </releases>"#;

    fn version(cargo: &str) -> Version {
        Version::from_cargo(cargo).unwrap()
    }

    #[test]
    fn versions_are_shown_as_year_and_month() {
        assert_eq!(version("27.5.0").to_string(), "27.05");
        assert_eq!(version("26.12.3").to_string(), "26.12.3");
        for wrong in ["27.13.0", "27.0.0", "27.5", "27.5.0-rc.1", "27.5.0.1", ""] {
            assert_eq!(Version::from_cargo(wrong), None, "{wrong}");
        }
    }

    #[test]
    fn notes_end_at_the_next_version() {
        let entry = Entry::find(CHANGELOG, version("27.5.0")).unwrap();
        assert_eq!(entry.date, Some("2027-05-28"));
        assert_eq!(entry.notes, "Fixes:\n\n- One");
        let entry = Entry::find(CHANGELOG, version("26.12.0")).unwrap();
        assert_eq!((entry.date, entry.notes), (None, "Old"));
    }

    #[test]
    fn a_release_needs_a_heading_a_date_and_notes() {
        assert!(Entry::find(CHANGELOG, version("27.5.1")).is_err());
        assert!(Entry::find("\n# 27.05 (soon)\n\nText", version("27.5.0")).is_err());
        assert!(Entry::find("\n# 27.05 (2027-05-28)\n\n# 26.12", version("27.5.0")).is_err());
    }

    #[test]
    fn a_tag_must_match_every_file() {
        let check = |cargo, appstream, tag| agreed_version(cargo, CHANGELOG, appstream, tag);
        assert_eq!(
            check("27.5.0", APPSTREAM, Some("27.05")),
            Ok(version("27.5.0"))
        );
        // Another tag, and the SemVer form.
        assert!(check("27.5.0", APPSTREAM, Some("27.06")).is_err());
        assert!(check("27.5.0", APPSTREAM, Some("27.5.0")).is_err());
        // Missing from AppStream, and with another date.
        assert!(check("27.5.0", "", Some("27.05")).is_err());
        let other = APPSTREAM.replace("05-28", "05-29");
        assert!(check("27.5.0", &other, Some("27.05")).is_err());
    }

    #[test]
    fn an_unreleased_version_only_passes_without_a_tag() {
        let check = |tag| agreed_version("26.12.0", CHANGELOG, APPSTREAM, tag);
        assert!(check(None).is_ok());
        assert!(check(Some("26.12")).is_err());
    }

    #[test]
    fn this_repository_agrees_on_its_version() {
        workspace_version(None).unwrap();
    }
}
