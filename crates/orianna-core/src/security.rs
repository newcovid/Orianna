//! Shared URL allowlist (SSRF protection) and LCU lockfile parsing utilities.

use url::Url;

use crate::error::{CoreError, CoreResult};

pub fn is_sgp_host(host: &str) -> bool {
    let h = host.to_ascii_lowercase();
    h.ends_with(".lol.qq.com") || h.ends_with(".sgp.pvp.net")
}

pub fn is_allowed_proxy_host(host: &str) -> bool {
    let h = host.to_ascii_lowercase();
    if is_sgp_host(&h) {
        return true;
    }
    matches!(
        h.as_str(),
        "ddragon.leagueoflegends.com"
            | "raw.communitydragon.org"
            | "orianna.mchaut.top"
            | "mchaut.top"
    ) || h.ends_with(".api.riotgames.com")
}

pub fn validate_proxy_url(raw_url: &str) -> CoreResult<Url> {
    let parsed = Url::parse(raw_url)
        .map_err(|e| CoreError::InvalidInput(format!("无效代理 URL: {}", e)))?;
    if parsed.scheme() != "https" {
        return Err(CoreError::InvalidInput("代理网关仅允许 HTTPS 协议".into()));
    }
    if !parsed.username().is_empty() || parsed.password().is_some() {
        return Err(CoreError::InvalidInput(
            "代理 URL 不允许携带内嵌凭据".into(),
        ));
    }
    let host = parsed
        .host_str()
        .ok_or_else(|| CoreError::InvalidInput("代理 URL 缺少主机名".into()))?;
    if !is_allowed_proxy_host(host) {
        return Err(CoreError::InvalidInput(format!(
            "安全拦截：目标主机 '{}' 不在允许代理白名单内",
            host
        )));
    }
    Ok(parsed)
}

/// Parse League Client / Riot Client `lockfile` content (`Name:PID:PORT:TOKEN:https`).
pub fn parse_lockfile_content(content: &str) -> Option<(u32, u16, String)> {
    let parts: Vec<&str> = content.trim().split(':').collect();
    if parts.len() < 4 {
        return None;
    }
    let pid = parts[1].parse::<u32>().unwrap_or(0);
    let port = parts[2].parse::<u16>().ok()?;
    let token = parts[3].to_string();
    if port == 0 || token.is_empty() {
        return None;
    }
    Some((pid, port, token))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn allowlist_blocks_ssrf_and_permits_official_hosts() {
        assert!(
            validate_proxy_url("https://hn1-k8s-sgp.lol.qq.com:21019/match-history-query/v1/test")
                .is_ok()
        );
        assert!(validate_proxy_url("https://apse1-red.pp.sgp.pvp.net/test").is_ok());
        assert!(validate_proxy_url("https://orianna.mchaut.top/api/v1/health").is_ok());
        assert!(
            validate_proxy_url("https://ddragon.leagueoflegends.com/api/versions.json").is_ok()
        );
        assert!(
            validate_proxy_url("https://asia.api.riotgames.com/lol/match/v5/matches/KR_1").is_ok()
        );

        assert!(validate_proxy_url("http://hn1-k8s-sgp.lol.qq.com:21019/test").is_err());
        assert!(validate_proxy_url("https://169.254.169.254/latest/meta-data/").is_err());
        assert!(validate_proxy_url("https://127.0.0.1:8080/admin").is_err());
        assert!(validate_proxy_url("https://evil.example.com/exfil").is_err());
        assert!(validate_proxy_url("https://evil-lol.qq.com.attacker.net/x").is_err());
        assert!(validate_proxy_url("https://user:pass@orianna.mchaut.top/x").is_err());
    }

    #[test]
    fn parses_lockfile_format() {
        let (pid, port, token) =
            parse_lockfile_content("LeagueClient:12345:54321:abcDEF_123:https").unwrap();
        assert_eq!(pid, 12345);
        assert_eq!(port, 54321);
        assert_eq!(token, "abcDEF_123");
        assert!(parse_lockfile_content("invalid").is_none());
    }
}
