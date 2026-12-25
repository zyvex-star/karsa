use anyhow::Result;
use serde::{Deserialize, Serialize};
use std::{collections::BTreeMap, fs, path::PathBuf};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ProviderKind {
    Mock,
    OpenAi,
    Anthropic,
}

pub struct ProviderPreset {
    pub id: &'static str,
    pub name: &'static str,
    pub kind: ProviderKind,
    pub base_url: &'static str,
    pub model: &'static str,
    pub models: &'static [&'static str],
    pub env_key: &'static str,
}

macro_rules! p {
    ($id:literal, $name:literal, $kind:ident, $url:literal, $model:literal, [$($m:literal),* $(,)?], $env:literal) => {
        ProviderPreset { id: $id, name: $name, kind: ProviderKind::$kind, base_url: $url, model: $model, models: &[$($m),*], env_key: $env }
    };
}

pub const PROVIDERS: &[ProviderPreset] = &[
    p!("mock", "Mock (offline)", Mock, "", "mock-1", ["mock-1"], ""),
    p!(
        "openai",
        "OpenAI",
        OpenAi,
        "https://api.openai.com/v1",
        "gpt-4.1-mini",
        ["gpt-4.1-mini", "gpt-4.1", "gpt-4o-mini"],
        "OPENAI_API_KEY"
    ),
    p!(
        "anthropic",
        "Anthropic Claude",
        Anthropic,
        "https://api.anthropic.com/v1",
        "claude-sonnet-5-6",
        ["claude-sonnet-5-6", "claude-opus-5-6", "claude-haiku-5-5"],
        "ANTHROPIC_API_KEY"
    ),
    p!(
        "gemini",
        "Google Gemini",
        OpenAi,
        "https://generativelanguage.googleapis.com/v1beta/openai",
        "gemini-2.5-flash",
        ["gemini-2.5-flash", "gemini-2.5-pro"],
        "GEMINI_API_KEY"
    ),
    p!(
        "openrouter",
        "OpenRouter",
        OpenAi,
        "https://openrouter.ai/api/v1",
        "openai/gpt-4o-mini",
        ["openai/gpt-4o-mini", "deepseek/deepseek-chat"],
        "OPENROUTER_API_KEY"
    ),
    p!(
        "deepseek",
        "DeepSeek",
        OpenAi,
        "https://api.deepseek.com/v1",
        "deepseek-chat",
        ["deepseek-chat", "deepseek-reasoner"],
        "DEEPSEEK_API_KEY"
    ),
    p!(
        "groq",
        "Groq",
        OpenAi,
        "https://api.groq.com/openai/v1",
        "llama-3.3-70b-versatile",
        ["llama-3.3-70b-versatile", "llama-3.1-8b-instant"],
        "GROQ_API_KEY"
    ),
    p!(
        "nvidia",
        "NVIDIA NIM",
        OpenAi,
        "https://integrate.api.nvidia.com/v1",
        "meta/llama-3.3-70b-instruct",
        [
            "meta/llama-3.3-70b-instruct",
            "deepseek-ai/deepseek-r1",
            "meta/llama-3.1-8b-instruct"
        ],
        "NVIDIA_API_KEY"
    ),
    p!(
        "xai",
        "xAI (Grok)",
        OpenAi,
        "https://api.x.ai/v1",
        "grok-4",
        ["grok-4", "grok-3-mini"],
        "XAI_API_KEY"
    ),
    p!(
        "mistral",
        "Mistral AI",
        OpenAi,
        "https://api.mistral.ai/v1",
        "mistral-large-latest",
        ["mistral-large-latest", "codestral-latest", "ministral-8b-latest"],
        "MISTRAL_API_KEY"
    ),
    p!(
        "moonshot",
        "Moonshot Kimi (global)",
        OpenAi,
        "https://api.moonshot.ai/v1",
        "kimi-latest",
        ["kimi-latest", "moonshot-v1-128k"],
        "MOONSHOT_API_KEY"
    ),
    p!(
        "moonshot-cn",
        "Moonshot Kimi (China)",
        OpenAi,
        "https://api.moonshot.cn/v1",
        "kimi-latest",
        ["kimi-latest", "moonshot-v1-128k"],
        "MOONSHOT_API_KEY"
    ),
    p!(
        "qwen",
        "Alibaba Qwen / DashScope",
        OpenAi,
        "https://dashscope.aliyuncs.com/compatible-mode/v1",
        "qwen-plus",
        ["qwen-plus", "qwen-max", "qwen-coder-plus"],
        "DASHSCOPE_API_KEY"
    ),
    p!(
        "zai",
        "Z.ai GLM (internasional)",
        OpenAi,
        "https://api.z.ai/api/paas/v4",
        "glm-4.6",
        ["glm-4.6", "glm-4.5-air"],
        "ZAI_API_KEY"
    ),
    p!(
        "glm-cn",
        "Zhipu GLM (China)",
        OpenAi,
        "https://open.bigmodel.cn/api/paas/v4",
        "glm-4-plus",
        ["glm-4-plus", "glm-4-air"],
        "ZHIPUAI_API_KEY"
    ),
    p!(
        "together",
        "Together AI",
        OpenAi,
        "https://api.together.xyz/v1",
        "deepseek-ai/DeepSeek-V3",
        ["deepseek-ai/DeepSeek-V3", "meta-llama/Llama-3.3-70B-Instruct-Turbo"],
        "TOGETHER_API_KEY"
    ),
    p!(
        "fireworks",
        "Fireworks AI",
        OpenAi,
        "https://api.fireworks.ai/inference/v1",
        "accounts/fireworks/models/deepseek-v3",
        ["accounts/fireworks/models/deepseek-v3"],
        "FIREWORKS_API_KEY"
    ),
    p!(
        "cerebras",
        "Cerebras",
        OpenAi,
        "https://api.cerebras.ai/v1",
        "llama-3.3-70b",
        ["llama-3.3-70b"],
        "CEREBRAS_API_KEY"
    ),
    p!(
        "perplexity",
        "Perplexity",
        OpenAi,
        "https://api.perplexity.ai",
        "sonar-pro",
        ["sonar-pro", "sonar"],
        "PERPLEXITY_API_KEY"
    ),
    p!(
        "cohere",
        "Cohere",
        OpenAi,
        "https://api.cohere.ai/compatibility/v1",
        "command-a-03-2025",
        ["command-a-03-2025", "command-r-plus"],
        "COHERE_API_KEY"
    ),
    p!(
        "huggingface",
        "Hugging Face Inference",
        OpenAi,
        "https://router.huggingface.co/v1",
        "Qwen/Qwen2.5-Coder-32B-Instruct",
        ["Qwen/Qwen2.5-Coder-32B-Instruct", "deepseek-ai/DeepSeek-R1"],
        "HF_TOKEN"
    ),
    p!(
        "nebius",
        "Nebius Token Factory",
        OpenAi,
        "https://api.studio.nebius.com/v1",
        "deepseek-ai/DeepSeek-V3",
        ["deepseek-ai/DeepSeek-V3"],
        "NEBIUS_API_KEY"
    ),
    p!(
        "siliconflow",
        "SiliconFlow",
        OpenAi,
        "https://api.siliconflow.cn/v1",
        "deepseek-ai/DeepSeek-V3",
        ["deepseek-ai/DeepSeek-V3"],
        "SILICONFLOW_API_KEY"
    ),
    p!(
        "sambanova",
        "SambaNova Cloud",
        OpenAi,
        "https://api.sambanova.ai/v1",
        "Meta-Llama-3.3-70B-Instruct",
        ["Meta-Llama-3.3-70B-Instruct"],
        "SAMBANOVA_API_KEY"
    ),
    p!(
        "novita",
        "Novita AI",
        OpenAi,
        "https://api.novita.ai/v3/openai",
        "deepseek/deepseek-v3",
        ["deepseek/deepseek-v3"],
        "NOVITA_API_KEY"
    ),
    p!(
        "minimax",
        "MiniMax",
        OpenAi,
        "https://api.minimaxi.chat/v1",
        "MiniMax-Text-01",
        ["MiniMax-Text-01"],
        "MINIMAX_API_KEY"
    ),
    p!(
        "deepinfra",
        "DeepInfra",
        OpenAi,
        "https://api.deepinfra.com/v1/openai",
        "deepseek-ai/DeepSeek-V3",
        ["deepseek-ai/DeepSeek-V3"],
        "DEEPINFRA_API_KEY"
    ),
    p!(
        "vercel",
        "Vercel AI Gateway",
        OpenAi,
        "https://ai-gateway.vercel.sh/v1",
        "anthropic/claude-sonnet-4-6",
        ["anthropic/claude-sonnet-4-6"],
        "AI_GATEWAY_API_KEY"
    ),
    p!(
        "venice",
        "Venice AI",
        OpenAi,
        "https://api.venice.ai/api/v1",
        "zai-org-glm-5",
        ["zai-org-glm-5"],
        "VENICE_API_KEY"
    ),
    p!(
        "ollama",
        "Ollama (lokal)",
        OpenAi,
        "http://localhost:11434/v1",
        "qwen2.5-coder",
        ["qwen2.5-coder", "llama3.2"],
        ""
    ),
    p!(
        "ollama-cloud",
        "Ollama Cloud",
        OpenAi,
        "https://ollama.com/v1",
        "gpt-oss:120b",
        ["gpt-oss:120b"],
        "OLLAMA_API_KEY"
    ),
    p!(
        "lmstudio",
        "LM Studio (lokal)",
        OpenAi,
        "http://localhost:1234/v1",
        "local-model",
        ["local-model"],
        ""
    ),
    p!(
        "vllm",
        "vLLM (server lokal/custom)",
        OpenAi,
        "http://localhost:8000/v1",
        "local-model",
        ["local-model"],
        ""
    ),
    p!(
        "llamacpp",
        "llama.cpp server",
        OpenAi,
        "http://localhost:8080/v1",
        "local-model",
        ["local-model"],
        ""
    ),
    p!(
        "custom",
        "Custom OpenAI-compatible",
        OpenAi,
        "",
        "",
        [],
        "CUSTOM_API_KEY"
    ),
];

