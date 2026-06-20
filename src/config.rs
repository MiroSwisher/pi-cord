use serde::Deserialize;
use std::env;
use std::fs;
use std::path::{Path, PathBuf};

#[derive(Clone, Debug, Deserialize)]
pub struct Config {
    #[serde(skip)]
    pub discord_token: String,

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

        let mut config: Config = toml::from_str(&contents)
            .map_err(|error| format!("Failed to parse config `{}`: {}", path.display(), error))?;

        config.validate()?;

        config.discord_token = env::var(&config.discord.token_env).map_err(|_| {
            format!(
                "Expected Discord token env var `{}` to be set",
                config.discord.token_env
            )
        })?;

        Ok(config)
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

fn default_true() -> bool {
    true
}
