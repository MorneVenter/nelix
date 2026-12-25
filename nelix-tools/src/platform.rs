use std::path::Path;

/// An operating system and a processor, as they are named in `tools.toml`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Platform {
    pub os: &'static str,
    pub arch: &'static str,
    /// Whether programs that were built for common Linux distributions start.
    pub runs_glibc: bool,
}

impl Platform {
    pub fn current() -> Self {
        Self {
            os: std::env::consts::OS,
            arch: std::env::consts::ARCH,
            runs_glibc: cfg!(not(target_os = "linux")) || runs_glibc(),
        }
    }

    /// The names under which a build for this platform may be listed, best first.
    pub fn names(&self) -> Vec<String> {
        let mut names = vec![format!("{}-{}", self.os, self.arch)];
        // Windows on Arm also runs programs for x86.
        if self.os == "windows" && self.arch == "aarch64" {
            names.push("windows-x86_64".to_owned());
        }
        names.push("any".to_owned());
        names
    }
}

fn runs_glibc() -> bool {
    let loader = match std::env::consts::ARCH {
        "aarch64" => "/lib/ld-linux-aarch64.so.1",
        _ => "/lib64/ld-linux-x86-64.so.2",
    };
    // NixOS has a file here that only prints an error, unless nix-ld is set up.
    let is_nixos = Path::new("/etc/NIXOS").exists() && std::env::var_os("NIX_LD").is_none();
    Path::new(loader).exists() && !is_nixos
}
