//! Looks for a newer version, only when asked. Nothing is downloaded or installed.

use serde::Deserialize;

use crate::app::Failure;

const LATEST: &str = "https://api.github.com/repos/SyanCode/Buse/releases/latest";

#[derive(Deserialize)]
struct Release {
    tag_name: String,
}

fn numbers(version: &str) -> Option<[u32; 3]> {
    let mut parts = version.trim_start_matches('v').split('.');
    let mut next = || parts.next()?.parse().ok();
    Some([next()?, next()?, next()?])
}

/// The newest version when it is newer than this one.
pub(crate) async fn latest() -> Result<Option<String>, Failure> {
    let failed = |error: reqwest::Error| Failure::Network {
        detail: error.to_string(),
    };
    buse_slicer::engine::use_ring();
    let client = reqwest::Client::builder()
        .https_only(true)
        // GitHub refuses requests without a name.
        .user_agent("Buse")
        .timeout(std::time::Duration::from_secs(15))
        .build()
        .map_err(failed)?;
    let response = client.get(LATEST).send().await.map_err(failed)?;
    if response.status() == reqwest::StatusCode::NOT_FOUND {
        // No release was published yet.
        return Ok(None);
    }
    let body = response.error_for_status().map_err(failed)?;
    let body = body.bytes().await.map_err(failed)?;
    let release: Release = serde_json::from_slice(&body).map_err(|error| Failure::Network {
        detail: error.to_string(),
    })?;
    let newer = numbers(&release.tag_name) > numbers(env!("CARGO_PKG_VERSION"));
    Ok(newer.then_some(release.tag_name))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn versions_are_compared_as_numbers() {
        assert!(numbers("v0.10.0") > numbers("0.9.9"));
        assert!(numbers("not a version") < numbers("0.0.1"));
    }
}
