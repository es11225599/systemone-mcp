use std::fmt;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SystemOneConfig {
    pub base_url: String,
    pub api_key: Option<String>,
    pub default_model: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ConfigError(String);

impl fmt::Display for ConfigError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.0)
    }
}

impl std::error::Error for ConfigError {}

impl ConfigError {
    fn new(message: impl Into<String>) -> Self {
        Self(message.into())
    }
}

/// Read config from the process environment, warning on stderr when needed.
pub fn get_config() -> Result<SystemOneConfig, ConfigError> {
    get_config_from(
        |name| std::env::var(name).ok(),
        |message| eprintln!("{message}"),
    )
}

/// Testable config parser. `env` returns `None` for unset variables, `warn` receives
/// startup warnings (which must go to stderr, never stdout, since stdout is MCP).
pub fn get_config_from<E, W>(env: E, warn: W) -> Result<SystemOneConfig, ConfigError>
where
    E: Fn(&str) -> Option<String>,
    W: FnOnce(&str),
{
    // JS: (env.SYSTEMONE_BASE_URL ?? "http://localhost:11434").replace(/\/$/, "")
    let raw_base_url =
        env("SYSTEMONE_BASE_URL").unwrap_or_else(|| "http://localhost:11434".to_string());
    let base_url = raw_base_url
        .strip_suffix('/')
        .unwrap_or(&raw_base_url)
        .to_string();
    // JS: env.SYSTEMONE_API_KEY || undefined
    let api_key = env("SYSTEMONE_API_KEY").filter(|key| !key.is_empty());
    // JS: env.SYSTEMONE_MODEL || "nimble"
    let default_model = env("SYSTEMONE_MODEL")
        .filter(|model| !model.is_empty())
        .unwrap_or_else(|| "nimble".to_string());

    if !base_url.starts_with("http://") && !base_url.starts_with("https://") {
        return Err(ConfigError::new(format!(
            "SYSTEMONE_BASE_URL must start with http:// or https://, got: {base_url}"
        )));
    }
    if default_model.trim().is_empty() {
        return Err(ConfigError::new("SYSTEMONE_MODEL must be non-empty"));
    }
    if api_key.is_none() && base_url.contains("typesafe.ai") {
        warn(
            "Warning: SYSTEMONE_BASE_URL points to TypeSafe cloud (typesafe.ai) but SYSTEMONE_API_KEY is not set. Requests will likely fail with 401. Set SYSTEMONE_API_KEY to authenticate.",
        );
    }
    Ok(SystemOneConfig {
        base_url,
        api_key,
        default_model,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::HashMap;

    fn parse(vars: &[(&str, &str)]) -> (Result<SystemOneConfig, ConfigError>, Vec<String>) {
        let map: HashMap<&str, &str> = vars.iter().copied().collect();
        let warnings = std::cell::RefCell::new(Vec::new());
        let result = get_config_from(
            |name| map.get(name).map(|v| (*v).to_string()),
            |msg| warnings.borrow_mut().push(msg.to_string()),
        );
        (result, warnings.into_inner())
    }

    #[test]
    fn defaults() {
        let (cfg, warnings) = parse(&[]);
        assert_eq!(
            cfg.unwrap(),
            SystemOneConfig {
                base_url: "http://localhost:11434".into(),
                api_key: None,
                default_model: "nimble".into(),
            }
        );
        assert!(warnings.is_empty());
    }

    #[test]
    fn strips_a_single_trailing_slash() {
        let (cfg, _) = parse(&[("SYSTEMONE_BASE_URL", "https://api.typesafe.ai/")]);
        let cfg = cfg.unwrap();
        assert_eq!(cfg.base_url, "https://api.typesafe.ai");
        // Exactly one slash is removed, like the JS `.replace(/\/$/, "")`.
        let (cfg, _) = parse(&[("SYSTEMONE_BASE_URL", "https://api.typesafe.ai//")]);
        assert_eq!(cfg.unwrap().base_url, "https://api.typesafe.ai/");
    }

    #[test]
    fn empty_values_match_js_falsy_fallbacks() {
        let (cfg, _) = parse(&[
            ("SYSTEMONE_API_KEY", ""),
            ("SYSTEMONE_MODEL", ""),
            ("SYSTEMONE_BASE_URL", ""),
        ]);
        // baseUrl uses ?? so an explicit empty string is kept and fails validation.
        let err = cfg.unwrap_err().to_string();
        assert_eq!(
            err,
            "SYSTEMONE_BASE_URL must start with http:// or https://, got: "
        );

        let (cfg, _) = parse(&[("SYSTEMONE_API_KEY", ""), ("SYSTEMONE_MODEL", "")]);
        let cfg = cfg.unwrap();
        assert_eq!(cfg.api_key, None);
        assert_eq!(cfg.default_model, "nimble");
    }

    #[test]
    fn rejects_non_http_base_url() {
        let (cfg, _) = parse(&[("SYSTEMONE_BASE_URL", "ftp://example.com")]);
        assert_eq!(
            cfg.unwrap_err().to_string(),
            "SYSTEMONE_BASE_URL must start with http:// or https://, got: ftp://example.com"
        );
    }

    #[test]
    fn rejects_whitespace_model() {
        let (cfg, _) = parse(&[("SYSTEMONE_MODEL", "   ")]);
        assert_eq!(
            cfg.unwrap_err().to_string(),
            "SYSTEMONE_MODEL must be non-empty"
        );
    }

    #[test]
    fn warns_for_typesafe_without_key() {
        let (cfg, warnings) = parse(&[("SYSTEMONE_BASE_URL", "https://api.typesafe.ai")]);
        assert!(cfg.is_ok());
        assert_eq!(warnings.len(), 1);
        assert!(warnings[0].starts_with("Warning: SYSTEMONE_BASE_URL points to TypeSafe cloud"));

        let (_, warnings) = parse(&[
            ("SYSTEMONE_BASE_URL", "https://api.typesafe.ai"),
            ("SYSTEMONE_API_KEY", "k"),
        ]);
        assert!(warnings.is_empty());
    }
}
