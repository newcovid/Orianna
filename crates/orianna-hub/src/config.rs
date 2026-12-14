use std::path::PathBuf;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum RegistrationMode {
    Invite,
    Open,
    Closed,
}

#[derive(Debug, Clone)]
pub struct HubConfig {
    pub host: String,
    pub port: u16,
    pub data_dir: PathBuf,
    pub web_dir: PathBuf,
    pub registration_mode: RegistrationMode,
    pub public_base_url: String,
    pub cookie_secure: bool,
    pub trust_proxy: bool,
    pub max_users: u64,
    pub squad_debounce_secs: i64,
}

impl HubConfig {
    pub fn from_env() -> Self {
        let host = std::env::var("ORIANNA_HOST").unwrap_or_else(|_| "0.0.0.0".to_string());
        let port = std::env::var("ORIANNA_PORT")
            .ok()
            .and_then(|v| v.parse::<u16>().ok())
            .unwrap_or(3850);
        let data_dir = PathBuf::from(
            std::env::var("ORIANNA_DATA_DIR").unwrap_or_else(|_| "./data".to_string()),
        );
        let web_dir = PathBuf::from(
            std::env::var("ORIANNA_WEB_DIR").unwrap_or_else(|_| "./dist".to_string()),
        );
        let registration_mode = match std::env::var("ORIANNA_REGISTRATION_MODE")
            .unwrap_or_else(|_| "invite".to_string())
            .to_lowercase()
            .as_str()
        {
            "open" => RegistrationMode::Open,
            "closed" => RegistrationMode::Closed,
            _ => RegistrationMode::Invite,
        };
        let public_base_url = std::env::var("ORIANNA_PUBLIC_BASE_URL")
            .unwrap_or_else(|_| format!("http://127.0.0.1:{}", port))
            .trim_end_matches('/')
            .to_string();
        let cookie_secure = match std::env::var("ORIANNA_COOKIE_SECURE")
            .unwrap_or_else(|_| "auto".to_string())
            .to_lowercase()
            .as_str()
        {
            "true" | "1" => true,
            "false" | "0" => false,
            _ => public_base_url.starts_with("https://"),
        };
        let trust_proxy = std::env::var("ORIANNA_TRUST_PROXY")
            .map(|v| v == "true" || v == "1")
            .unwrap_or(true);
        let max_users = std::env::var("ORIANNA_MAX_USERS")
            .ok()
            .and_then(|v| v.parse::<u64>().ok())
            .unwrap_or(100);
        let squad_debounce_secs = std::env::var("ORIANNA_SQUAD_DEBOUNCE_SECS")
            .ok()
            .and_then(|v| v.parse::<i64>().ok())
            .unwrap_or(30);

        Self {
            host,
            port,
            data_dir,
            web_dir,
            registration_mode,
            public_base_url,
            cookie_secure,
            trust_proxy,
            max_users,
            squad_debounce_secs,
        }
    }
}
