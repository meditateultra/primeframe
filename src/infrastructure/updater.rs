use std::time::Duration;

use anyhow::{Context, Result, bail};
use semver::Version;
use serde::Deserialize;

pub const CURRENT_VERSION: &str = env!("CARGO_PKG_VERSION");
pub const RELEASES_URL: &str = "https://github.com/meditateultra/primeframe/releases";
const LATEST_URL: &str = "https://api.github.com/repos/meditateultra/primeframe/releases/latest";

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum UpdateStatus {
    NotChecked,
    Checking,
    NoRelease,
    Current,
    Available { version: String, url: String },
    Failed(String),
}

impl UpdateStatus {
    pub fn message(&self) -> String {
        match self {
            Self::NotChecked => "尚未检查更新".into(),
            Self::Checking => "正在检查更新…".into(),
            Self::NoRelease => "暂未发布版本".into(),
            Self::Current => "已是最新版本".into(),
            Self::Available { version, .. } => format!("发现新版本 {version}"),
            Self::Failed(error) => format!("检查失败：{error}"),
        }
    }
}

pub fn check() -> Result<UpdateStatus> {
    check_at_url(LATEST_URL)
}

fn check_at_url(url: &str) -> Result<UpdateStatus> {
    let config = ureq::Agent::config_builder()
        .timeout_global(Some(Duration::from_secs(15)))
        .max_redirects(0)
        .build();
    let agent: ureq::Agent = config.into();
    let response = agent
        .get(url)
        .header("Accept", "application/vnd.github+json")
        .header("X-GitHub-Api-Version", "2022-11-28")
        .header(
            "User-Agent",
            concat!("PrimeFrame/", env!("CARGO_PKG_VERSION")),
        )
        .call();
    let mut response = match response {
        Ok(response) => response,
        Err(ureq::Error::StatusCode(404)) => return Ok(UpdateStatus::NoRelease),
        Err(ureq::Error::StatusCode(403 | 429)) => {
            bail!("GitHub 暂时限制请求，请稍后重试");
        }
        Err(ureq::Error::StatusCode(code)) => bail!("GitHub 返回 HTTP {code}"),
        Err(_) => bail!("无法连接 GitHub，请检查网络后重试"),
    };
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
    #[ignore = "requires network access to GitHub"]
    fn checks_the_public_release_without_authorization() {
        let status = check().unwrap();
        assert!(matches!(
            status,
            UpdateStatus::NoRelease | UpdateStatus::Current | UpdateStatus::Available { .. }
        ));
    }

    #[test]
    fn public_checks_handle_releases_missing_releases_and_rate_limits_without_credentials() {
        use std::io::{Read, Write};
        use std::net::TcpListener;

        for (code, body) in [
            (200, release("9.0.0").to_string()),
            (404, "{}".into()),
            (403, "{}".into()),
            (429, "{}".into()),
            (500, "{}".into()),
            (200, "{}".into()),
        ] {
            let listener = TcpListener::bind("127.0.0.1:0").unwrap();
            let url = format!("http://{}/releases/latest", listener.local_addr().unwrap());
            let valid_release = body != "{}";
            let server = std::thread::spawn(move || {
                let (mut stream, _) = listener.accept().unwrap();
                stream
                    .set_read_timeout(Some(Duration::from_secs(5)))
                    .unwrap();
                let mut request = Vec::new();
                let mut buffer = [0; 1024];
                while !request.windows(4).any(|bytes| bytes == b"\r\n\r\n") {
                    let count = stream.read(&mut buffer).unwrap();
                    assert!(count > 0);
                    request.extend_from_slice(&buffer[..count]);
                }
                let request = String::from_utf8(request).unwrap().to_lowercase();
                assert!(request.starts_with("get /releases/latest "));
                assert!(request.contains("user-agent: primeframe/"));
                assert!(!request.contains("authorization:"));
                write!(
                    stream,
                    "HTTP/1.1 {code} Test\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}",
                    body.len()
                )
                .unwrap();
            });
            let result = check_at_url(&url);
            server.join().unwrap();
            match code {
                200 if valid_release => assert!(matches!(
                    result.unwrap(),
                    UpdateStatus::Available { version, .. } if version == "9.0.0"
                )),
                404 => assert_eq!(result.unwrap(), UpdateStatus::NoRelease),
                403 | 429 => assert!(result.unwrap_err().to_string().contains("稍后重试")),
                _ => assert!(result.is_err()),
            }
        }
    }
}
