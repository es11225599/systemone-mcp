use std::fmt;

use reqwest::header::{AUTHORIZATION, CONTENT_TYPE, HeaderMap, HeaderValue, RETRY_AFTER};
use reqwest::{Client, Response, StatusCode};
use serde::Serialize;
use serde_json::Value;

use crate::config::SystemOneConfig;
use crate::schemas::{Content, EvaluateParams, KeepAlive, Question};

const MAX_ERROR_BODY_CHARS: usize = 500;

/// HTTP error returned by a System One backend.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SystemOneError {
    pub status: u16,
    /// Raw response body from the backend.
    pub body: String,
    /// `retry-after` header, only captured for 429 / 529 responses.
    pub retry_after: Option<String>,
}

impl SystemOneError {
    pub fn new(status: u16, body: String, retry_after: Option<String>) -> Self {
        Self {
            status,
            body,
            retry_after,
        }
    }
}

impl fmt::Display for SystemOneError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let truncated: String = self.body.chars().take(MAX_ERROR_BODY_CHARS).collect();
        write!(f, "SystemOne HTTP {}: {truncated}", self.status)?;
        if let Some(retry_after) = &self.retry_after {
            write!(f, " (retry-after: {retry_after})")?;
        }
        Ok(())
    }
}

impl std::error::Error for SystemOneError {}

#[derive(Debug)]
pub enum ClientError {
    /// Non-2xx HTTP response from the backend.
    Http(SystemOneError),
    /// Network / connection / body-read failure.
    Request(reqwest::Error),
    /// Header could not be constructed (e.g. a malformed API key).
    InvalidHeader(String),
    /// 2xx response whose body was not valid JSON.
    Decode(serde_json::Error),
}

impl fmt::Display for ClientError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Http(err) => write!(f, "{err}"),
            Self::Request(err) => write!(f, "{err}"),
            Self::InvalidHeader(message) => write!(f, "invalid header value: {message}"),
            Self::Decode(err) => write!(f, "{err}"),
        }
    }
}

impl std::error::Error for ClientError {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        match self {
            Self::Http(err) => Some(err),
            Self::Request(err) => Some(err),
            Self::InvalidHeader(_) => None,
            Self::Decode(err) => Some(err),
        }
    }
}

impl From<SystemOneError> for ClientError {
    fn from(err: SystemOneError) -> Self {
        Self::Http(err)
    }
}

/// Wire shape of `POST {baseUrl}/v1/systemone`.
#[derive(Serialize)]
struct EvaluateRequest<'a> {
    model: &'a str,
    state: &'a Content,
    questions: &'a std::collections::BTreeMap<String, Question>,
    #[serde(skip_serializing_if = "Option::is_none")]
    images: Option<&'a Vec<String>>,
    #[serde(skip_serializing_if = "Option::is_none")]
    keep_alive: Option<&'a KeepAlive>,
}

pub struct SystemOneClient {
    cfg: SystemOneConfig,
    http: Client,
}

impl SystemOneClient {
    pub fn new(cfg: SystemOneConfig) -> Self {
        Self::with_http_client(cfg, Client::new())
    }

    pub fn with_http_client(cfg: SystemOneConfig, http: Client) -> Self {
        Self { cfg, http }
    }

    pub fn config(&self) -> &SystemOneConfig {
        &self.cfg
    }

    fn headers(&self) -> Result<HeaderMap, ClientError> {
        let mut headers = HeaderMap::new();
        headers.insert(CONTENT_TYPE, HeaderValue::from_static("application/json"));
        if let Some(api_key) = &self.cfg.api_key {
            let mut value = HeaderValue::from_str(&format!("Bearer {api_key}"))
                .map_err(|err| ClientError::InvalidHeader(err.to_string()))?;
            value.set_sensitive(true);
            headers.insert(AUTHORIZATION, value);
        }
        Ok(headers)
    }

    fn map_response(
        status: StatusCode,
        retry_after: Option<String>,
        text: String,
    ) -> Result<Value, ClientError> {
        if status.is_success() {
            serde_json::from_str(&text).map_err(ClientError::Decode)
        } else {
            Err(ClientError::Http(SystemOneError::new(
                status.as_u16(),
                text,
                retry_after,
            )))
        }
    }

    /// POST `{baseUrl}/v1/systemone`. Returns the backend JSON (`{ model, answers, usage }`).
    pub async fn evaluate(&self, input: &EvaluateParams) -> Result<Value, ClientError> {
        let model = input.model.as_deref().unwrap_or(&self.cfg.default_model);
        let body = EvaluateRequest {
            model,
            state: &input.state,
            questions: &input.questions,
            images: input.images.as_ref(),
            keep_alive: input.keep_alive.as_ref(),
        };
        let response = self
            .http
            .post(format!("{}/v1/systemone", self.cfg.base_url))
            .headers(self.headers()?)
            .json(&body)
            .send()
            .await
            .map_err(ClientError::Request)?;
        let status = response.status();
        let retry_after = retry_after_of(&response);
        let text = response.text().await.map_err(ClientError::Request)?;
        Self::map_response(status, retry_after, text)
    }

    /// GET `{baseUrl}/v1/models`. Returns the backend JSON (`{ models: [...] }`).
    pub async fn list_models(&self) -> Result<Value, ClientError> {
        let response = self
            .http
            .get(format!("{}/v1/models", self.cfg.base_url))
            .headers(self.headers()?)
            .send()
            .await
            .map_err(ClientError::Request)?;
        let status = response.status();
        let retry_after = retry_after_of(&response);
        let text = response.text().await.map_err(ClientError::Request)?;
        Self::map_response(status, retry_after, text)
    }
}

/// Only 429 and 529 are rate-limit responses whose `retry-after` is surfaced.
fn retry_after_of(response: &Response) -> Option<String> {
    if response.status().as_u16() == 429 || response.status().as_u16() == 529 {
        response
            .headers()
            .get(RETRY_AFTER)
            .and_then(|value| value.to_str().ok())
            .map(str::to_string)
    } else {
        None
    }
}
