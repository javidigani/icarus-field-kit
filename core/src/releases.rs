//! Reading releases and downloading their zips, from GitHub or from a test folder.
use crate::{catalog::OWNER, why, Result};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::{collections::BTreeMap, io::Read, path::PathBuf, time::Duration};

const MAX_ZIP: u64 = 200 * 1024 * 1024;
/// The list that tools/version_list.py makes. The first address counts openings by country and sends the
/// app on to the second, which is used directly if the first doesn't answer.
const VERSION_LIST: [&str; 2] = [
    "https://icarus-field-kit-stats.javidigani.workers.dev/versions.json",
    "https://github.com/javidigani/icarus-field-kit/releases/download/version-list/versions.json",
];

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
pub struct Release {
    pub version: String,
    pub date: String,
    pub notes: String,
    /// Only for players who show test versions.
    pub prerelease: bool,
    pub url: String,
    pub sha256: String,
}

#[derive(Clone, Debug)]
pub enum Source {
    GitHub,
    /// releases/<repo>.json in GitHub's own format, with the zips beside it.
    Folder(PathBuf),
}

/// The releases of several repos, by repo name.
pub type VersionList = BTreeMap<String, Vec<RawRelease>>;

#[derive(Clone, Debug, Deserialize)]
pub struct RawRelease {
    tag_name: String,
    #[serde(default)] draft: bool,
    #[serde(default)] prerelease: bool,
    #[serde(default)] published_at: Option<String>,
    #[serde(default)] body: Option<String>,
    #[serde(default)] assets: Vec<RawAsset>,
}

#[derive(Clone, Debug, Deserialize)]
struct RawAsset {
    name: String,
    browser_download_url: String,
    #[serde(default)] digest: Option<String>,
}

pub fn version(text: &str) -> Option<semver::Version> {
    semver::Version::parse(text.trim_start_matches(['v', 'V'])).ok()
}

/// A version for testers: 1.3.0-test.2, or any version of an experimental mod, which stays at 0.x
/// until it becomes one of the standard mods.
pub fn is_test(version: &semver::Version) -> bool { !version.pre.is_empty() || version.major == 0 }

pub fn parse(json: &str, names: &[&str], ending: &str) -> Result<Vec<Release>> {
    let raw: Vec<RawRelease> = serde_json::from_str(json).map_err(why("GitHub sent an answer that can't be read"))?;
    Ok(usable(&raw, names, ending))
}

/// Usable releases, newest version first: those with a file that starts with one of the names, the first
/// name before the others, and has this ending. A release without a checksum is left out.
pub fn usable(raw: &[RawRelease], names: &[&str], ending: &str) -> Vec<Release> {
    let mut found: Vec<(semver::Version, Release)> = raw.iter().filter(|r| !r.draft).filter_map(|r| {
        let version = version(&r.tag_name)?;
        let asset = names.iter().find_map(|name| r.assets.iter()
            .find(|a| a.name.starts_with(name) && a.name.to_lowercase().ends_with(ending)))?;
        let sha256 = asset.digest.as_ref()?.strip_prefix("sha256:")?.to_lowercase();
        Some((version.clone(), Release {
            version: version.to_string(),
            date: r.published_at.as_deref().unwrap_or_default().chars().take(10).collect(),
            notes: r.body.clone().unwrap_or_default(),
            prerelease: r.prerelease || is_test(&version),
            url: asset.browser_download_url.clone(),
            sha256,
        }))
    }).collect();
    found.sort_by(|a, b| b.0.cmp(&a.0));
    found.into_iter().map(|(_, r)| r).collect()
}

fn agent() -> ureq::Agent {
    ureq::Agent::config_builder()
        .timeout_global(Some(Duration::from_secs(120)))
        .timeout_connect(Some(Duration::from_secs(10)))
        .https_only(true)
        .user_agent("icarus-field-kit")
        .tls_config(ureq::tls::TlsConfig::builder()
            .provider(ureq::tls::TlsProvider::NativeTls)
            .root_certs(ureq::tls::RootCerts::PlatformVerifier)
            .build())
        .build().into()
}

fn github_error(e: ureq::Error) -> String {
    match e {
        ureq::Error::StatusCode(403 | 429) => "GitHub allows 60 checks an hour, and they are used up. Try again later.".into(),
        e => format!("Could not reach GitHub: {e}"),
    }
}

impl Source {
    /// The releases of the app and every mod in one file, so that opening the app takes one request
    /// instead of one per repo. None: ask for each repo instead.
    pub fn version_list(&self) -> Option<VersionList> {
        match self {
            Source::GitHub => VERSION_LIST.iter().find_map(|url| {
                let mut answer = agent().get(*url).config().timeout_global(Some(Duration::from_secs(15))).build().call().ok()?;
                serde_json::from_str(&answer.body_mut().read_to_string().ok()?).ok()
            }),
            Source::Folder(dir) => serde_json::from_str(&std::fs::read_to_string(dir.join("versions.json")).ok()?).ok(),
        }
    }

    pub fn list(&self, repo: &str, names: &[&str], ending: &str) -> Result<Vec<Release>> {
        let json = match self {
            Source::GitHub => match agent()
                .get(format!("https://api.github.com/repos/{OWNER}/{repo}/releases?per_page=50"))
                .header("Accept", "application/vnd.github+json")
                .call() {
                Ok(mut answer) => answer.body_mut().read_to_string().map_err(why("Could not read GitHub's answer"))?,
                // Not there under this name, or private: GitHub doesn't say which. Either way there is no release to offer.
                Err(ureq::Error::StatusCode(404)) => "[]".into(),
                Err(e) => return Err(github_error(e)),
            },
            Source::Folder(dir) => match std::fs::read_to_string(dir.join(format!("{repo}.json"))) {
                Ok(text) => text,
                Err(_) => "[]".into(),
            },
        };
        parse(&json, names, ending)
    }

    /// The zip's bytes, only when they match the checksum.
    pub fn download(&self, url: &str, sha256: &str) -> Result<Vec<u8>> {
        let mut bytes = Vec::new();
        match self {
            Source::Folder(dir) if !url.starts_with("https://") => {
                bytes = std::fs::read(dir.join(url)).map_err(why("Could not read the test zip"))?;
            }
            _ => {
                agent().get(url).call().map_err(github_error)?
                    .body_mut().with_config().limit(MAX_ZIP).reader()
                    .read_to_end(&mut bytes).map_err(why("The download stopped"))?;
            }
        }
        let got: String = Sha256::digest(&bytes).iter().map(|b| format!("{b:02x}")).collect();
        if got != sha256 {
            return Err("The download doesn't match its checksum, so it was not installed.".into());
        }
        Ok(bytes)
    }
}