pub fn preset(id: &str) -> Option<&'static ProviderPreset> {
    PROVIDERS.iter().find(|p| p.id == id)
}

pub fn provider_group(id: &str) -> (usize, &'static str) {
    match id {
        "openai" | "anthropic" | "gemini" | "deepseek" | "mistral" | "xai" | "cohere" | "perplexity" => (1, "Utama"),
        "moonshot" | "moonshot-cn" | "qwen" | "zai" | "glm-cn" | "minimax" => (3, "Asia"),
        "ollama" | "ollama-cloud" | "lmstudio" | "vllm" | "llamacpp" => (4, "Lokal"),
        "mock" | "custom" => (5, "Lainnya"),
        _ => (2, "Router & cloud"),
    }
}

fn extra_env_keys(id: &str) -> &'static [&'static str] {
    match id {
        "gemini" => &["GOOGLE_API_KEY"],
        "huggingface" => &["HF_API_TOKEN", "HUGGINGFACE_HUB_TOKEN"],
        "zai" | "glm-cn" => &["ZHIPU_API_KEY"],
        "qwen" => &["QWEN_API_KEY"],
        "ollama" => &["OLLAMA_API_KEY"],
        "nvidia" => &["NIM_API_KEY"],
        _ => &[],
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CustomTheme {
    pub name: String,
    pub accent: String,
    pub second: String,
    pub bg: String,
    pub panel: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PresetData {
    pub provider: String,
    pub model: String,
    pub base_url: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct Config {
    pub provider: String,
    pub model: String,
    pub base_url: Option<String>,
    pub temperature: Option<f32>,
    pub max_tool_turns: usize,
    pub theme: usize,
    pub use_custom_theme: bool,
    pub custom_theme: Option<CustomTheme>,
    pub auto_edit: bool,
    pub notify: bool,
    pub bubble: String,
    pub user_label: String,
    pub ai_label: String,
    pub update_repo: Option<String>,
    pub allow_rules: Vec<String>,
    pub deny_rules: Vec<String>,
    pub presets: std::collections::BTreeMap<String, PresetData>,
}

impl Default for Config {
    fn default() -> Self {
        Self {
            provider: "mock".into(),
            model: "mock-1".into(),
            base_url: None,
            temperature: None,
            max_tool_turns: 24,
            theme: 0,
            use_custom_theme: false,
            custom_theme: None,
            auto_edit: false,
            notify: false,
            bubble: "rounded-classic".into(),
            user_label: "kamu".into(),
            ai_label: "karsa".into(),
            update_repo: None,
            allow_rules: Vec::new(),
            deny_rules: Vec::new(),
            presets: std::collections::BTreeMap::new(),
        }
    }
}

pub fn home() -> PathBuf {
    if let Some(p) = std::env::var_os("KARSA_HOME") {
        return PathBuf::from(p);
    }
    dirs::home_dir().unwrap_or_else(|| PathBuf::from(".")).join(".karsa")
}

impl Config {
    pub fn load() -> Result<Self> {
        fs::create_dir_all(home())?;
        let path = home().join("config.toml");
        let mut cfg = if path.exists() {
            toml::from_str::<Self>(&fs::read_to_string(path)?)?
        } else {
            Self::default()
        };
        if let Ok(model) = std::env::var("KARSA_MODEL") {
            if !model.trim().is_empty() {
                cfg.model = model;
            }
        }
        if let Ok(url) = std::env::var("KARSA_BASE_URL") {
            if !url.trim().is_empty() {
                cfg.base_url = Some(url);
            }
        }
        Ok(cfg)
    }

    pub fn save(&self) -> Result<()> {
        fs::create_dir_all(home())?;
        fs::write(home().join("config.toml"), toml::to_string_pretty(self)?)?;
        Ok(())
    }

    pub fn effective_base_url(&self) -> String {
        self.base_url
            .clone()
            .unwrap_or_else(|| preset(&self.provider).map(|p| p.base_url).unwrap_or("").to_string())
    }

    pub fn api_key(&self) -> Option<String> {
        if let Ok(k) = std::env::var("KARSA_API_KEY") {
            if !k.trim().is_empty() {
                return Some(k);
            }
        }
        let p = preset(&self.provider);
        if let Some(p) = p {
            for name in std::iter::once(&p.env_key)
                .chain(extra_env_keys(p.id).iter())
                .filter(|k| !k.is_empty())
            {
                if let Ok(k) = std::env::var(name) {
                    if !k.trim().is_empty() {
                        return Some(k);
                    }
                }
            }
        }
        self.api_key_for_preset(&self.provider)
    }

    pub fn api_key_for(&self, p: &ProviderPreset) -> Option<String> {
        if !p.env_key.is_empty() {
            if let Ok(k) = std::env::var(p.env_key) {
                if !k.trim().is_empty() {
                    return Some(k);
                }
            }
        }
        for name in extra_env_keys(p.id) {
            if let Ok(k) = std::env::var(name) {
                if !k.trim().is_empty() {
                    return Some(k);
                }
            }
        }
        self.api_key_for_preset(p.id)
    }

    fn api_key_for_preset(&self, id: &str) -> Option<String> {
        auth_load().get(id).cloned()
    }
}

fn auth_path() -> PathBuf {
    home().join("auth.json")
}

fn auth_load() -> BTreeMap<String, String> {
    fs::read_to_string(auth_path())
        .ok()
        .and_then(|s| serde_json::from_str(&s).ok())
        .unwrap_or_default()
}

pub fn saved_key_providers() -> Vec<String> {
    auth_load().into_keys().collect()
}

pub fn save_key(provider: &str, key: &str) -> Result<()> {
    fs::create_dir_all(home())?;
    let mut all = auth_load();
    all.insert(provider.to_string(), key.trim().to_string());
    fs::write(auth_path(), serde_json::to_string_pretty(&all)?)?;
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        fs::set_permissions(auth_path(), fs::Permissions::from_mode(0o600))?;
    }
    Ok(())
}

pub fn remove_key(provider: &str) -> Result<bool> {
    let mut all = auth_load();
    let removed = all.remove(provider).is_some();
    fs::write(auth_path(), serde_json::to_string_pretty(&all)?)?;
    Ok(removed)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn providers_have_unique_ids_and_urls() {
        assert!(PROVIDERS.len() >= 35);
        for (i, p) in PROVIDERS.iter().enumerate() {
            assert!(!PROVIDERS[..i].iter().any(|x| x.id == p.id));
            if !matches!(p.id, "mock" | "custom") {
                assert!(p.base_url.starts_with("http"));
            }
        }
    }
}

#[cfg(test)]
mod extra_tests {
    use super::*;
    #[test]
    fn alternate_environment_keys_are_mapped() {
        assert_eq!(extra_env_keys("gemini"), &["GOOGLE_API_KEY"]);
        assert_eq!(extra_env_keys("nvidia"), &["NIM_API_KEY"]);
        assert!(extra_env_keys("huggingface").contains(&"HUGGINGFACE_HUB_TOKEN"));
        assert_eq!(
            PROVIDERS.iter().filter(|p| p.kind == ProviderKind::Anthropic).count(),
            1
        );
        assert!(PROVIDERS.iter().any(|p| p.id == "custom" && p.base_url.is_empty()));
    }
}

#[cfg(test)]
pub struct TestEnv {
    previous: Option<std::ffi::OsString>,
    _guard: std::sync::MutexGuard<'static, ()>,
}

#[cfg(test)]
pub static ENV_LOCK: std::sync::Mutex<()> = std::sync::Mutex::new(());

#[cfg(test)]
impl TestEnv {
    pub fn new(home: std::path::PathBuf) -> Self {
        let guard = ENV_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let previous = std::env::var_os("KARSA_HOME");
        std::env::set_var("KARSA_HOME", home);
        Self {
            previous,
            _guard: guard,
        }
    }
}

#[cfg(test)]
impl Drop for TestEnv {
    fn drop(&mut self) {
        if let Some(v) = &self.previous {
            std::env::set_var("KARSA_HOME", v);
        } else {
            std::env::remove_var("KARSA_HOME");
        }
    }
}
