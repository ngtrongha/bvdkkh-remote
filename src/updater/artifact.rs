// Copyright (c) 2026 Nguyễn Trọng Hà. All rights reserved.
// Project: BVĐKKH - Remote
// Author: Nguyễn Trọng Hà

use crate::{
    common::{display_version_from_release_id, release_id_from_update_url},
    hbbs_http::create_http_client_with_url_strict,
    update_metadata::{UpdateArtifactQuery, UpdateMetadataRequirements, VerifiedUpdateArtifact},
};
use hbb_common::{bail, ResultType};
use std::{
    io::Read,
    path::{Component, Path, PathBuf},
    sync::Mutex,
    time::Duration,
};

const UPDATE_SIDECAR_HTTP_REQUEST_TIMEOUT: Duration = Duration::from_secs(30);
const UPDATE_METADATA_SIDECAR_MAX_BYTES: u64 = 1024 * 1024;

#[derive(Clone)]
struct CachedBvdkkhReleaseArtifact {
    release_id: String,
    platform: String,
    arch: String,
    format: String,
    artifact: VerifiedUpdateArtifact,
}

lazy_static::lazy_static! {
    static ref VERIFIED_UPDATE_ARTIFACT: Mutex<Option<VerifiedUpdateArtifact>> = Mutex::new(None);
    static ref CACHED_BVDKKH_RELEASE_ARTIFACT: Mutex<Option<CachedBvdkkhReleaseArtifact>> = Mutex::new(None);
}

pub(crate) fn current_update_platform() -> &'static str {
    #[cfg(target_os = "windows")]
    {
        "windows"
    }
    #[cfg(target_os = "macos")]
    {
        "macos"
    }
    #[cfg(not(any(target_os = "windows", target_os = "macos")))]
    {
        std::env::consts::OS
    }
}

pub(crate) fn current_update_arch() -> &'static str {
    std::env::consts::ARCH
}

pub(crate) fn current_update_format(update_msi: bool) -> &'static str {
    #[cfg(any(
        not(target_os = "windows"),
        all(target_os = "windows", not(feature = "flutter"))
    ))]
    let _ = update_msi;
    #[cfg(all(target_os = "windows", feature = "flutter"))]
    {
        if update_msi {
            return "msi";
        }
        "exe"
    }
    #[cfg(all(target_os = "windows", not(feature = "flutter")))]
    {
        "exe"
    }
    #[cfg(target_os = "macos")]
    {
        "dmg"
    }
    #[cfg(not(any(target_os = "windows", target_os = "macos")))]
    {
        "unknown"
    }
}

pub fn current_update_artifact_query(update_msi: bool) -> UpdateArtifactQuery<'static> {
    UpdateArtifactQuery {
        platform: current_update_platform(),
        arch: current_update_arch(),
        format: current_update_format(update_msi),
    }
}

pub fn verified_update_artifact_for_release_page_url(
    release_page_url: &str,
    query: UpdateArtifactQuery<'_>,
) -> ResultType<VerifiedUpdateArtifact> {
    let artifact = verified_update_artifact_from_release_page_url(release_page_url, &query)?;
    *VERIFIED_UPDATE_ARTIFACT.lock().unwrap() = Some(artifact.clone());
    Ok(artifact)
}

pub fn verified_update_artifact_for_download_url(
    download_url: &str,
) -> ResultType<VerifiedUpdateArtifact> {
    VERIFIED_UPDATE_ARTIFACT
        .lock()
        .unwrap()
        .as_ref()
        .filter(|artifact| artifact.url == download_url)
        .cloned()
        .ok_or_else(|| hbb_common::anyhow::anyhow!("update artifact was not verified"))
}

