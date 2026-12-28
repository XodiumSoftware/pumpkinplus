//! Configuration management system.
//!
//! The plugin configuration lives in a single `config.toml` file inside the
//! plugin's data folder. It holds the per-module configs (see
//! [`MechanicsConfig`]), each with its own `enabled` flag.
//!
//! The file is merged onto its typed defaults using the
//! [`config`](https://crates.io/crates/config) crate, so missing keys fall back
//! to defaults and extra keys in the user's file are preserved when re-saved.

use config::{File, FileFormat};
use pumpkin_plugin_api::Context;
use serde::{Deserialize, Serialize};
use std::cell::RefCell;
use std::fmt;
use std::fs;
use std::path::{Path, PathBuf};
use toml::Value;

pub(crate) use crate::modules::module::MechanicsConfig;

thread_local! {
    static CONFIG: RefCell<Option<PluginConfig>> = const { RefCell::new(None) };
    /// Human-readable outcome of the last config load, for the status command.
    static DIAGNOSTIC: RefCell<String> = const { RefCell::new(String::new()) };
}

/// Top-level plugin configuration, loaded from `config.toml`.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(default)]
pub(crate) struct PluginConfig {
    /// All module configs, flattened into the top level of `config.toml`.
    #[serde(flatten)]
    pub mechanics: MechanicsConfig,
}

/// A configuration load failure, kept distinct from a write failure so a bad
/// existing file is never overwritten.
#[derive(Debug)]
pub(crate) enum ConfigError {
    /// The defaults could not be serialized; this is a programming error.
    Defaults(toml::ser::Error),
    /// The existing file could not be read or merged over the defaults.
    Load(String),
    /// The merged value did not match the typed schema.
    Parse(String),
    /// The merged file could not be persisted.
    Write(std::io::Error),
}

impl fmt::Display for ConfigError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Defaults(e) => write!(f, "failed to serialize config defaults: {e}"),
            Self::Load(e) => write!(f, "failed to load config file: {e}"),
            Self::Parse(e) => write!(f, "config file does not match the schema: {e}"),
            Self::Write(e) => write!(f, "failed to write config file: {e}"),
        }
    }
}

/// Loads and provides access to the plugin configuration.
#[derive(Debug, Clone, Copy)]
pub(crate) struct ConfigManager;

impl ConfigManager {
    /// Loads `config.toml`, stores the merged result globally, and persists the
    /// merged file back to disk.
    ///
    /// Call this once in `Plugin::on_load` before registering modules. A load or
    /// parse failure is returned without touching the existing file, so the caller
    /// can abort startup instead of running with a half-reset configuration.
    pub(crate) fn load(context: &Context) -> Result<PluginConfig, ConfigError> {
        match PluginConfig::load(context) {
            Ok(config) => {
                CONFIG.with(|c| *c.borrow_mut() = Some(config.clone()));
                DIAGNOSTIC.with(|d| *d.borrow_mut() = "loaded and merged successfully".to_string());
                Ok(config)
            }
            Err(e) => {
                DIAGNOSTIC.with(|d| *d.borrow_mut() = format!("load failed: {e}"));
                Err(e)
            }
        }
    }

    /// Returns a human-readable description of the last config load outcome.
    ///
    /// Surfaced by the `/pumpkinplus status` command so a configuration failure is
    /// visible rather than looking like a normally-disabled module.
    #[must_use]
    pub(crate) fn diagnostic() -> String {
        DIAGNOSTIC.with(|d| {
            let msg = d.borrow();
            if msg.is_empty() {
                "not loaded".to_string()
            } else {
                msg.clone()
            }
        })
    }

    /// Evaluates `pick` against the module sections of the loaded config.
    ///
    /// The closure borrows the stored config directly, so this avoids cloning
    /// the whole `MechanicsConfig` when only one value is needed (e.g. a single
    /// `enabled` flag). Returns `false` if no config has been loaded yet.
    pub(crate) fn is_enabled(pick: impl FnOnce(&MechanicsConfig) -> bool) -> bool {
        CONFIG.with(|c| c.borrow().as_ref().is_some_and(|cfg| pick(&cfg.mechanics)))
    }

    /// Clones a single module config section from the loaded config.
    ///
    /// Only the selected section is cloned, unlike the old whole-config accessor
    /// which cloned every section. Falls back to `T::default()` when no config has
    /// been loaded yet.
    #[must_use]
    pub(crate) fn section<T>(pick: impl FnOnce(&MechanicsConfig) -> &T) -> T
    where
        T: Clone + Default,
    {
        CONFIG.with(|c| {
            c.borrow()
                .as_ref()
                .map_or_else(T::default, |cfg| pick(&cfg.mechanics).clone())
        })
    }
}

