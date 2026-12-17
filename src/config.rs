use crate::{model::Sort, shell};
use serde::{Deserialize, Serialize};
use std::{
    env, fs, io,
    path::{Path, PathBuf},
};

#[derive(Serialize, Deserialize, Clone)]
pub struct Favorite {
    pub name: String,
    pub path: PathBuf,
}

#[derive(Serialize, Deserialize, Clone)]
#[serde(default)]
pub struct TabState {
    pub path: PathBuf,
    pub grid: bool,
    pub sort: Sort,
}

impl Default for TabState {
    fn default() -> Self {
        Self {
            path: home(),
            grid: false,
            sort: Sort::default(),
        }
    }
}

#[derive(Serialize, Deserialize)]
#[serde(default)]
pub struct Config {
    pub favorites: Vec<Favorite>,
    pub tabs: Vec<TabState>,
    pub active: usize,
    pub extensions: bool,
    pub hidden: bool,
    pub motion: bool,
}

pub fn home() -> PathBuf {
    env::var_os("USERPROFILE")
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from("C:\\"))
}

pub fn location() -> PathBuf {
    env::var_os("CALDERA_CONFIG")
        .map(PathBuf::from)
        .unwrap_or_else(|| {
            env::var_os("APPDATA")
                .map(PathBuf::from)
                .unwrap_or_else(|| home().join("AppData\\Roaming"))
                .join("Caldera\\settings.json")
        })
}

impl Default for Config {
    fn default() -> Self {
        let favorites = shell::known_folders()
            .into_iter()
            .map(|(name, path)| Favorite {
                name: name.into(),
                path,
            })
            .collect();
        Self {
            favorites,
            tabs: vec![TabState::default()],
            active: 0,
            extensions: true,
            hidden: true,
            motion: true,
        }
    }
}

impl Config {
    pub fn load() -> (Self, Option<String>) {
        let path = location();
        match fs::read(&path) {
            Ok(data) => match serde_json::from_slice::<Self>(&data) {
                Ok(mut conf) => {
                    if conf.tabs.is_empty() {
                        conf.tabs.push(TabState::default());
                    }
                    conf.active = conf.active.min(conf.tabs.len() - 1);
                    (conf, None)
                }
                Err(e) => {
                    let _ = fs::copy(&path, path.with_extension("invalid.json"));
                    (
                        Self::default(),
                        Some(format!("Could not read preferences · {e}")),
                    )
                }
            },
            Err(e) if e.kind() == io::ErrorKind::NotFound => (Self::default(), None),
            Err(e) => (
                Self::default(),
                Some(format!("Could not load settings · {e}")),
            ),
        }
    }

    pub fn save(&self, path: &Path) -> io::Result<()> {
        if let Some(parent) = path.parent() {
            fs::create_dir_all(parent)?;
        }
        let tmp = path.with_extension(format!("{}.tmp", std::process::id()));
        fs::write(&tmp, serde_json::to_vec_pretty(self)?)?;
        fs::rename(tmp, path)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn config_roundtrip() -> Result<(), Box<dyn std::error::Error>> {
        let c = Config::default();
        let d: Config = serde_json::from_slice(&serde_json::to_vec(&c)?)?;
        assert!(d.extensions && d.hidden && !d.tabs.is_empty());
        assert_eq!(c.favorites.len(), d.favorites.len());
        Ok(())
    }
}
