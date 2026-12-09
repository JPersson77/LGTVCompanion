//! Per-OS file locations. This is the only place in shared code that knows OS paths.

use std::ffi::OsString;
use std::path::PathBuf;

/// Environment variable that overrides the configuration file location on every OS
/// (for testing, and for using the CLI without root on Linux).
pub const CONFIG_ENV_VAR: &str = "LGTVC_CONFIG";

/// The configuration file to use: `$LGTVC_CONFIG` if set and not empty, otherwise
/// the OS default.
pub fn config_file() -> PathBuf {
    config_file_with_override(std::env::var_os(CONFIG_ENV_VAR))
}

fn config_file_with_override(env_override: Option<OsString>) -> PathBuf {
    match env_override {
        Some(path) if !path.is_empty() => PathBuf::from(path),
        _ => default_config_file(),
    }
}

/// Windows: `%ProgramData%\LGTV Companion\config.json`, the C++ app's file.
// Port of: Common/preferences.cpp Preferences::Preferences() (path part)
// PORT-NOTE: C++ asks SHGetFolderPath(CSIDL_COMMON_APPDATA); shared code can't call
// Win32, so the %ProgramData% environment variable (same folder) is used instead.
// C++ also creates the folder as a side effect of loading; reading doesn't need it.
#[cfg(windows)]
fn default_config_file() -> PathBuf {
    let base = std::env::var_os("ProgramData")
        .filter(|v| !v.is_empty())
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from(r"C:\ProgramData"));
    base.join("LGTV Companion").join("config.json")
}

/// macOS is not supported yet; this only keeps the code compiling there.
#[cfg(target_os = "macos")]
fn default_config_file() -> PathBuf {
    PathBuf::from("/Library/Application Support/LGTV Companion/config.json")
}

/// Linux (and other Unix): the system service's state directory.
#[cfg(not(any(windows, target_os = "macos")))]
fn default_config_file() -> PathBuf {
    PathBuf::from("/var/lib/lgtvc/config.json")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn override_wins_when_not_empty() {
        assert_eq!(
            config_file_with_override(Some(OsString::from("/tmp/x.json"))),
            PathBuf::from("/tmp/x.json")
        );
        assert_eq!(
            config_file_with_override(Some(OsString::new())),
            default_config_file()
        );
        assert_eq!(config_file_with_override(None), default_config_file());
    }

    #[test]
    fn default_ends_with_config_json() {
        assert!(default_config_file().ends_with("config.json"));
    }
}
