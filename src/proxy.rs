//! Windows proxy state readers and parsers for Git-compatible settings.

use anyhow::{Context, Result};
use std::fmt;
use winreg::{enums::HKEY_CURRENT_USER, RegKey};

/// Git global proxy values derived from the current Windows proxy configuration.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct GitProxyConfig {
    pub http_proxy: Option<String>,
    pub https_proxy: Option<String>,
}

/// Windows system proxy state relevant to this application.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SystemProxyState {
    /// No manual or automatic proxy is enabled.
    Disabled,
    /// A manual proxy is enabled and can be mapped to Git configuration values.
    Manual(GitProxyConfig),
    /// Automatic proxy modes are detected but not interpreted by this application.
    UnsupportedAuto {
        auto_detect: bool,
        auto_config_url: Option<String>,
    },
}

impl SystemProxyState {
    pub fn describe(&self) -> String {
        match self {
            Self::Disabled => "disabled".to_string(),
            Self::Manual(config) => format!(
                "manual(http={:?}, https={:?})",
                config.http_proxy, config.https_proxy
            ),
            Self::UnsupportedAuto {
                auto_detect,
                auto_config_url,
            } => format!(
                "unsupported-auto(auto_detect={}, auto_config_url={:?})",
                auto_detect, auto_config_url
            ),
        }
    }
}

/// Reads the current Windows Internet Settings proxy state from the current user registry hive.
pub fn read_system_proxy_state() -> Result<SystemProxyState> {
    let hkcu = RegKey::predef(HKEY_CURRENT_USER);
    let internet_settings = hkcu
        .open_subkey(r"Software\Microsoft\Windows\CurrentVersion\Internet Settings")
        .context("failed to open Internet Settings registry key")?;

    let proxy_enable: u32 = internet_settings.get_value("ProxyEnable").unwrap_or(0);
    let proxy_server: String = internet_settings
        .get_value("ProxyServer")
        .unwrap_or_default();
    let auto_config_url: String = internet_settings
        .get_value("AutoConfigURL")
        .unwrap_or_default();
    let auto_detect: u32 = internet_settings.get_value("AutoDetect").unwrap_or(0);

    if proxy_enable == 1 {
        if let Some(config) = parse_manual_proxy(&proxy_server) {
            return Ok(SystemProxyState::Manual(config));
        }

        return Ok(SystemProxyState::Disabled);
    }

    let auto_config_url = auto_config_url.trim().to_owned();
    if auto_detect != 0 || !auto_config_url.is_empty() {
        return Ok(SystemProxyState::UnsupportedAuto {
            auto_detect: auto_detect != 0,
            auto_config_url: (!auto_config_url.is_empty()).then_some(auto_config_url),
        });
    }

    Ok(SystemProxyState::Disabled)
}

/// Parses the registry ProxyServer value into Git proxy keys.
fn parse_manual_proxy(raw: &str) -> Option<GitProxyConfig> {
    let raw = raw.trim();
    if raw.is_empty() {
        return None;
    }

    if !raw.contains('=') {
        let proxy = normalize_proxy_url(raw, "http");
        return Some(GitProxyConfig {
            http_proxy: proxy.clone(),
            https_proxy: proxy,
        });
    }

    let mut http_proxy = None;
    let mut https_proxy = None;
    let mut socks_proxy = None;

    for part in raw
        .split(';')
        .map(str::trim)
        .filter(|part| !part.is_empty())
    {
        let Some((key, value)) = part.split_once('=') else {
            let proxy = normalize_proxy_url(part, "http");
            if http_proxy.is_none() {
                http_proxy = proxy.clone();
            }
            if https_proxy.is_none() {
                https_proxy = proxy;
            }
            continue;
        };

        match key.trim().to_ascii_lowercase().as_str() {
            "http" => http_proxy = normalize_proxy_url(value, "http"),
            "https" => https_proxy = normalize_proxy_url(value, "http"),
            "socks" => socks_proxy = normalize_proxy_url(value, "socks5h"),
            _ => {}
        }
    }

    if http_proxy.is_none() && https_proxy.is_none() {
        if let Some(proxy) = socks_proxy {
            http_proxy = Some(proxy.clone());
            https_proxy = Some(proxy);
        }
    }

    Some(GitProxyConfig {
        http_proxy,
        https_proxy,
    })
}

/// Ensures a proxy endpoint has an explicit URI scheme before it is written to Git config.
fn normalize_proxy_url(raw: &str, default_scheme: &str) -> Option<String> {
    let raw = raw.trim();
    if raw.is_empty() {
        return None;
    }

    if raw.contains("://") {
        return Some(raw.to_string());
    }

    Some(format!("{default_scheme}://{raw}"))
}

impl fmt::Display for SystemProxyState {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.describe())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_single_manual_proxy() {
        let config = parse_manual_proxy("127.0.0.1:7890").unwrap();
        assert_eq!(config.http_proxy.as_deref(), Some("http://127.0.0.1:7890"));
        assert_eq!(config.https_proxy.as_deref(), Some("http://127.0.0.1:7890"));
    }

    #[test]
    fn parses_split_http_https_proxy() {
        let config = parse_manual_proxy("http=127.0.0.1:7890;https=127.0.0.1:7891").unwrap();
        assert_eq!(config.http_proxy.as_deref(), Some("http://127.0.0.1:7890"));
        assert_eq!(config.https_proxy.as_deref(), Some("http://127.0.0.1:7891"));
    }

    #[test]
    fn falls_back_to_socks_proxy() {
        let config = parse_manual_proxy("socks=127.0.0.1:1080").unwrap();
        assert_eq!(
            config.http_proxy.as_deref(),
            Some("socks5h://127.0.0.1:1080")
        );
        assert_eq!(
            config.https_proxy.as_deref(),
            Some("socks5h://127.0.0.1:1080")
        );
    }

    #[test]
    fn keeps_explicit_scheme() {
        let config =
            parse_manual_proxy("http=http://127.0.0.1:7890;https=socks5://127.0.0.1:1080").unwrap();
        assert_eq!(config.http_proxy.as_deref(), Some("http://127.0.0.1:7890"));
        assert_eq!(
            config.https_proxy.as_deref(),
            Some("socks5://127.0.0.1:1080")
        );
    }
}
