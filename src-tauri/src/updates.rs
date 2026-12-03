use crate::onboarding::UpdateChannel;
use semver::Version;
use serde::{Deserialize, Serialize};

#[derive(Deserialize, Serialize)]
pub struct Release {
    tag_name: String,
    name: Option<String>,
    body: Option<String>,
    prerelease: bool,
    draft: bool,
}

#[tauri::command]
pub fn select_update(channel: UpdateChannel, releases: Vec<Release>) -> Option<Release> {
    let installed = Version::parse(env!("CARGO_PKG_VERSION")).ok()?;
    newest(channel, &installed, releases)
}

fn newest(channel: UpdateChannel, installed: &Version, releases: Vec<Release>) -> Option<Release> {
    releases
        .into_iter()
        .filter_map(|release| {
            let tag = release.tag_name.trim();
            let version = Version::parse(tag.strip_prefix('v').unwrap_or(tag)).ok()?;
            let stable = !release.prerelease && version.pre.is_empty();
            (!release.draft
                && (matches!(channel, UpdateChannel::EarlyAccess) || stable)
                && version.cmp_precedence(installed).is_gt())
            .then_some((version, release))
        })
        .max_by(|(left, _), (right, _)| left.cmp_precedence(right))
        .map(|(_, release)| release)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn selects_newer_releases_for_the_requested_channel() {
        let make = || {
            [
                "v1.1.0",
                "v1.2.0",
                "v1.3.0-beta.2",
                "v1.3.0-beta.10",
                "v9.0.0",
            ]
            .into_iter()
            .map(|tag| Release {
                tag_name: tag.into(),
                name: None,
                body: None,
                draft: tag == "v9.0.0",
                prerelease: tag == "v1.2.0",
            })
            .collect()
        };
        let installed = Version::parse("1.0.0").unwrap();
        assert_eq!(
            newest(UpdateChannel::Stable, &installed, make())
                .unwrap()
                .tag_name,
            "v1.1.0"
        );
        assert_eq!(
            newest(UpdateChannel::EarlyAccess, &installed, make())
                .unwrap()
                .tag_name,
            "v1.3.0-beta.10"
        );
        assert!(newest(
            UpdateChannel::EarlyAccess,
            &Version::parse("2.0.0").unwrap(),
            make()
        )
        .is_none());
    }
}
