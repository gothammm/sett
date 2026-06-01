use serde::{Deserialize, Serialize};
use std::path::PathBuf;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Config {
    #[serde(default = "default_model")]
    pub model: LLMConfig,
    #[serde(default)]
    pub mcp_servers: Vec<MCPServerConfig>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct LLMConfig {
    #[serde(default = "default_provider")]
    pub provider: String,
    #[serde(default = "default_model_name")]
    pub model: String,
    #[serde(default)]
    pub api_key: Option<String>,
    #[serde(default)]
    pub base_url: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct MCPServerConfig {
    pub name: String,
    pub command: String,
    #[serde(default)]
    pub args: Vec<String>,
}

fn default_provider() -> String {
    "openrouter".into()
}

fn default_model_name() -> String {
    "openai/gpt-4o-mini".into()
}

fn default_model() -> LLMConfig {
    LLMConfig {
        provider: default_provider(),
        model: default_model_name(),
        api_key: None,
        base_url: None,
    }
}

impl Default for Config {
    fn default() -> Self {
        Self {
            model: LLMConfig {
                provider: default_provider(),
                model: default_model_name(),
                api_key: None,
                base_url: None,
            },
            mcp_servers: Vec::new(),
        }
    }
}

impl Config {
    pub fn load() -> Self {
        let config_paths = vec![
            PathBuf::from(".sett.yaml"),
            PathBuf::from("sett.yaml"),
            dirs::config_dir()
                .map(|p| p.join("sett").join("config.yaml"))
                .unwrap_or_default(),
            dirs::home_dir()
                .map(|p| p.join(".sett.yaml"))
                .unwrap_or_default(),
        ];

        for path in &config_paths {
            if path.exists() {
                match std::fs::read_to_string(path) {
                    Ok(content) => {
                        match serde_yaml::from_str::<Config>(&content) {
                            Ok(config) => return config,
                            Err(e) => {
                                eprintln!("Warning: Failed to parse config {:?}: {}", path, e);
                            }
                        }
                    }
                    Err(e) => {
                        eprintln!("Warning: Failed to read config {:?}: {}", path, e);
                    }
                }
            }
        }

        let default_config = Config::default();
        if let Some(config_dir) = dirs::config_dir().map(|p| p.join("sett")) {
            if !config_dir.exists() {
                let _ = std::fs::create_dir_all(&config_dir);
                let config_path = config_dir.join("config.yaml");
                if let Ok(content) = serde_yaml::to_string(&default_config) {
                    let _ = std::fs::write(&config_path, content);
                }
            }
        }

        default_config
    }

    pub fn api_key(&self) -> Option<String> {
        if let Some(key) = &self.model.api_key {
            if !key.is_empty() {
                return Some(key.clone());
            }
        }

        match self.model.provider.as_str() {
            "openrouter" => std::env::var("OPENROUTER_API_KEY").ok(),
            _ => std::env::var("OPENAI_API_KEY").ok(),
        }
    }
}
