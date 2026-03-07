use serde::{Deserialize, Serialize};
use std::fs;
use std::path::Path;

#[derive(Debug, thiserror::Error)]
pub enum ConfigError {
    #[error("failed to read config file: {path}")]
    Read {
        path: String,
        #[source]
        source: std::io::Error,
    },
    #[error("failed to parse config JSON: {path}")]
    Parse {
        path: String,
        #[source]
        source: serde_json::Error,
    },
    #[error("invalid scan_timeout_ms={scan_timeout_ms}; expected 100..=120000")]
    InvalidScanTimeout { scan_timeout_ms: u64 },
    #[error("invalid max_parallel_scans={max_parallel_scans}; expected 1..=64")]
    InvalidParallelism { max_parallel_scans: usize },
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct RewriteConfig {
    pub stable_mode: bool,
    pub scan_timeout_ms: u64,
    pub max_parallel_scans: usize,
}

impl Default for RewriteConfig {
    fn default() -> Self {
        Self {
            stable_mode: true,
            scan_timeout_ms: 15_000,
            max_parallel_scans: 4,
        }
    }
}

impl RewriteConfig {
    pub fn validate(&self) -> Result<(), ConfigError> {
        if !(100..=120_000).contains(&self.scan_timeout_ms) {
            return Err(ConfigError::InvalidScanTimeout {
                scan_timeout_ms: self.scan_timeout_ms,
            });
        }

        if !(1..=64).contains(&self.max_parallel_scans) {
            return Err(ConfigError::InvalidParallelism {
                max_parallel_scans: self.max_parallel_scans,
            });
        }

        Ok(())
    }
}

pub fn load_config_or_default(path: &Path) -> Result<RewriteConfig, ConfigError> {
    if !path.exists() {
        return Ok(RewriteConfig::default());
    }

    let raw = fs::read_to_string(path).map_err(|source| ConfigError::Read {
        path: path.display().to_string(),
        source,
    })?;

    let parsed: RewriteConfig =
        serde_json::from_str(&raw).map_err(|source| ConfigError::Parse {
            path: path.display().to_string(),
            source,
        })?;

    parsed.validate()?;
    Ok(parsed)
}

#[cfg(test)]
mod tests {
    use super::{load_config_or_default, ConfigError, RewriteConfig};
    use std::fs;
    use std::time::{SystemTime, UNIX_EPOCH};

    #[test]
    fn default_config_is_valid() {
        let cfg = RewriteConfig::default();
        assert!(cfg.validate().is_ok());
    }

    #[test]
    fn validation_rejects_invalid_parallelism() {
        let cfg = RewriteConfig {
            max_parallel_scans: 0,
            ..RewriteConfig::default()
        };
        assert!(matches!(
            cfg.validate(),
            Err(ConfigError::InvalidParallelism { .. })
        ));
    }

    #[test]
    fn load_returns_default_when_missing() {
        let unique = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .expect("system time before epoch")
            .as_nanos();
        let path = std::env::temp_dir().join(format!("rv_missing_config_{unique}.json"));

        let cfg = load_config_or_default(&path).expect("load default config");
        assert!(cfg.stable_mode);
    }

    #[test]
    fn load_parses_valid_json() {
        let unique = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .expect("system time before epoch")
            .as_nanos();
        let path = std::env::temp_dir().join(format!("rv_config_{unique}.json"));
        fs::write(
            &path,
            r#"{"stable_mode":true,"scan_timeout_ms":1200,"max_parallel_scans":2}"#,
        )
        .expect("write config file");

        let cfg = load_config_or_default(&path).expect("parse config");
        assert_eq!(cfg.scan_timeout_ms, 1200);
        assert_eq!(cfg.max_parallel_scans, 2);

        fs::remove_file(&path).expect("remove config file");
    }
}