pub(super) fn verified_update_artifact_from_release_page_url(
    update_url: &str,
    query: &UpdateArtifactQuery<'_>,
) -> ResultType<VerifiedUpdateArtifact> {
    let release_id = release_id_from_update_url(update_url)?;
    let display_version = display_version_from_release_id(&release_id)?;
    if update_url.starts_with("https://github.com/ngtrongha/bvdkkh-remote-release/") {
        return bvdkkh_update_artifact_from_release(&release_id, &display_version, query);
    }
    let expected_artifact_url_prefix =
        format!("https://github.com/rustdesk/rustdesk/releases/download/{release_id}/");
    let metadata_url = format!("{expected_artifact_url_prefix}rustdesk-update.json");
    let signature_url = format!("{metadata_url}.sig");
    let metadata_bytes = fetch_update_sidecar_bytes(&metadata_url)?;
    let signature_bytes = fetch_update_sidecar_bytes(&signature_url)?;
    let requirements = UpdateMetadataRequirements {
        expected_version: display_version.as_str(),
        expected_release_id: release_id.as_str(),
        expected_artifact_url_prefix: expected_artifact_url_prefix.as_str(),
        artifact: *query,
    };
    crate::update_metadata::verify_update_metadata(&metadata_bytes, &signature_bytes, requirements)
}

pub(super) fn clear_cached_bvdkkh_release_artifact() {
    *CACHED_BVDKKH_RELEASE_ARTIFACT.lock().unwrap() = None;
}

pub(super) fn cache_bvdkkh_release_artifact(
    release: &serde_json::Value,
    query: &UpdateArtifactQuery<'_>,
) {
    let Some(release_id) = release.get("tag_name").and_then(serde_json::Value::as_str) else {
        return;
    };
    let Ok(display_version) = display_version_from_release_id(release_id) else {
        return;
    };
    if let Ok(artifact) =
        verified_bvdkkh_artifact_from_release_json(release, release_id, &display_version, query)
    {
        *CACHED_BVDKKH_RELEASE_ARTIFACT.lock().unwrap() = Some(CachedBvdkkhReleaseArtifact {
            release_id: release_id.to_owned(),
            platform: query.platform.to_owned(),
            arch: query.arch.to_owned(),
            format: query.format.to_owned(),
            artifact,
        });
    }
}

fn cached_bvdkkh_release_artifact(
    release_id: &str,
    query: &UpdateArtifactQuery<'_>,
) -> Option<VerifiedUpdateArtifact> {
    CACHED_BVDKKH_RELEASE_ARTIFACT
        .lock()
        .unwrap()
        .as_ref()
        .filter(|entry| {
            entry.release_id == release_id
                && entry.platform == query.platform
                && entry.arch == query.arch
                && entry.format == query.format
        })
        .map(|entry| entry.artifact.clone())
}

fn verified_bvdkkh_artifact_from_release_json(
    release: &serde_json::Value,
    release_id: &str,
    display_version: &str,
    query: &UpdateArtifactQuery<'_>,
) -> ResultType<VerifiedUpdateArtifact> {
    if release.get("tag_name").and_then(serde_json::Value::as_str) != Some(release_id)
        || release.get("draft").and_then(serde_json::Value::as_bool) != Some(false)
        || release.get("prerelease").and_then(serde_json::Value::as_bool) != Some(false)
    {
        bail!("Update is not a published stable release: {release_id}");
    }
    let filename = super::release::artifact_filename(
        display_version,
        query,
        legacy_windows_update(),
        cfg!(all(target_os = "windows", not(feature = "flutter"))),
    );
    let download_url = format!(
        "https://github.com/ngtrongha/bvdkkh-remote-release/releases/download/{release_id}/{filename}"
    );
    let (size, sha256) = super::release::asset_details(release, &filename).ok_or_else(|| {
        hbb_common::anyhow::anyhow!("Release has no ready artifact with SHA256: {filename}")
    })?;
    Ok(VerifiedUpdateArtifact {
        version: display_version.to_owned(),
        url: download_url,
        #[cfg(target_os = "macos")]
        file_name: filename,
        size,
        sha256: sha256.to_ascii_lowercase(),
    })
}

