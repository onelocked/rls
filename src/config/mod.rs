use crate::error::{ConfigErrorKind, RlsError};
use crate::theme::{load_theme, Theme};
use serde::{Deserialize, Serialize};
use std::fs;
use std::path::PathBuf;

#[derive(Debug, Serialize, Deserialize, Clone)]
#[serde(default)]
pub struct TableFormatterConfig {
    pub columns: Vec<String>,
}

impl Default for TableFormatterConfig {
    fn default() -> Self {
        Self {
            columns: vec![
                "permissions".to_string(),
                "size".to_string(),
                "modified".to_string(),
                "name".to_string(),
            ],
        }
    }
}

#[derive(Debug, Serialize, Deserialize, Clone, Default)]
#[serde(default)]
pub struct FormatterConfig {
    pub table: TableFormatterConfig,
}

#[derive(Debug, Serialize, Deserialize, Clone)]
#[serde(default)]
pub struct SortConfig {
    pub dirs_first: bool,
    pub case_sensitive: bool,
    pub natural: bool,
}

impl Default for SortConfig {
    fn default() -> Self {
        Self {
            dirs_first: false,
            case_sensitive: false,
            natural: true,
        }
    }
}

#[derive(Debug, Serialize, Deserialize, Clone, Default)]
#[serde(default)]
pub struct FilterConfig {
    pub case_sensitive: bool,
    pub no_dotfiles: bool,
}

// Unknown keys are ignored, so configs from the full rls build still load.
#[derive(Debug, Serialize, Deserialize, Clone)]
#[serde(default)]
pub struct Config {
    pub show_icons: bool,
    pub sort: SortConfig,
    pub filter: FilterConfig,
    pub formatters: FormatterConfig,
    pub theme: String,
    pub permission_format: String,
}

impl Default for Config {
    fn default() -> Self {
        Self {
            show_icons: false,
            sort: SortConfig::default(),
            filter: FilterConfig::default(),
            formatters: FormatterConfig::default(),
            theme: "default".to_string(),
            permission_format: "symbolic".to_string(),
        }
    }
}

impl Config {
    pub fn load() -> (Self, Option<RlsError>) {
        let path = config_path();
        match fs::read_to_string(&path) {
            Ok(contents) => match toml::from_str(&contents) {
                Ok(config) => (config, None),
                Err(error) => (
                    Config::default(),
                    Some(RlsError::Config(ConfigErrorKind::InvalidFormat(format!(
                        "{}: {}",
                        path.display(),
                        error
                    )))),
                ),
            },
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => {
                (Config::default(), None)
            }
            Err(error) => (Config::default(), Some(RlsError::Io(error))),
        }
    }

    pub fn get_theme(&self) -> Theme {
        load_theme(&self.theme).unwrap_or_default()
    }
}

pub fn config_dir() -> PathBuf {
    if let Some(path) = std::env::var_os("RLS_CONFIG_PATH").filter(|path| !path.is_empty()) {
        return PathBuf::from(path);
    }
    crate::utils::paths::home_dir()
        .unwrap_or_else(|| PathBuf::from("."))
        .join(".config")
        .join("rls")
}

pub fn config_path() -> PathBuf {
    config_dir().join("config.toml")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn config_path_env_override_and_empty_fallback() {
        let original = std::env::var_os("RLS_CONFIG_PATH");
        std::env::set_var("RLS_CONFIG_PATH", "/tmp/rls-test");
        assert_eq!(config_dir(), PathBuf::from("/tmp/rls-test"));
        assert_eq!(config_path(), PathBuf::from("/tmp/rls-test/config.toml"));

        std::env::set_var("RLS_CONFIG_PATH", "");
        assert!(config_path().ends_with(".config/rls/config.toml"));

        match original {
            Some(value) => std::env::set_var("RLS_CONFIG_PATH", value),
            None => std::env::remove_var("RLS_CONFIG_PATH"),
        }
    }
}
