// Copyright (c) 2026 Nguyễn Trọng Hà. All rights reserved.
// Project: BVĐKKH - Remote
// Author: Nguyễn Trọng Hà

use hbb_common::{
    config::{self, Config},
    log,
};
use serde::{Deserialize, Serialize};
use std::path::PathBuf;
use std::time::Duration;

const DEFAULT_ORG_TITLE: &str = "Bệnh viện Đa khoa Khánh Hòa";
const DEFAULT_MESSAGE_TEMPLATE: &str = "{name} thuộc {department} đang truy cập để sửa lỗi";
const DEFAULT_SUBTITLE: &str = "Màn hình và thao tác tại máy tạm thời được khóa để bảo mật thông tin công việc. Mọi thao tác sẽ tự khôi phục ngay khi phiên hỗ trợ kết thúc.";
const DEFAULT_DEPARTMENT: &str = "Tổ CNTT";
const DEFAULT_AUTO_ENABLE_MODE: &str = "manual";

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct PrivacyScreenConfig {
    pub enabled: bool,
    pub organization_title: String,
    pub message_template: String,
    pub subtitle: String,
    pub default_department: String,
    pub auto_enable_mode: String,
    pub updated_at: i64,
}

impl Default for PrivacyScreenConfig {
    fn default() -> Self {
        Self {
            enabled: true,
            organization_title: DEFAULT_ORG_TITLE.to_string(),
            message_template: DEFAULT_MESSAGE_TEMPLATE.to_string(),
            subtitle: DEFAULT_SUBTITLE.to_string(),
            default_department: DEFAULT_DEPARTMENT.to_string(),
            auto_enable_mode: DEFAULT_AUTO_ENABLE_MODE.to_string(),
            updated_at: 0,
        }
    }
}

#[derive(Debug, Clone, Deserialize, Default)]
#[serde(default)]
struct ServerPrivacyScreenResponse {
    enabled: bool,
    organization_title: String,
    message_template: String,
    rendered_message: String,
    subtitle: String,
    default_department: String,
    auto_enable_mode: String,
    device_is_vip: bool,
    updated_at: i64,
}

#[derive(Debug, Clone)]
pub struct PrivacyScreenRenderData {
    pub enabled: bool,
    pub organization_title: String,
    pub main_message: String,
    pub subtitle: String,
    pub hostname: String,
    pub started_at: String,
    pub auto_enable_mode: String,
    pub device_is_vip: bool,
}

fn cache_file_path() -> PathBuf {
    #[cfg(windows)]
    {
        let program_data =
            std::env::var("ProgramData").unwrap_or_else(|_| r"C:\ProgramData".to_string());
        PathBuf::from(program_data)
            .join("BVDKKH-Remote")
            .join("privacy_screen.json")
    }
    #[cfg(not(windows))]
    {
        std::env::temp_dir().join("bvdkkh_privacy_screen.json")
    }
}

fn resolve_api_server() -> String {
    let api_server = crate::get_api_server(
        Config::get_option("api-server"),
        Config::get_option("custom-rendezvous-server"),
    );
    let trimmed = api_server.trim().trim_end_matches('/');
    if trimmed.is_empty() {
        crate::api_endpoint::INTERNAL.to_string()
    } else {
        trimmed.to_string()
    }
}

fn load_cached_config() -> PrivacyScreenConfig {
    let path = cache_file_path();
    if let Ok(raw) = std::fs::read_to_string(&path) {
        if let Ok(cfg) = serde_json::from_str::<PrivacyScreenConfig>(&raw) {
            return normalize_config(cfg);
        }
    }
    PrivacyScreenConfig::default()
}

fn save_cached_config(cfg: &PrivacyScreenConfig) {
    let path = cache_file_path();
    if let Some(parent) = path.parent() {
        let _ = std::fs::create_dir_all(parent);
    }
    if let Ok(raw) = serde_json::to_string_pretty(cfg) {
        let _ = std::fs::write(&path, raw);
    }
}

fn normalize_config(mut cfg: PrivacyScreenConfig) -> PrivacyScreenConfig {
    if cfg.organization_title.trim().is_empty() {
        cfg.organization_title = DEFAULT_ORG_TITLE.to_string();
    }
    if cfg.message_template.trim().is_empty() {
        cfg.message_template = DEFAULT_MESSAGE_TEMPLATE.to_string();
    }
    if cfg.subtitle.trim().is_empty() {
        cfg.subtitle = DEFAULT_SUBTITLE.to_string();
    }
    if cfg.default_department.trim().is_empty() {
        cfg.default_department = DEFAULT_DEPARTMENT.to_string();
    }
    match cfg.auto_enable_mode.trim().to_ascii_lowercase().as_str() {
        "vip_only" => cfg.auto_enable_mode = "vip_only".to_string(),
        "all" => cfg.auto_enable_mode = "all".to_string(),
        _ => cfg.auto_enable_mode = "manual".to_string(),
    }
    cfg
}

pub fn render_template(
    template: &str,
    name: &str,
    username: &str,
    department: &str,
    hostname: &str,
) -> String {
    let resolved_name = if !name.trim().is_empty() {
        name.trim()
    } else if !username.trim().is_empty() {
        username.trim()
    } else {
        "Kỹ thuật viên"
    };
    let resolved_username = if !username.trim().is_empty() {
        username.trim()
    } else {
        resolved_name
    };
    let resolved_dept = if !department.trim().is_empty() {
        department.trim()
    } else {
        DEFAULT_DEPARTMENT
    };
    let resolved_host = if !hostname.trim().is_empty() {
        hostname.trim()
    } else {
        "máy trạm"
    };

    template
        .replace("{name}", resolved_name)
        .replace("{username}", resolved_username)
        .replace("{department}", resolved_dept)
        .replace("{hostname}", resolved_host)
}