fn bvdkkh_update_artifact_from_release(
    release_id: &str,
    display_version: &str,
    query: &UpdateArtifactQuery<'_>,
) -> ResultType<VerifiedUpdateArtifact> {
    if let Some(cached) = cached_bvdkkh_release_artifact(release_id, query) {
        return Ok(cached);
    }
    let api_url = format!(
        "https://api.github.com/repos/ngtrongha/bvdkkh-remote-release/releases/tags/{release_id}"
    );
    let client = create_http_client_with_url_strict(&api_url)?;
    let response = client
        .get(&api_url)
        .header(reqwest::header::USER_AGENT, "BVDKKH-Remote")
        .timeout(UPDATE_SIDECAR_HTTP_REQUEST_TIMEOUT)
        .send()?
        .error_for_status()?;
    let release: serde_json::Value = response.json()?;
    verified_bvdkkh_artifact_from_release_json(&release, release_id, display_version, query)
}

pub(super) fn legacy_windows_update() -> bool {
    #[cfg(target_os = "windows")]
    {
        !base::platform::windows::is_windows_version_or_greater(10, 0, 0, 0, 0)
    }
    #[cfg(not(target_os = "windows"))]
    {
        false
    }
}

fn fetch_update_sidecar_bytes(url: &str) -> ResultType<Vec<u8>> {
    let client = create_http_client_with_url_strict(url)?;
    let mut response = client
        .get(url)
        .timeout(UPDATE_SIDECAR_HTTP_REQUEST_TIMEOUT)
        .send()?;
    if !response.status().is_success() {
        bail!(
            "Failed to download update metadata sidecar: {}",
            response.status()
        );
    }
    read_limited_response_bytes(
        &mut response,
        UPDATE_METADATA_SIDECAR_MAX_BYTES,
        "Update metadata sidecar",
    )
}

fn read_limited_response_bytes<R: Read>(
    reader: &mut R,
    limit: u64,
    what: &str,
) -> ResultType<Vec<u8>> {
    let mut limited_reader = reader.take(limit.saturating_add(1));
    let mut bytes = Vec::new();
    limited_reader.read_to_end(&mut bytes)?;
    if bytes.len() as u64 > limit {
        bail!("{what} exceeds maximum allowed size of {limit} bytes");
    }
    Ok(bytes)
}

pub fn get_update_download_file_from_url(url: &str) -> Option<PathBuf> {
    let parsed = url::Url::parse(url).ok()?;
    // Check the raw prefix before Url normalizes default ports.
    if !url.starts_with("https://github.com/")
        || parsed.scheme() != "https"
        || parsed.host_str() != Some("github.com")
        || !parsed.username().is_empty()
        || parsed.password().is_some()
        || parsed.port().is_some()
        || parsed.query().is_some()
        || parsed.fragment().is_some()
    {
        return None;
    }

    let mut segments = parsed.path_segments()?;
    let owner = segments.next()?;
    let repo = segments.next()?;
    let releases = segments.next()?;
    let download = segments.next()?;
    let tag = segments.next()?;
    let filename = segments.next()?;

    let is_trusted_repo = (owner == "rustdesk" && repo == "rustdesk")
        || (owner == "ngtrongha" && repo == "bvdkkh-remote-release");
    if !is_trusted_repo
        || releases != "releases"
        || download != "download"
        || tag.is_empty()
        || segments.next().is_some()
        || !is_plain_update_filename(filename)
    {
        return None;
    }

    Some(std::env::temp_dir().join(filename))
}

