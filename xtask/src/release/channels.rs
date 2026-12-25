//! The files that each way to install Nelix needs.

use std::collections::BTreeMap;

use super::{REPOSITORY, Version};

const HOMEPAGE: &str = "https://morneventer.github.io/nelix/";
const WINGET_ID: &str = "MorneVenter.Nelix";
/// Not the latest, because `winget validate` complains about versions that it doesn't know yet.
const WINGET_SCHEMA: &str = "1.9.0";

/// Checksums by file name.
type Sums = BTreeMap<String, String>;

fn url_and_sum(version: Version, package: &str, sums: &Sums) -> (String, String) {
    let name = format!("nelix-{version}-{package}");
    let url = format!("{REPOSITORY}/releases/download/{version}/{name}");
    (url, sums[&name].clone())
}

/// The install script with its version filled in, so that it always installs the release that it
/// belongs to.
pub fn install_script(script: &str, version: Version) -> Result<String, String> {
    const PLACEHOLDER: &str = "@VERSION@";
    if script.matches(PLACEHOLDER).count() != 1 {
        return Err(format!(
            "contrib/install.sh must contain {PLACEHOLDER} once"
        ));
    }
    Ok(script.replace(PLACEHOLDER, &version.to_string()))
}

/// The Homebrew formula. It is only for macOS; Linux has the install script and its own packages.
pub fn formula(version: Version, sums: &Sums) -> String {
    let (arm_url, arm_sum) = url_and_sum(version, "aarch64-macos.tar.xz", sums);
    let (intel_url, intel_sum) = url_and_sum(version, "x86_64-macos.tar.xz", sums);
    format!(
        r##"# Written by the release workflow of {REPOSITORY}.
class Nelix < Formula
  desc "Modal text editor for the terminal"
  homepage "{HOMEPAGE}"
  version "{version}"
  license "MPL-2.0"

  depends_on :macos

  on_arm do
    url "{arm_url}"
    sha256 "{arm_sum}"
  end
  on_intel do
    url "{intel_url}"
    sha256 "{intel_sum}"
  end

  def install
    # Nelix finds the runtime directory beside its executable.
    libexec.install "nlx", "runtime"
    bin.install_symlink libexec/"nlx"
    bash_completion.install "contrib/completion/nlx.bash" => "nlx"
    fish_completion.install "contrib/completion/nlx.fish"
    zsh_completion.install "contrib/completion/nlx.zsh" => "_nlx"
  end

  test do
    assert_match version.to_s, shell_output("#{{bin}}/nlx --version")
  end
end
"##
    )
}

/// The three winget manifests, as file names and contents.
pub fn winget(version: Version, sums: &Sums) -> [(String, String); 3] {
    let manifest = |kind: &str, body: &str| {
        format!(
            "# yaml-language-server: $schema=https://aka.ms/winget-manifest.{kind}.{WINGET_SCHEMA}.schema.json\n\
             PackageIdentifier: {WINGET_ID}\n\
             PackageVersion: \"{version}\"\n\
             {body}\
             ManifestType: {kind}\n\
             ManifestVersion: {WINGET_SCHEMA}\n"
        )
    };

    let mut installers = String::new();
    for (architecture, platform) in [("x64", "x86_64-windows"), ("arm64", "aarch64-windows")] {
        let (url, sum) = url_and_sum(version, &format!("{platform}.zip"), sums);
        installers += &format!(
            r"- Architecture: {architecture}
  InstallerUrl: {url}
  InstallerSha256: {sum}
  NestedInstallerFiles:
  - RelativeFilePath: nelix-{version}-{platform}\nlx.exe
    PortableCommandAlias: nlx
"
        );
    }

    [
        (
            format!("{WINGET_ID}.yaml"),
            manifest("version", "DefaultLocale: en-US\n"),
        ),
        (
            format!("{WINGET_ID}.installer.yaml"),
            manifest(
                "installer",
                &format!(
                    "InstallerType: zip\nNestedInstallerType: portable\nInstallers:\n{installers}"
                ),
            ),
        ),
        (
            format!("{WINGET_ID}.locale.en-US.yaml"),
            manifest(
                "defaultLocale",
                &format!(
                    "PackageLocale: en-US\n\
                     Publisher: Morné Venter\n\
                     PackageName: Nelix\n\
                     PackageUrl: {HOMEPAGE}\n\
                     License: MPL-2.0\n\
                     LicenseUrl: {REPOSITORY}/blob/{version}/LICENSE\n\
                     ShortDescription: Modal text editor for the terminal\n\
                     Moniker: nelix\n\
                     Tags:\n- cli\n- editor\n- terminal\n- text-editor\n\
                     ReleaseNotesUrl: {REPOSITORY}/releases/tag/{version}\n"
                ),
            ),
        ),
    ]
}

#[cfg(test)]
mod test {
    use super::*;

    const VERSION: Version = Version {
        year: 27,
        month: 5,
        patch: 0,
    };

    fn sums() -> Sums {
        [
            ("aarch64-macos.tar.xz", "a1"),
            ("x86_64-macos.tar.xz", "b2"),
            ("aarch64-windows.zip", "c3"),
            ("x86_64-windows.zip", "d4"),
        ]
        .map(|(package, sum)| (format!("nelix-27.05-{package}"), sum.to_string()))
        .into()
    }

    #[test]
    fn the_formula_pairs_each_file_with_its_checksum() {
        let formula = formula(VERSION, &sums());
        for expected in [
            "url \"https://github.com/MorneVenter/nelix/releases/download/27.05/nelix-27.05-aarch64-macos.tar.xz\"\n    sha256 \"a1\"",
            "url \"https://github.com/MorneVenter/nelix/releases/download/27.05/nelix-27.05-x86_64-macos.tar.xz\"\n    sha256 \"b2\"",
            "#{bin}/nlx",
        ] {
            assert!(formula.contains(expected), "{formula}");
        }
    }

    #[test]
    fn the_winget_installers_pair_each_file_with_its_checksum() {
        let [_, (name, installer), _] = winget(VERSION, &sums());
        assert_eq!(name, "MorneVenter.Nelix.installer.yaml");
        for expected in [
            "- Architecture: x64\n  InstallerUrl: https://github.com/MorneVenter/nelix/releases/download/27.05/nelix-27.05-x86_64-windows.zip\n  InstallerSha256: d4\n",
            "- Architecture: arm64\n  InstallerUrl: https://github.com/MorneVenter/nelix/releases/download/27.05/nelix-27.05-aarch64-windows.zip\n  InstallerSha256: c3\n",
            "RelativeFilePath: nelix-27.05-x86_64-windows\\nlx.exe\n",
            // Without quotes, YAML would read a number and drop a final zero, as in 27.10.
            "PackageVersion: \"27.05\"\n",
        ] {
            assert!(installer.contains(expected), "{installer}");
        }
    }

    #[test]
    fn the_install_script_gets_the_version() {
        assert_eq!(
            install_script("version=@VERSION@", VERSION),
            Ok("version=27.05".into())
        );
        assert!(install_script("version=", VERSION).is_err());
    }
}