fn fetch_from_server(
    actor_name: &str,
    actor_id: &str,
    hostname: &str,
    device_id: &str,
    timeout_ms: u64,
) -> Option<ServerPrivacyScreenResponse> {
    let api_server = resolve_api_server();
    let actor_name = actor_name.to_string();
    let actor_id = actor_id.to_string();
    let hostname = hostname.to_string();
    let device_id = device_id.to_string();

    // Run reqwest::blocking on a dedicated OS thread so it never panics when
    // invoked from a Tokio runtime thread (e.g. server connection tasks).
    std::thread::spawn(move || {
        let client = reqwest::blocking::Client::builder()
            .timeout(Duration::from_millis(timeout_ms))
            .build()
            .ok()?;

        let url = format!("{}/api/privacy-screen", api_server);
        let resp = client
            .get(&url)
            .query(&[
                ("actor", actor_name.as_str()),
                ("actor_id", actor_id.as_str()),
                ("hostname", hostname.as_str()),
                ("device_id", device_id.as_str()),
            ])
            .send()
            .ok()?;
        if !resp.status().is_success() {
            return None;
        }

        let json_data = resp.json::<serde_json::Value>().ok()?;
        let data = json_data.get("data").unwrap_or(&json_data).clone();
        serde_json::from_value::<ServerPrivacyScreenResponse>(data).ok()
    })
    .join()
    .ok()
    .flatten()
}

pub fn sync_privacy_screen_config_background() {
    let hostname = crate::common::hostname();
    let device_id = Config::get_id();
    if let Some(remote) = fetch_from_server("", "", &hostname, &device_id, 2000) {
        let cfg = normalize_config(PrivacyScreenConfig {
            enabled: remote.enabled,
            organization_title: remote.organization_title,
            message_template: remote.message_template,
            subtitle: remote.subtitle,
            default_department: remote.default_department,
            auto_enable_mode: remote.auto_enable_mode,
            updated_at: remote.updated_at,
        });
        save_cached_config(&cfg);
    }
}

pub fn resolve_for_session(actor_name: &str, actor_id: &str) -> PrivacyScreenRenderData {
    let hostname = crate::common::hostname();
    let device_id = Config::get_id();
    let started_at = chrono::Local::now().format("%H:%M").to_string();
    let clean_actor = actor_name.trim();
    let clean_actor_id = actor_id.trim();
    let clean_username = clean_actor_id.strip_suffix("-web").unwrap_or(clean_actor_id);

    if let Some(remote) = fetch_from_server(clean_actor, clean_actor_id, &hostname, &device_id, 1200)
    {
        let cfg = normalize_config(PrivacyScreenConfig {
            enabled: remote.enabled,
            organization_title: remote.organization_title,
            message_template: remote.message_template,
            subtitle: remote.subtitle,
            default_department: remote.default_department,
            auto_enable_mode: remote.auto_enable_mode,
            updated_at: remote.updated_at,
        });
        save_cached_config(&cfg);

        let main_message = if !remote.rendered_message.trim().is_empty() {
            remote.rendered_message.trim().to_string()
        } else {
            render_template(
                &cfg.message_template,
                clean_actor,
                clean_username,
                &cfg.default_department,
                &hostname,
            )
        };

        return PrivacyScreenRenderData {
            enabled: cfg.enabled,
            organization_title: cfg.organization_title,
            main_message,
            subtitle: cfg.subtitle,
            hostname,
            started_at,
            auto_enable_mode: cfg.auto_enable_mode,
            device_is_vip: remote.device_is_vip,
        };
    }

    log::debug!("Privacy screen API unreachable; using local cached template");
    let cached = load_cached_config();
    let main_message = render_template(
        &cached.message_template,
        clean_actor,
        clean_username,
        &cached.default_department,
        &hostname,
    );

    PrivacyScreenRenderData {
        enabled: cached.enabled,
        organization_title: cached.organization_title,
        main_message,
        subtitle: cached.subtitle,
        hostname,
        started_at,
        auto_enable_mode: cached.auto_enable_mode,
        device_is_vip: false,
    }
}

pub fn should_auto_enable(actor_name: &str, actor_id: &str) -> bool {
    let data = resolve_for_session(actor_name, actor_id);
    if !data.enabled {
        return false;
    }
    let local_is_vip = Config::get_option("is-vip") == "Y"
        || config::LocalConfig::get_option("is-vip") == "Y";
    match data.auto_enable_mode.as_str() {
        "all" => true,
        "vip_only" => data.device_is_vip || local_is_vip,
        _ => false,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn renders_vietnamese_placeholders_and_fallbacks() {
        let out = render_template(
            "{name} thuộc {department} đang truy cập máy {hostname} (@{username})",
            "Nguyễn Trọng Hà",
            "ha_cntt",
            "Tổ CNTT",
            "PC-KETOAN-02",
        );
        assert_eq!(
            out,
            "Nguyễn Trọng Hà thuộc Tổ CNTT đang truy cập máy PC-KETOAN-02 (@ha_cntt)"
        );

        let fallback = render_template(DEFAULT_MESSAGE_TEMPLATE, "", "", "", "");
        assert_eq!(
            fallback,
            "Kỹ thuật viên thuộc Tổ CNTT đang truy cập để sửa lỗi"
        );
    }

    #[test]
    fn normalizes_invalid_auto_enable_mode() {
        let cfg = normalize_config(PrivacyScreenConfig {
            auto_enable_mode: "invalid_mode".to_string(),
            ..Default::default()
        });
        assert_eq!(cfg.auto_enable_mode, "manual");
        assert_eq!(cfg.organization_title, DEFAULT_ORG_TITLE);
    }
}
