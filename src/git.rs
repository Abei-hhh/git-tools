//! Git global configuration helpers for proxy and identity management.

use std::process::Command;

use anyhow::{anyhow, Context, Result};
#[cfg(windows)]
use std::os::windows::process::CommandExt;
#[cfg(windows)]
use windows_sys::Win32::System::Threading::CREATE_NO_WINDOW;

use crate::{
    logger,
    proxy::{GitProxyConfig, SystemProxyState},
};

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct GitIdentityConfig {
    pub user_name: String,
    pub user_email: String,
}

pub fn sync_git_proxy(state: &SystemProxyState) -> Result<()> {
    match state {
        SystemProxyState::Disabled => {
            logger::info("system proxy disabled, clearing Git global proxy");
            clear_all_git_proxy()
        }
        SystemProxyState::UnsupportedAuto {
            auto_detect,
            auto_config_url,
        } => {
            logger::info(&format!(
                "system proxy is PAC/WPAD (unsupported), clearing Git global proxy: auto_detect={}, auto_config_url={:?}",
                auto_detect, auto_config_url
            ));
            clear_all_git_proxy()
        }
        SystemProxyState::Manual(config) => apply_git_proxy(config),
    }
}

pub fn read_git_identity() -> Result<GitIdentityConfig> {
    Ok(GitIdentityConfig {
        user_name: get_git_value("user.name")?.unwrap_or_default(),
        user_email: get_git_value("user.email")?.unwrap_or_default(),
    })
}

pub fn write_git_identity(config: &GitIdentityConfig) -> Result<bool> {
    let user_name = config.user_name.trim();
    let user_email = config.user_email.trim();

    if let Ok(current) = read_git_identity() {
        if current.user_name == user_name && current.user_email == user_email {
            logger::info("Git identity unchanged, skipped rewriting global config");
            return Ok(false);
        }
    }

    if user_name.is_empty() {
        unset_git_value("user.name")?;
    } else {
        set_git_value("user.name", user_name)?;
    }

    if user_email.is_empty() {
        unset_git_value("user.email")?;
    } else {
        set_git_value("user.email", user_email)?;
    }

    logger::info(&format!(
        "updated Git identity: user.name={:?}, user.email={:?}",
        (!user_name.is_empty()).then_some(user_name),
        (!user_email.is_empty()).then_some(user_email)
    ));

    Ok(true)
}

fn apply_git_proxy(config: &GitProxyConfig) -> Result<()> {
    logger::info(&format!(
        "applying Git global proxy: http={:?}, https={:?}",
        config.http_proxy, config.https_proxy
    ));
    set_or_unset("http.proxy", config.http_proxy.as_deref())?;
    set_or_unset("https.proxy", config.https_proxy.as_deref())?;
    Ok(())
}

fn clear_all_git_proxy() -> Result<()> {
    unset_git_value("http.proxy")?;
    unset_git_value("https.proxy")?;
    Ok(())
}

fn set_or_unset(key: &str, value: Option<&str>) -> Result<()> {
    match value {
        Some(value) => set_git_value(key, value),
        None => unset_git_value(key),
    }
}

fn set_git_value(key: &str, value: &str) -> Result<()> {
    let output = git_command()
        .args(["config", "--global", "--replace-all", key, value])
        .output()
        .with_context(|| format!("failed to execute git while setting {key}"))?;

    if output.status.success() {
        return Ok(());
    }

    Err(anyhow!(
        "git rejected setting {key}: {}",
        stderr_or_stdout(&output.stderr, &output.stdout)
    ))
}

fn unset_git_value(key: &str) -> Result<()> {
    let output = git_command()
        .args(["config", "--global", "--unset-all", key])
        .output()
        .with_context(|| format!("failed to execute git while clearing {key}"))?;

    if output.status.success() {
        return Ok(());
    }

    let message = stderr_or_stdout(&output.stderr, &output.stdout);
    if message.contains("not found")
        || message.contains("No such section")
        || message.contains("No such key")
        || message.contains("does not exist")
    {
        return Ok(());
    }

    Err(anyhow!("git rejected clearing {key}: {message}"))
}

fn get_git_value(key: &str) -> Result<Option<String>> {
    let output = git_command()
        .args(["config", "--global", "--get", key])
        .output()
        .with_context(|| format!("failed to execute git while reading {key}"))?;

    if output.status.success() {
        let value = String::from_utf8_lossy(&output.stdout).trim().to_string();
        return Ok((!value.is_empty()).then_some(value));
    }

    let message = stderr_or_stdout(&output.stderr, &output.stdout);
    if message.contains("not found")
        || message.contains("No such section")
        || message.contains("No such key")
        || message.contains("does not exist")
    {
        return Ok(None);
    }

    Err(anyhow!("git rejected reading {key}: {message}"))
}

fn git_command() -> Command {
    let mut command = Command::new("git");
    #[cfg(windows)]
    {
        command.creation_flags(CREATE_NO_WINDOW);
    }
    command
}

fn stderr_or_stdout(stderr: &[u8], stdout: &[u8]) -> String {
    let stderr = String::from_utf8_lossy(stderr).trim().to_string();
    if !stderr.is_empty() {
        return stderr;
    }

    String::from_utf8_lossy(stdout).trim().to_string()
}
