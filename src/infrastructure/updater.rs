use std::time::Duration;

use anyhow::{Context, Result, bail};
use semver::Version;
use serde::Deserialize;

pub const CURRENT_VERSION: &str = env!("CARGO_PKG_VERSION");
pub const RELEASES_URL: &str = "https://github.com/meditateultra/primeframe/releases";
pub const TOKEN_URL: &str = "https://github.com/settings/personal-access-tokens/new";
const LATEST_URL: &str = "https://api.github.com/repos/meditateultra/primeframe/releases/latest";

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum UpdateStatus {
    NotChecked,
    Checking,
    AuthorizationRequired,
    Current,
    Available { version: String, url: String },
    Failed(String),
}

impl UpdateStatus {
    pub fn message(&self) -> String {
        match self {
            Self::NotChecked => "尚未检查更新".into(),
            Self::Checking => "正在检查更新…".into(),
            Self::AuthorizationRequired => "请先授权检查 GitHub 更新".into(),
            Self::Current => "已是最新版本".into(),
            Self::Available { version, .. } => format!("发现新版本 {version}"),
            Self::Failed(error) => format!("检查失败：{error}"),
        }
    }
}

fn credential() -> Result<keyring::Entry> {
    keyring::Entry::new("com.primeframe.updates", "github").context("无法访问系统凭据存储")
}

pub fn read_token() -> Result<Option<String>> {
    match credential()?.get_password() {
        Ok(token) => Ok(Some(token)),
        Err(keyring::Error::NoEntry) => Ok(None),
        Err(_) => bail!("无法读取系统中保存的 GitHub 授权"),
    }
}

pub fn store_token(token: &str) -> Result<()> {
    credential()?
        .set_password(token)
        .context("无法将 GitHub 授权保存到系统凭据存储")
}

pub fn clear_token() -> Result<()> {
    match credential()?.delete_credential() {
        Ok(()) | Err(keyring::Error::NoEntry) => Ok(()),
        Err(_) => bail!("无法清除 GitHub 授权"),
    }
}

pub fn check() -> Result<UpdateStatus> {
    let Some(token) = read_token()? else {
        return Ok(UpdateStatus::AuthorizationRequired);
    };
    check_with_token(&token)
}

pub fn check_with_token(token: &str) -> Result<UpdateStatus> {
    let token = token.trim();
    if token.is_empty() || token.chars().any(char::is_whitespace) {
        bail!("令牌为空或包含空白字符");
    }
    let config = ureq::Agent::config_builder()
        .timeout_global(Some(Duration::from_secs(15)))
        .max_redirects(0)
        .build();
    let agent: ureq::Agent = config.into();
    let mut response = agent
        .get(LATEST_URL)
        .header("Accept", "application/vnd.github+json")
        .header("X-GitHub-Api-Version", "2022-11-28")
        .header(
            "User-Agent",
            concat!("PrimeFrame/", env!("CARGO_PKG_VERSION")),
        )
        .header("Authorization", &format!("Bearer {token}"))
        .call()
        .map_err(|error| match error {
            ureq::Error::StatusCode(401 | 403 | 404) => {
                anyhow::anyhow!("GitHub 授权无效、权限不足或尚无可访问的发布版本")
            }
            ureq::Error::StatusCode(code) => anyhow::anyhow!("GitHub 返回 HTTP {code}"),
            _ => anyhow::anyhow!("无法连接 GitHub，请检查网络后重试"),
        })?;
    // Read a bounded response and never display HTTP headers or tokens in an error.
    let bytes = response
        .body_mut()
        .with_config()
        .limit(1024 * 1024)
        .read_to_vec()
        .context("无法读取 GitHub 发布信息")?;
    status_from_release(&bytes, CURRENT_VERSION)
}

#[derive(Deserialize)]
struct Release {
    tag_name: String,
    html_url: String,
    #[serde(default)]
    draft: bool,
    #[serde(default)]
    prerelease: bool,
    assets: Vec<ReleaseAsset>,
}

#[derive(Deserialize)]
struct ReleaseAsset {
    name: String,
}

fn status_from_release(bytes: &[u8], current_version: &str) -> Result<UpdateStatus> {
    let release: Release = serde_json::from_slice(bytes).context("发布信息格式无效")?;
    let version =
        Version::parse(release.tag_name.trim_start_matches('v')).context("发布版本号无效")?;
    let current = Version::parse(current_version)?;
    if release.draft || release.prerelease || !version.pre.is_empty() {
        bail!("暂未找到正式发布版本");
    }
    if !release
        .html_url
        .starts_with(&format!("{RELEASES_URL}/tag/"))
    {
        bail!("发布下载地址无效");
    }
    if version <= current {
        return Ok(UpdateStatus::Current);
    }
    #[cfg(target_os = "macos")]
    let suffix = "-macOS-arm64.pkg";
    #[cfg(target_os = "windows")]
    let suffix = "-Windows-x64-Setup.exe";
    #[cfg(not(any(target_os = "macos", target_os = "windows")))]
    let suffix = "-Linux";
    if !release
        .assets
        .iter()
        .any(|asset| asset.name == format!("PrimeFrame-{version}{suffix}"))
    {
        bail!("新版本的本平台安装包尚未发布完成，请稍后重试");
    }
    Ok(UpdateStatus::Available {
        version: version.to_string(),
        url: release.html_url,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn release(version: &str) -> serde_json::Value {
        serde_json::json!({
            "tag_name": format!("v{version}"),
            "html_url": format!("{RELEASES_URL}/tag/v{version}"),
            "assets": [
                {"name": format!("PrimeFrame-{version}-macOS-arm64.pkg")},
                {"name": format!("PrimeFrame-{version}-Windows-x64-Setup.exe")},
                {"name": format!("PrimeFrame-{version}-Linux")}
            ]
        })
    }

    #[test]
    fn compares_semantic_versions_and_ignores_older_releases() {
        let bytes = serde_json::to_vec(&release("0.10.0")).unwrap();
        assert!(matches!(status_from_release(&bytes, "0.2.0").unwrap(),
            UpdateStatus::Available { version, .. } if version == "0.10.0"));
        assert_eq!(
            status_from_release(&bytes, "0.10.0").unwrap(),
            UpdateStatus::Current
        );
        assert_eq!(
            status_from_release(&bytes, "1.0.0").unwrap(),
            UpdateStatus::Current
        );
    }

    #[test]
    fn rejects_unfinished_releases_and_untrusted_download_links() {
        for field in ["draft", "prerelease"] {
            let mut value = release("1.0.0");
            value[field] = true.into();
            assert!(status_from_release(&serde_json::to_vec(&value).unwrap(), "0.2.0").is_err());
        }
        let mut value = release("1.0.0");
        value["assets"] = serde_json::json!([]);
        assert!(status_from_release(&serde_json::to_vec(&value).unwrap(), "0.2.0").is_err());
        value = release("1.0.0");
        value["html_url"] = "https://example.com/installer".into();
        assert!(status_from_release(&serde_json::to_vec(&value).unwrap(), "0.2.0").is_err());
        assert!(status_from_release(b"{}", "0.2.0").is_err());
    }

    #[test]
    #[ignore = "requires PRIMEFRAME_UPDATE_TEST_TOKEN with private repository read access"]
    fn checks_the_private_release_with_real_github_authorization() {
        let token = std::env::var("PRIMEFRAME_UPDATE_TEST_TOKEN").expect("test token is required");
        let status = check_with_token(&token).unwrap();
        assert!(matches!(
            status,
            UpdateStatus::Current | UpdateStatus::Available { .. }
        ));
    }
}