impl PluginConfig {
    fn load(context: &Context) -> Result<Self, ConfigError> {
        load_config_file(&PathBuf::from(context.get_data_folder()))
    }
}

/// Loads `config.toml` from `data_folder`, merges it over `T::default()`, writes
/// the merged result back atomically, and returns the typed value.
///
/// Loading is fallible and side-effect-free on failure: if the existing file
/// cannot be read, merged, or converted to `T`, the error is returned and the file
/// is left byte-for-byte unchanged. Only a fully merged, schema-valid value is
/// persisted, through a temporary file that is renamed over the original.
fn load_config_file<T>(data_folder: &Path) -> Result<T, ConfigError>
where
    T: Default + Serialize + for<'de> Deserialize<'de>,
{
    const FILE_NAME: &str = "config.toml";
    let path = data_folder.join(FILE_NAME);

    let defaults_toml = toml::to_string(&T::default()).map_err(ConfigError::Defaults)?;

    let merged = merge_config(&defaults_toml, &path)?;

    let value: T = merged
        .clone()
        .try_into()
        .map_err(|e: toml::de::Error| ConfigError::Parse(e.to_string()))?;

    let rendered = toml::to_string_pretty(&merged)
        .map_err(|e| ConfigError::Load(format!("failed to render merged config: {e}")))?;

    write_atomic(&path, rendered.as_bytes()).map_err(ConfigError::Write)?;

    Ok(value)
}

/// Merges the user's config file at `path` over `defaults_toml` and returns the
/// combined TOML value.
///
/// The file is optional (`required(false)`): when absent, the defaults alone are
/// used. Values present in the file override the defaults, while keys missing from
/// the file fall back to the defaults and keys unknown to the defaults are kept.
/// An unreadable or malformed file is an error rather than an empty table, so the
/// caller never rewrites a file it failed to understand.
fn merge_config(defaults_toml: &str, path: &Path) -> Result<Value, ConfigError> {
    let builder = config::Config::builder()
        .add_source(File::from_str(defaults_toml, FileFormat::Toml))
        .add_source(File::from(path.to_path_buf()).required(false));

    let cfg = builder
        .build()
        .map_err(|e| ConfigError::Load(format!("{}: {e}", path.display())))?;

    cfg.try_deserialize()
        .map_err(|e| ConfigError::Load(format!("{}: {e}", path.display())))
}

