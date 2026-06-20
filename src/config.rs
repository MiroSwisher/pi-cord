use serde::Deserialize;
use std::env;
use std::fs;
use std::path::{Path, PathBuf};

#[derive(Clone, Debug, Deserialize)]
pub struct Config {
    #[serde(default)]
    pub discord: DiscordConfig,

    #[serde(default)]
    pub approval: ApprovalConfig,

    #[serde(default)]
    pub pi: PiConfig,
}

#[derive(Clone, Debug, Deserialize)]
pub struct DiscordConfig {
    #[serde(default = "default_token_env")]
    pub token_env: String,

    #[serde(default)]
    pub owner_id: u64,

    #[serde(default)]
    pub trusted_users: Vec<u64>,

    #[serde(default = "default_true")]
    pub allow_dm_commands: bool,

    #[serde(default = "default_true")]
    pub allow_server_mentions: bool,
}

#[derive(Clone, Debug, Default, Deserialize)]
pub struct ApprovalConfig {
    #[serde(default)]
    pub enabled: bool,
}

#[derive(Clone, Debug, Deserialize)]
pub struct PiConfig {
    #[serde(default = "default_pi_bin")]
    pub bin: String,

    #[serde(default = "default_working_dir")]
    pub working_dir: PathBuf,

    #[serde(default = "default_session_prefix")]
    pub session_prefix: String,

    #[serde(default)]
    pub extra_args: Vec<String>,

    #[serde(default)]
    pub context: String,

    /// Seconds to wait for a pi run before killing it. 0 disables the timeout.
    #[serde(default = "default_timeout_secs")]
    pub timeout_secs: u64,

    /// Maximum number of pi processes allowed to run at once.
    #[serde(default = "default_max_concurrent")]
    pub max_concurrent: usize,
}

impl Config {
    pub fn load_from_env_or_args() -> Result<Self, String> {
        let path = env::args()
            .nth(1)
            .map(PathBuf::from)
            .or_else(|| env::var("PI_CORD_CONFIG").ok().map(PathBuf::from))
            .unwrap_or_else(|| PathBuf::from("config.toml"));

        Self::from_file(path)
    }

    pub fn from_file(path: impl AsRef<Path>) -> Result<Self, String> {
        let path = path.as_ref();
        let contents = fs::read_to_string(path)
            .map_err(|error| format!("Failed to read config `{}`: {}", path.display(), error))?;

        let config: Config = toml::from_str(&contents)
            .map_err(|error| format!("Failed to parse config `{}`: {}", path.display(), error))?;

        config.validate()?;

        Ok(config)
    }

    /// Reads the Discord token from the configured environment variable.
    ///
    /// The token is deliberately not stored on `Config` so it never lives in
    /// the long-lived struct the event handler carries, and can never be
    /// leaked through `Debug` or accidental logging.
    pub fn read_token(&self) -> Result<String, String> {
        env::var(&self.discord.token_env).map_err(|_| {
            format!(
                "Expected Discord token env var `{}` to be set",
                self.discord.token_env
            )
        })
    }

    pub fn is_owner(&self, user_id: u64) -> bool {
        user_id == self.discord.owner_id
    }

    pub fn is_trusted(&self, user_id: u64) -> bool {
        self.is_owner(user_id) || self.discord.trusted_users.contains(&user_id)
    }

    fn validate(&self) -> Result<(), String> {
        if self.discord.owner_id == 0 {
            return Err("Config must set [discord].owner_id".to_string());
        }

        if self.pi.session_prefix.trim().is_empty() {
            return Err("Config [pi].session_prefix cannot be empty".to_string());
        }

        if self.pi.max_concurrent == 0 {
            return Err("Config [pi].max_concurrent must be at least 1".to_string());
        }

        Ok(())
    }
}

impl Default for DiscordConfig {
    fn default() -> Self {
        Self {
            token_env: default_token_env(),
            owner_id: 0,
            trusted_users: Vec::new(),
            allow_dm_commands: true,
            allow_server_mentions: true,
        }
    }
}

impl Default for PiConfig {
    fn default() -> Self {
        Self {
            bin: default_pi_bin(),
            working_dir: default_working_dir(),
            session_prefix: default_session_prefix(),
            extra_args: Vec::new(),
            context: String::new(),
            timeout_secs: default_timeout_secs(),
            max_concurrent: default_max_concurrent(),
        }
    }
}

fn default_token_env() -> String {
    "DISCORD_TOKEN".to_string()
}

fn default_pi_bin() -> String {
    "pi".to_string()
}

fn default_working_dir() -> PathBuf {
    PathBuf::from(".")
}

fn default_session_prefix() -> String {
    "pi-cord".to_string()
}

fn default_timeout_secs() -> u64 {
    300
}

fn default_max_concurrent() -> usize {
    2
}

fn default_true() -> bool {
    true
}

#[cfg(test)]
mod tests {
    use super::*;

    fn parse(toml_str: &str) -> Config {
        toml::from_str(toml_str).expect("config should parse")
    }

    #[test]
    fn fills_pi_defaults() {
        let config = parse("[discord]\nowner_id = 5\n");
        assert_eq!(config.pi.bin, "pi");
        assert_eq!(config.pi.session_prefix, "pi-cord");
        assert_eq!(config.pi.timeout_secs, 300);
        assert_eq!(config.pi.max_concurrent, 2);
        assert!(config.discord.allow_dm_commands);
        assert!(config.discord.allow_server_mentions);
    }

    #[test]
    fn is_trusted_includes_owner_and_trusted_list() {
        let config = parse("[discord]\nowner_id = 5\ntrusted_users = [7, 9]\n");
        assert!(config.is_owner(5));
        assert!(!config.is_owner(7));
        assert!(config.is_trusted(5));
        assert!(config.is_trusted(7));
        assert!(!config.is_trusted(8));
    }

    #[test]
    fn validate_rejects_missing_owner() {
        let config = parse("[discord]\nowner_id = 0\n");
        assert!(config.validate().is_err());
    }

    #[test]
    fn validate_rejects_empty_session_prefix() {
        let config = parse("[discord]\nowner_id = 5\n\n[pi]\nsession_prefix = \"  \"\n");
        assert!(config.validate().is_err());
    }

    #[test]
    fn validate_rejects_zero_max_concurrent() {
        let config = parse("[discord]\nowner_id = 5\n\n[pi]\nmax_concurrent = 0\n");
        assert!(config.validate().is_err());
    }

    #[test]
    fn validate_accepts_well_formed_config() {
        let config = parse("[discord]\nowner_id = 5\n");
        assert!(config.validate().is_ok());
    }
}
