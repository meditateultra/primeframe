use std::path::PathBuf;

use anyhow::{Context, Result, anyhow};
use serde::{Deserialize, Serialize};

#[derive(Clone, Debug, Deserialize, Serialize)]
#[serde(default)]
pub struct Settings {
    pub auto_check_updates: bool,
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            auto_check_updates: true,
        }
    }
}

pub fn data_directory() -> Result<PathBuf> {
    #[cfg(target_os = "windows")]
    let directory = std::env::var_os("LOCALAPPDATA").map(PathBuf::from);
    #[cfg(target_os = "macos")]
    let directory = std::env::var_os("HOME")
        .map(|home| PathBuf::from(home).join("Library/Application Support"));
    #[cfg(not(any(target_os = "macos", target_os = "windows")))]
    let directory = std::env::var_os("XDG_CONFIG_HOME")
        .map(PathBuf::from)
        .or_else(|| std::env::var_os("HOME").map(|home| PathBuf::from(home).join(".config")));
    directory
        .map(|directory| directory.join("PrimeFrame"))
        .ok_or_else(|| anyhow!("无法找到用户设置目录"))
}

impl Settings {
    pub fn load() -> Result<Self> {
        let path = data_directory()?.join("settings.json");
        match std::fs::read(&path) {
            Ok(bytes) => serde_json::from_slice(&bytes).context("无法读取更新设置"),
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => Ok(Self::default()),
            Err(error) => Err(error).context("无法读取更新设置"),
        }
    }

    pub fn save(&self) -> Result<()> {
        let directory = data_directory()?;
        std::fs::create_dir_all(&directory)?;
        std::fs::write(
            directory.join("settings.json"),
            serde_json::to_vec_pretty(self)?,
        )
        .context("无法保存更新设置")
    }
}