fn is_plain_update_filename(filename: &str) -> bool {
    if filename.is_empty()
        || filename.contains('/')
        || filename.contains('\\')
        || filename.contains(':')
    {
        return false;
    }

    let mut components = Path::new(filename).components();
    matches!(
        components.next(),
        Some(Component::Normal(name)) if name.to_str() == Some(filename)
    ) && components.next().is_none()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn update_download_file_accepts_expected_github_asset_urls() {
        let file = get_update_download_file_from_url(
            "https://github.com/rustdesk/rustdesk/releases/download/1.4.0/rustdesk-1.4.0-x86_64.dmg",
        )
        .expect("valid GitHub release asset URL");

        assert_eq!(
            file.file_name().and_then(|name| name.to_str()),
            Some("rustdesk-1.4.0-x86_64.dmg")
        );

        let file2 = get_update_download_file_from_url(
            "https://github.com/ngtrongha/bvdkkh-remote-release/releases/download/v1.5.17/rustdesk-1.5.17-x86_64.exe",
        )
        .expect("valid ngtrongha GitHub release asset URL");

        assert_eq!(
            file2.file_name().and_then(|name| name.to_str()),
            Some("rustdesk-1.5.17-x86_64.exe")
        );
    }

    #[test]
    fn update_download_file_rejects_untrusted_or_malformed_urls() {
        for url in [
            "http://github.com/rustdesk/rustdesk/releases/download/1/rustdesk.exe",
            "https://example.com/rustdesk.exe",
            "https://github.com/other/project/releases/download/1/rustdesk.exe",
            "https://github.com/rustdesk/rustdesk/releases/download/1/",
            "https://github.com/rustdesk/rustdesk/releases/download/1/nested/rustdesk.exe",
            "https://github.com/rustdesk/rustdesk/releases/download/1/C:rustdesk.exe",
            "https://user@github.com/rustdesk/rustdesk/releases/download/1/rustdesk.exe",
            "https://github.com:443/rustdesk/rustdesk/releases/download/1/rustdesk.exe",
            "https://github.com/rustdesk/rustdesk/releases/download/1/rustdesk.exe?download=1",
            "https://github.com/rustdesk/rustdesk/releases/download/1/rustdesk.exe#download",
            "not a url",
        ] {
            assert!(get_update_download_file_from_url(url).is_none(), "{url}");
        }
    }

    #[test]
    fn cached_bvdkkh_release_artifact_matches_tag_and_query_only() {
        use serde_json::json;

        clear_cached_bvdkkh_release_artifact();
        let query = UpdateArtifactQuery {
            platform: current_update_platform(),
            arch: current_update_arch(),
            format: current_update_format(false),
        };
        let filename = super::super::release::artifact_filename(
            "1.5.20",
            &query,
            legacy_windows_update(),
            cfg!(all(target_os = "windows", not(feature = "flutter"))),
        );
        let digest = "a".repeat(64);
        let release = json!({
            "tag_name": "v1.5.20",
            "draft": false,
            "prerelease": false,
            "assets": [{
                "name": filename,
                "size": 12345,
                "state": "uploaded",
                "digest": format!("sha256:{digest}")
            }]
        });

        cache_bvdkkh_release_artifact(&release, &query);

        let hit = cached_bvdkkh_release_artifact("v1.5.20", &query)
            .expect("matching tag and query should hit cache");
        assert_eq!(hit.version, "1.5.20");
        assert_eq!(hit.size, 12345);
        assert_eq!(hit.sha256, digest);

        let other_arch = UpdateArtifactQuery {
            platform: current_update_platform(),
            arch: "other_arch",
            format: current_update_format(false),
        };
        let other_format = UpdateArtifactQuery {
            platform: current_update_platform(),
            arch: current_update_arch(),
            format: "other_fmt",
        };
        assert!(cached_bvdkkh_release_artifact("v1.5.19", &query).is_none());
        assert!(cached_bvdkkh_release_artifact("v1.5.20", &other_arch).is_none());
        assert!(cached_bvdkkh_release_artifact("v1.5.20", &other_format).is_none());

        clear_cached_bvdkkh_release_artifact();
        assert!(cached_bvdkkh_release_artifact("v1.5.20", &query).is_none());
    }
}
