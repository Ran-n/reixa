/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/09 17:10:26.073805
+ Revised: 	2026/12/23 21:48:04.422090
*/

//! Where releases come from: GitHub and GitLab, each a [`ReleaseSource`] (Strategy), so tests use fakes.

use std::sync::Arc;

use reixa_network::HttpClient;

use crate::debug;
use crate::release::{Release, ReleaseError, parse_github, parse_gitlab};

pub const GITHUB_LATEST: &str = "https://api.github.com/repos/Ran-n/reixa/releases/latest";
pub const GITLAB_LATEST: &str = "https://gitlab.com/api/v4/projects/Ran-n%2Freixa/releases/permalink/latest";
/// Release JSON is refused beyond this size.
pub const RELEASE_JSON_LIMIT: u64 = 1024 * 1024;
/// `.b3` and `.minisig` files are refused beyond this size.
pub const SMALL_FILE_LIMIT: u64 = 1024;

/// One place that knows the latest release.
pub trait ReleaseSource: Send + Sync {
    fn name(&self) -> &str;
    fn latest(&self) -> Result<Release, ReleaseError>;
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Forge {
    GitHub,
    GitLab,
}

/// A forge's latest-release endpoint.
pub struct ForgeSource {
    forge: Forge,
    url: String,
    http: Arc<dyn HttpClient>,
}

impl ReleaseSource for ForgeSource {
    fn name(&self) -> &str {
        match self.forge {
            Forge::GitHub => "GitHub",
            Forge::GitLab => "GitLab",
        }
    }

    fn latest(&self) -> Result<Release, ReleaseError> {
        let (accept, parse): (_, fn(&[u8]) -> _) = match self.forge {
            Forge::GitHub => ("application/vnd.github+json", parse_github),
            Forge::GitLab => ("application/json", parse_gitlab),
        };
        parse(&self.http.fetch(&self.url, accept, RELEASE_JSON_LIMIT)?)
    }
}

/// The two endpoints asked, GitHub first.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SourceUrls {
    pub github: String,
    pub gitlab: String,
    /// True only for the debug override, which may point at a local plain-HTTP server.
    pub overridden: bool,
}

impl SourceUrls {
    /// The real forges, or in a debug build the `REIXA_UPDATE_SOURCES` override.
    pub fn current() -> SourceUrls {
        debug::value(debug::SOURCES_VAR)
            .and_then(|value| {
                let (github, gitlab) = value.split_once('|')?;
                Some(SourceUrls {
                    github: github.trim().to_owned(),
                    gitlab: gitlab.trim().to_owned(),
                    overridden: true,
                })
            })
            .unwrap_or_else(|| SourceUrls {
                github: GITHUB_LATEST.to_owned(),
                gitlab: GITLAB_LATEST.to_owned(),
                overridden: false,
            })
    }
}

/// GitHub then GitLab, both over the same client.
pub fn forge_sources(http: Arc<dyn HttpClient>, urls: &SourceUrls) -> Vec<Arc<dyn ReleaseSource>> {
    vec![
        Arc::new(ForgeSource { forge: Forge::GitHub, url: urls.github.clone(), http: http.clone() }),
        Arc::new(ForgeSource { forge: Forge::GitLab, url: urls.gitlab.clone(), http }),
    ]
}
