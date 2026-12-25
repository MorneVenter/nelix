//! Unpacks archives.

use std::{
    fs::File,
    io::BufReader,
    path::{Path, PathBuf},
};

use anyhow::{Context as _, Result, bail};
use flate2::read::GzDecoder;

/// Unpacks a download into the folder `target`. What isn't an archive becomes the file `program`.
pub fn unpack(archive: &Path, url: &str, target: &Path, program: &str) -> Result<()> {
    unpack_as(archive, url, target, program)
        .with_context(|| format!("couldn't unpack {url} to {}", target.display()))
}

fn unpack_as(archive: &Path, url: &str, target: &Path, program: &str) -> Result<()> {
    let file = || File::open(archive).map(BufReader::new);
    std::fs::create_dir_all(target)?;
    if url.ends_with(".tar.gz") || url.ends_with(".tgz") {
        tar::Archive::new(GzDecoder::new(file()?)).unpack(target)?;
        lift_root(target)?;
    } else if url.ends_with(".zip") || url.ends_with(".nupkg") {
        zip::ZipArchive::new(file()?)?.extract(target)?;
        lift_root(target)?;
    } else {
        let path = target.join(program);
        let mut output = File::create(path)?;
        if url.ends_with(".gz") {
            std::io::copy(&mut GzDecoder::new(file()?), &mut output)?;
        } else {
            std::io::copy(&mut file()?, &mut output)?;
        }
    }
    Ok(())
}

/// If everything is in a single folder, moves its contents up into `target`.
fn lift_root(target: &Path) -> Result<()> {
    let entries: Vec<PathBuf> = entries(target)?;
    let [root] = entries.as_slice() else {
        return Ok(());
    };
    if !root.is_dir() {
        return Ok(());
    }
    // The folder can contain an entry with its own name.
    let moved = target.join(".unpacked");
    std::fs::rename(root, &moved)?;
    for entry in self::entries(&moved)? {
        let Some(name) = entry.file_name() else {
            bail!("{} has no name", entry.display());
        };
        std::fs::rename(&entry, target.join(name))?;
    }
    std::fs::remove_dir(&moved)?;
    Ok(())
}

fn entries(dir: &Path) -> std::io::Result<Vec<PathBuf>> {
    std::fs::read_dir(dir)?
        .map(|entry| entry.map(|entry| entry.path()))
        .collect()
}

#[cfg(unix)]
pub fn make_executable(file: &Path) -> std::io::Result<()> {
    use std::os::unix::fs::PermissionsExt;
    let mut permissions = std::fs::metadata(file)?.permissions();
    permissions.set_mode(permissions.mode() | 0o755);
    std::fs::set_permissions(file, permissions)
}

#[cfg(not(unix))]
pub fn make_executable(_file: &Path) -> std::io::Result<()> {
    Ok(())
}

#[cfg(test)]
mod test {
    use super::*;
    use flate2::{Compression, write::GzEncoder};
    use std::io::Write;

    fn tar_gz(files: &[&str]) -> Vec<u8> {
        let mut archive = tar::Builder::new(GzEncoder::new(Vec::new(), Compression::fast()));
        for file in files {
            let mut header = tar::Header::new_gnu();
            header.set_size(file.len() as u64);
            header.set_mode(0o644);
            archive
                .append_data(&mut header, file, file.as_bytes())
                .unwrap();
        }
        archive.into_inner().unwrap().finish().unwrap()
    }

    fn unpacked(contents: &[u8], url: &str, file: &str) -> Option<String> {
        let dir = tempfile::tempdir().unwrap();
        let archive = dir.path().join("archive");
        std::fs::write(&archive, contents).unwrap();
        let target = dir.path().join("target");
        unpack(&archive, url, &target, "tool").unwrap();
        std::fs::read_to_string(target.join(file)).ok()
    }

    #[test]
    fn a_folder_around_everything_is_left_out() {
        let archive = tar_gz(&["tool-1.0/tool-1.0/a", "tool-1.0/b"]);
        let read = |file| unpacked(&archive, "https://example.com/tool.tar.gz", file);
        assert_eq!(read("tool-1.0/a").as_deref(), Some("tool-1.0/tool-1.0/a"));
        assert_eq!(read("b").as_deref(), Some("tool-1.0/b"));

        let archive = tar_gz(&["bin/a", "b"]);
        let read = |file| unpacked(&archive, "https://example.com/tool.tgz", file);
        assert_eq!(read("bin/a").as_deref(), Some("bin/a"));
    }

    #[test]
    fn a_single_program_gets_its_name() {
        let mut encoder = GzEncoder::new(Vec::new(), Compression::fast());
        encoder.write_all(b"program").unwrap();
        let compressed = encoder.finish().unwrap();
        let read = |contents: &[u8], url| unpacked(contents, url, "tool").unwrap();
        assert_eq!(read(&compressed, "https://example.com/a.gz"), "program");
        assert_eq!(read(b"program", "https://example.com/a.exe"), "program");
    }
}
