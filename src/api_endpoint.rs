// Copyright (c) 2026 Nguyễn Trọng Hà. All rights reserved.
// Project: BVĐKKH - Remote
// Author: Nguyễn Trọng Hà

use hbb_common::{
    futures::{
        future::{BoxFuture, Shared},
        FutureExt,
    },
    tokio,
};
use std::{
    sync::{
        atomic::{AtomicBool, Ordering},
        Mutex,
    },
    time::{Duration, Instant},
};

pub const INTERNAL: &str = "http://172.16.3.28:21114";
const LEGACY_INTERNAL: &str = "http://connect.bvkhanhhoa.cloud:21114";
pub const PUBLIC: &str = "https://danhba.bvkhanhhoa.cloud";
const REFRESH_INTERVAL: Duration = Duration::from_secs(60);
const PROBE_TIMEOUT: Duration = Duration::from_millis(1000);

static USE_PUBLIC: AtomicBool = AtomicBool::new(false);
type Probe = Shared<BoxFuture<'static, bool>>;
static PROBE: Mutex<Option<(Instant, Probe)>> = Mutex::new(None);

fn hospital_suffix(url: &str) -> Option<&str> {
    [INTERNAL, LEGACY_INTERNAL, PUBLIC].iter().find_map(|origin| {
        url.strip_prefix(*origin).filter(|suffix| {
            suffix.is_empty() || suffix.starts_with('/') || suffix.starts_with('?')
        })
    })
}

fn selected_origin() -> &'static str {
    if USE_PUBLIC.load(Ordering::Relaxed) {
        PUBLIC
    } else {
        INTERNAL
    }
}

pub fn is_hospital_origin(origin: &str) -> bool {
    matches!(origin, INTERNAL | LEGACY_INTERNAL | PUBLIC)
}

pub fn cached_server(configured: String) -> String {
    if is_hospital_origin(&configured) {
        selected_origin().to_owned()
    } else {
        configured
    }
}

pub fn invalidate(url: &str) {
    if hospital_suffix(url).is_some() {
        *PROBE.lock().unwrap() = None;
    }
}

pub fn annotate_response(response: String, endpoint: &str) -> String {
    let (Ok(mut data), Ok(endpoint)) = (
        serde_json::from_str::<serde_json::Map<String, serde_json::Value>>(&response),
        url::Url::parse(endpoint),
    ) else {
        return response;
    };
    data.insert(
        "api_origin".to_owned(),
        serde_json::json!(endpoint.origin().ascii_serialization()),
    );
    serde_json::Value::Object(data).to_string()
}

async fn internal_available() -> bool {
    let client = match reqwest::Client::builder()
        .no_proxy()
        .timeout(PROBE_TIMEOUT)
        .redirect(reqwest::redirect::Policy::none())
        .build()
    {
        Ok(client) => client,
        Err(err) => {
            hbb_common::log::trace!("API health client failed: {err}");
            return false;
        }
    };
    let result = async {
        let response = client.get(format!("{INTERNAL}/healthz")).send().await?;
        let ok = response.status() == reqwest::StatusCode::OK;
        Ok::<_, reqwest::Error>(ok && response.text().await?.trim() == "ok")
    }
    .await;
    match result {
        Ok(available) => available,
        Err(err) => {
            hbb_common::log::trace!("Internal API health check failed: {err}");
            false
        }
    }
}

pub async fn resolve_url(url: String) -> String {
    let Some(suffix) = hospital_suffix(&url) else {
        return url;
    };
    let (probe, background_public) = {
        let mut cached = PROBE.lock().unwrap();
        let stale = cached
            .as_ref()
            .map_or(true, |(at, _)| at.elapsed() >= REFRESH_INTERVAL);
        if stale {
            let had_cached = cached.is_some();
            let probe = internal_available().boxed().shared();
            *cached = Some((Instant::now(), probe.clone()));
            let bg = had_cached && USE_PUBLIC.load(Ordering::Relaxed);
            (probe, bg)
        } else {
            match cached.as_ref() {
                Some((_, probe)) => (probe.clone(), false),
                None => return url,
            }
        }
    };
    if background_public {
        tokio::spawn(async move {
            let internal = probe.await;
            USE_PUBLIC.store(!internal, Ordering::Relaxed);
        });
        return format!("{PUBLIC}{suffix}");
    }
    let internal = probe.await;
    USE_PUBLIC.store(!internal, Ordering::Relaxed);
    format!("{}{suffix}", if internal { INTERNAL } else { PUBLIC })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reports_request_origin_without_credentials_or_query() {
        let response = annotate_response(
            r#"{"status_code":200,"body":"ok"}"#.to_owned(),
            "https://user:password@danhba.bvkhanhhoa.cloud/api/test?token=secret",
        );
        let data: serde_json::Value = serde_json::from_str(&response).unwrap();
        assert_eq!(data["api_origin"], PUBLIC);
        assert_eq!(data["body"], "ok");
        assert_eq!(
            annotate_response("transport failed".to_owned(), PUBLIC),
            "transport failed"
        );
    }

    #[test]
    fn recognizes_only_hospital_api_origins_and_preserves_path_and_query() {
        assert!(is_hospital_origin(LEGACY_INTERNAL));
        assert_eq!(
            hospital_suffix(&format!("{LEGACY_INTERNAL}/api/heartbeat?q=1")),
            Some("/api/heartbeat?q=1")
        );
        assert_eq!(
            hospital_suffix(&format!("{INTERNAL}/api/heartbeat?q=1")),
            Some("/api/heartbeat?q=1")
        );
        assert_eq!(
            hospital_suffix(&format!("{PUBLIC}/admin/login")),
            Some("/admin/login")
        );
        assert_eq!(
            hospital_suffix("https://danhba.bvkhanhhoa.cloud.evil.test/api"),
            None
        );
        assert_eq!(hospital_suffix("http://172.16.3.28:211140/api"), None);
        assert_eq!(hospital_suffix("https://custom.example/api"), None);
    }

    #[test]
    fn invalidate_clears_cached_probe_and_uses_fast_timeout() {
        assert_eq!(PROBE_TIMEOUT, Duration::from_millis(1000));
        let dummy = async { false }.boxed().shared();
        *PROBE.lock().unwrap() = Some((Instant::now(), dummy));
        invalidate("https://custom.example/api");
        assert!(PROBE.lock().unwrap().is_some());
        invalidate(&format!("{INTERNAL}/api/heartbeat"));
        assert!(PROBE.lock().unwrap().is_none());
    }
}
