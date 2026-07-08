use reagent_rs::McpServerType;
use serde::{Deserialize, Serialize};
use std::path::PathBuf;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AppConfig {
    pub llm: LlmConfig,
    pub crawlberg: CrawlbergConfig,
    pub ui: UiConfig,
}

impl Default for AppConfig {
    fn default() -> Self {
        Self {
            llm: LlmConfig {
                provider: "openai".to_string(),
                base_url: "https://hivecore.famnit.upr.si/v1".to_string(),
                api_key: String::new(),
                model: "DeepSeek-V4-Flash".to_string(),
                sampling: SamplingConfig::default(),
            },
            crawlberg: CrawlbergConfig {
                enabled: default_crawlberg_enabled(),
                command: default_crawlberg_command(),
            },
            ui: UiConfig {
                theme: "default".to_string(),
                scroll_step: default_scroll_step(),
            },
        }
    }
}

impl AppConfig {
    pub fn config_path() -> PathBuf {
        let base = dirs::config_dir().unwrap_or_else(|| PathBuf::from("."));
        base.join("reagent-auto-research").join("config.toml")
    }

    pub fn load() -> Self {
        let path = Self::config_path();
        if let Ok(content) = std::fs::read_to_string(&path) {
            let mut config: AppConfig = toml::from_str(&content).unwrap_or_default();
            config.normalize();
            config
        } else {
            let config = AppConfig::default();
            let _ = config.save();
            config
        }
    }

    pub fn save(&self) -> Result<(), String> {
        let path = Self::config_path();
        if let Some(parent) = path.parent() {
            std::fs::create_dir_all(parent)
                .map_err(|e| format!("Failed to create config directory: {e}"))?;
        }
        let content =
            toml::to_string_pretty(self).map_err(|e| format!("Failed to serialize config: {e}"))?;
        std::fs::write(&path, content).map_err(|e| format!("Failed to write config file: {e}"))?;
        Ok(())
    }

    fn normalize(&mut self) {
        if self.crawlberg.command == legacy_crawlberg_command() {
            self.crawlberg.command = default_crawlberg_command();
            let _ = self.save();
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct LlmConfig {
    #[serde(default)]
    pub provider: String,
    #[serde(default)]
    pub base_url: String,
    #[serde(default)]
    pub api_key: String,
    #[serde(default)]
    pub model: String,
    #[serde(default)]
    pub sampling: SamplingConfig,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SamplingConfig {
    pub temperature: f64,
    pub top_p: f64,
    pub max_tokens: u32,
    pub num_ctx: u32,
}

impl Default for SamplingConfig {
    fn default() -> Self {
        Self {
            temperature: 0.7,
            top_p: 0.9,
            max_tokens: 4096,
            num_ctx: 8192,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CrawlbergConfig {
    #[serde(default = "default_crawlberg_enabled")]
    pub enabled: bool,
    #[serde(default = "default_crawlberg_command")]
    pub command: String,
}

fn default_crawlberg_enabled() -> bool {
    true
}
fn default_crawlberg_command() -> String {
    format!("{}/scripts/crawlberg_mcp_stdio", env!("CARGO_MANIFEST_DIR"))
}

fn legacy_crawlberg_command() -> String {
    "docker run --rm ghcr.io/xberg-io/crawlberg:1.0.3 mcp".to_string()
}

impl CrawlbergConfig {
    pub fn mcp_server(&self) -> Option<McpServerType> {
        if self.enabled {
            Some(McpServerType::Stdio(self.command.clone()))
        } else {
            None
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct UiConfig {
    pub theme: String,
    /// Number of lines to scroll per arrow key press (default: 3).
    /// Higher values = faster scrolling (more sensitive).
    /// Lower values = slower scrolling (less sensitive).
    #[serde(default = "default_scroll_step")]
    pub scroll_step: usize,
}

const fn default_scroll_step() -> usize {
    6
}
