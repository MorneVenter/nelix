//! Downloads files over HTTPS and verifies them.

use std::{
    fs::File,
    io::{Read, Write},
    path::Path,
    sync::{
        Arc, LazyLock,
        atomic::{AtomicBool, Ordering},
    },
    time::Duration,
};

use anyhow::{Context as _, anyhow};
use base64::{Engine as _, prelude::BASE64_STANDARD};
use sha2::{Digest, Sha256, Sha512};
use ureq::tls::{Certificate, RootCerts, TlsConfig, TlsProvider};

use crate::{Error, Result};

const TRIES: u32 = 3;
const CONNECT_TIMEOUT: Duration = Duration::from_secs(20);
/// How long to wait for more data. The whole download may take any time.
const READ_TIMEOUT: Duration = Duration::from_secs(30);

/// Stops an installation from another thread.
#[derive(Debug, Clone, Default)]
pub struct Cancel(Arc<AtomicBool>);

impl Cancel {
    pub fn cancel(&self) {
        self.0.store(true, Ordering::Relaxed);
    }

    pub fn check(&self) -> Result<()> {
        if self.0.load(Ordering::Relaxed) {
            return Err(Error::Cancelled);
        }
        Ok(())
    }
}

/// What a file has to contain.
#[derive(Debug, Clone, Copy)]
pub enum Checksum<'a> {
    /// In hexadecimal digits.
    Sha256(&'a str),
    /// As npm writes it: `sha512-` and Base64.
    Integrity(&'a str),
}

/// Uses the proxy in the environment, and the certificates of the system because companies add
/// their own.
static AGENT: LazyLock<ureq::Agent> = LazyLock::new(|| {
    let certificates: Vec<_> = rustls_native_certs::load_native_certs()
        .certs
        .iter()
        .map(|certificate| Certificate::from_der(certificate).to_owned())
        .collect();
    let roots = if certificates.is_empty() {
        RootCerts::WebPki
    } else {
        RootCerts::new_with_certs(&certificates)
    };
    // It is deprecated because it can't keep secrets from the quantum computers of the future.
    // There are none here: the files are public, and their checksums are in this program.
    #[expect(deprecated)]
    let crypto = rustls::crypto::ring::default_provider();
    let tls = TlsConfig::builder()
        .provider(TlsProvider::Rustls)
        .unversioned_rustls_crypto_provider(Arc::new(crypto))
        .root_certs(roots)
        .build();
    ureq::Agent::config_builder()
        .https_only(true)
        .timeout_connect(Some(CONNECT_TIMEOUT))
        .timeout_recv_response(Some(READ_TIMEOUT))
        .timeout_per_read(Some(READ_TIMEOUT))
        .user_agent("nelix")
        .tls_config(tls)
        .build()
        .into()
});

/// Downloads a file, and tries again if the connection fails. `progress` gets the number of bytes
/// that were added, which is negative when a new try starts.
pub fn download(
    url: &str,
    checksum: Checksum,
    target: &Path,
    cancel: &Cancel,
    progress: &(dyn Fn(i64) + Sync),
) -> Result<()> {
    let hash = match checksum {
        Checksum::Sha256(_) => fetch_with_retries::<Sha256>(url, target, cancel, progress)?,
        Checksum::Integrity(_) => fetch_with_retries::<Sha512>(url, target, cancel, progress)?,
    };
    verify(url, &hash, checksum)
}

/// The SHA-256 checksum of a file on the internet and its size, for keeping the list up to date.
pub fn hash_download(url: &str) -> Result<(String, u64)> {
    let file = tempfile::NamedTempFile::new().context("couldn't create a file")?;
    let hash = fetch_with_retries::<Sha256>(url, file.path(), &Cancel::default(), &|_| {})?;
    let metadata = file.path().metadata().context("couldn't read the file")?;
    Ok((hex(&hash), metadata.len()))
}

fn fetch_with_retries<H: Digest>(
    url: &str,
    target: &Path,
    cancel: &Cancel,
    progress: &(dyn Fn(i64) + Sync),
) -> Result<Vec<u8>> {
    let mut tries = 0;
    loop {
        tries += 1;
        let mut received = 0;
        let result = fetch::<H>(url, target, cancel, &mut |bytes| {
            received += bytes;
            progress(bytes);
        });
        match result {
            Ok(hash) => return Ok(hash),
            Err(Failure::Final(err)) => return Err(err),
            Err(Failure::Connection(err)) if tries == TRIES => {
                let message = format!(
                    "Couldn't download {url}. Check your internet connection or proxy and try again"
                );
                return Err(err.context(message).into());
            }
            Err(Failure::Connection(err)) => {
                log::warn!("downloading {url} failed, trying again: {err:#}");
                progress(-received);
                wait(Duration::from_secs(tries.into()), cancel)?;
            }
        }
    }
}

fn wait(duration: Duration, cancel: &Cancel) -> Result<()> {
    const STEP: Duration = Duration::from_millis(100);
    let mut left = duration;
    while !left.is_zero() {
        cancel.check()?;
        std::thread::sleep(STEP);
        left = left.saturating_sub(STEP);
    }
    Ok(())
}

enum Failure {
    /// Trying again may help.
    Connection(anyhow::Error),
    Final(Error),
}

fn hex(hash: &[u8]) -> String {
    hash.iter().map(|byte| format!("{byte:02x}")).collect()
}

/// Returns the hash of the file.
fn fetch<H: Digest>(
    url: &str,
    target: &Path,
    cancel: &Cancel,
    progress: &mut dyn FnMut(i64),
) -> Result<Vec<u8>, Failure> {
    let local = |err: std::io::Error| {
        let err = anyhow!(err).context(format!("couldn't write {}", target.display()));
        Failure::Final(err.into())
    };
    cancel.check().map_err(Failure::Final)?;
    let response = AGENT.get(url).call().map_err(|err| match err {
        ureq::Error::StatusCode(status) if (400..500).contains(&status) => {
            Failure::Final(anyhow!("Couldn't download {url}: the server answered {status}").into())
        }
        err => Failure::Connection(err.into()),
    })?;
    let mut body = response.into_body().into_reader();
    let mut file = File::create(target).map_err(local)?;
    let mut hash = H::new();
    let mut buffer = vec![0; 64 * 1024];
    loop {
        cancel.check().map_err(Failure::Final)?;
        let count = body
            .read(&mut buffer)
            .map_err(|err| Failure::Connection(err.into()))?;
        if count == 0 {
            break;
        }
        hash.update(&buffer[..count]);
        file.write_all(&buffer[..count]).map_err(local)?;
        progress(count as i64);
    }
    file.flush().map_err(local)?;
    Ok(hash.finalize().to_vec())
}

fn verify(url: &str, hash: &[u8], checksum: Checksum) -> Result<()> {
    let is_right = match checksum {
        Checksum::Sha256(expected) => hex(hash) == expected,
        Checksum::Integrity(expected) => {
            let expected = expected
                .strip_prefix("sha512-")
                .with_context(|| format!("unknown kind of checksum for {url}"))?;
            BASE64_STANDARD.encode(hash) == expected
        }
    };
    if !is_right {
        return Err(anyhow!(
            "{url} isn't the file that was expected, so it was thrown away. Something may have \
             changed it on the way"
        )
        .into());
    }
    Ok(())
}

#[cfg(test)]
mod test {
    use super::*;

    #[test]
    fn a_changed_file_is_refused() {
        let sha256 = hex(&Sha256::digest("nelix"));
        let integrity = format!("sha512-{}", BASE64_STANDARD.encode(Sha512::digest("nelix")));
        let check = |checksum| match checksum {
            Checksum::Sha256(_) => verify("", &Sha256::digest("nelix"), checksum),
            Checksum::Integrity(_) => verify("", &Sha512::digest("nelix"), checksum),
        };
        assert!(check(Checksum::Sha256(&sha256)).is_ok());
        assert!(check(Checksum::Integrity(&integrity)).is_ok());
        for wrong in [
            Checksum::Sha256(""),
            Checksum::Sha256(&sha256.replace('a', "b")),
            Checksum::Integrity(""),
            Checksum::Integrity("sha512-"),
            Checksum::Integrity("sha1-abc"),
        ] {
            assert!(check(wrong).is_err(), "{wrong:?}");
        }
    }

    #[test]
    fn a_cancelled_download_does_not_start() {
        let cancel = Cancel::default();
        cancel.cancel();
        let result = download(
            "https://example.com",
            Checksum::Sha256(""),
            Path::new(""),
            &cancel,
            &|_| {},
        );
        assert!(matches!(result, Err(Error::Cancelled)));
    }

    #[test]
    fn only_https_is_used() {
        let dir = tempfile::tempdir().unwrap();
        let mut progress = |_| {};
        let target = dir.path().join("file");
        let result = fetch::<Sha256>(
            "http://127.0.0.1:9",
            &target,
            &Cancel::default(),
            &mut progress,
        );
        let Err(Failure::Connection(err)) = result else {
            panic!("the download should fail");
        };
        assert!(matches!(
            err.downcast_ref(),
            Some(ureq::Error::RequireHttpsOnly(_))
        ));
    }
}