/// Writes `contents` to `path` by writing a sibling temporary file and renaming
/// it over the target, so a crash mid-write cannot leave a truncated config.
///
/// The temporary file lives in the same directory to keep the rename on one
/// filesystem. The parent directory is created first when missing.
fn write_atomic(path: &Path, contents: &[u8]) -> std::io::Result<()> {
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent)?;
    }

    let tmp_path = path.with_extension("toml.tmp");
    fs::write(&tmp_path, contents)?;
    fs::rename(&tmp_path, path)?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Minimal stand-in for a module config: a bool flag plus a list field.
    #[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
    #[serde(default)]
    struct TestConfig {
        enabled: bool,
        items: Vec<String>,
    }

    /// Writes `contents` to a uniquely-named temp file and returns its path.
    fn temp_file(name: &str, contents: &str) -> PathBuf {
        let dir =
            std::env::temp_dir().join(format!("pumpkinplus_cfg_{}_{name}", std::process::id()));
        fs::create_dir_all(&dir).expect("create temp dir");
        let path = dir.join("config.toml");
        fs::write(&path, contents).expect("write temp config");
        path
    }

    #[test]
    fn absent_file_yields_defaults() {
        let defaults = toml::to_string(&TestConfig::default()).unwrap();
        let missing = std::env::temp_dir().join("pumpkinplus_cfg_does_not_exist.toml");
        let merged = merge_config(&defaults, &missing).expect("merge absent file");
        let value: TestConfig = merged.try_into().expect("deserialize merged");
        assert_eq!(value, TestConfig::default());
    }

    #[test]
    fn file_overrides_defaults() {
        let defaults = toml::to_string(&TestConfig {
            enabled: false,
            items: vec!["default".into()],
        })
        .unwrap();
        let path = temp_file(
            "override",
            "enabled = true\nitems = [\"user1\", \"user2\"]\n",
        );
        let merged = merge_config(&defaults, &path).expect("merge valid file");
        let value: TestConfig = merged.try_into().expect("deserialize merged");
        assert_eq!(
            value,
            TestConfig {
                enabled: true,
                items: vec!["user1".into(), "user2".into()],
            }
        );
        let _ = fs::remove_dir_all(path.parent().unwrap());
    }

    #[test]
    fn missing_keys_fall_back_to_defaults() {
        let defaults = toml::to_string(&TestConfig {
            enabled: false,
            items: vec!["keep".into()],
        })
        .unwrap();
        let path = temp_file("partial", "enabled = true\n");
        let merged = merge_config(&defaults, &path).expect("merge partial file");
        let value: TestConfig = merged.try_into().expect("deserialize merged");
        assert!(value.enabled);
        assert_eq!(value.items, vec!["keep".to_string()]);
        let _ = fs::remove_dir_all(path.parent().unwrap());
    }

    #[test]
    fn extra_keys_are_preserved() {
        let defaults = toml::to_string(&TestConfig::default()).unwrap();
        let path = temp_file("extra", "unknown_key = 42\n");
        let merged = merge_config(&defaults, &path).expect("merge file with extra keys");
        let table = merged.as_table().expect("merged is a table");
        assert_eq!(table.get("unknown_key"), Some(&Value::Integer(42)));
        let _ = fs::remove_dir_all(path.parent().unwrap());
    }

    #[test]
    fn malformed_toml_leaves_file_unchanged() {
        let original = "enabled = true\nitems = [\"a\"\nthis is not toml\n";
        let path = temp_file("malformed", original);
        let before = fs::read(&path).expect("read original");

        let result = load_config_file::<TestConfig>(path.parent().unwrap());
        assert!(result.is_err(), "malformed file must not load");

        let after = fs::read(&path).expect("read after");
        assert_eq!(before, after, "malformed file must be byte-for-byte intact");
        let _ = fs::remove_dir_all(path.parent().unwrap());
    }

    #[test]
    fn invalid_field_type_leaves_file_unchanged() {
        let original = "enabled = \"not a bool\"\nitems = [\"keep\"]\n";
        let path = temp_file("badtype", original);
        let before = fs::read(&path).expect("read original");

        let result = load_config_file::<TestConfig>(path.parent().unwrap());
        assert!(result.is_err(), "invalid field type must not load");

        let after = fs::read(&path).expect("read after");
        assert_eq!(before, after, "file with a bad field must stay intact");
        let _ = fs::remove_dir_all(path.parent().unwrap());
    }

    #[test]
    fn missing_file_receives_complete_defaults() {
        let dir =
            std::env::temp_dir().join(format!("pumpkinplus_cfg_{}_fresh", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).expect("create dir");
        let path = dir.join("config.toml");
        assert!(!path.exists());

        let value = load_config_file::<TestConfig>(&dir).expect("load fresh defaults");
        assert_eq!(value, TestConfig::default());
        assert!(path.exists(), "defaults must be written for a missing file");

        let written = fs::read_to_string(&path).expect("read written");
        let parsed: TestConfig = toml::from_str(&written).expect("written file parses");
        assert_eq!(parsed, TestConfig::default());
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn partial_file_is_merged_and_persisted() {
        let path = temp_file("persist", "enabled = true\nunknown_key = 7\n");
        let value = load_config_file::<TestConfig>(path.parent().unwrap()).expect("load partial");
        assert!(value.enabled);
        assert_eq!(value.items, Vec::<String>::new());

        let written = fs::read_to_string(&path).expect("read written");
        let table: toml::Table = toml::from_str(&written).expect("written parses");
        assert_eq!(table.get("enabled"), Some(&Value::Boolean(true)));
        assert_eq!(
            table.get("unknown_key"),
            Some(&Value::Integer(7)),
            "unknown keys must survive the merge-and-save"
        );
        assert!(
            table.contains_key("items"),
            "defaults for missing keys must be filled in"
        );
        let _ = fs::remove_dir_all(path.parent().unwrap());
    }

    #[test]
    fn atomic_write_leaves_no_temp_file() {
        let path = temp_file("atomic", "enabled = true\n");
        load_config_file::<TestConfig>(path.parent().unwrap()).expect("load");
        let tmp = path.with_extension("toml.tmp");
        assert!(!tmp.exists(), "temp file must be renamed away");
        let _ = fs::remove_dir_all(path.parent().unwrap());
    }
}
