mod common;

use common::{MockReply, MockServer};
use serde_json::{Value, json};
use systemone_mcp::client::{ClientError, SystemOneClient};
use systemone_mcp::config::SystemOneConfig;
use systemone_mcp::schemas::EvaluateParams;

fn config(base_url: &str, default_model: &str, api_key: Option<&str>) -> SystemOneConfig {
    SystemOneConfig {
        base_url: base_url.to_string(),
        api_key: api_key.map(str::to_string),
        default_model: default_model.to_string(),
    }
}

fn params(value: Value) -> EvaluateParams {
    let params: EvaluateParams = serde_json::from_value(value).expect("valid params");
    params.validate().expect("params pass validation");
    params
}

fn noul_params(extra: Value) -> EvaluateParams {
    let mut value = json!({
        "state": "hi",
        "questions": { "q1": { "type": "noul", "instructions": "yes?" } }
    });
    if let (Some(target), Some(extra)) = (value.as_object_mut(), extra.as_object()) {
        for (key, val) in extra {
            target.insert(key.clone(), val.clone());
        }
    }
    params(value)
}

#[tokio::test]
async fn sends_evaluate_with_default_model() {
    let server = MockServer::start(MockReply::json(
        200,
        json!({
            "model": "nimble",
            "answers": { "q1": { "type": "noul", "noul": 0.9 } },
            "usage": { "input_tokens": 10, "output_tokens": 1 }
        })
        .to_string(),
    ));
    let client = SystemOneClient::new(config(&server.base_url, "nimble", None));
    let res = client
        .evaluate(&noul_params(json!({})))
        .await
        .expect("evaluate succeeds");
    assert_eq!(res["answers"]["q1"]["noul"], 0.9);

    let captured = server.captured();
    assert_eq!(captured.method, "POST");
    assert_eq!(captured.path, "/v1/systemone");
    assert_eq!(captured.header("content-type"), Some("application/json"));
    assert_eq!(captured.header("authorization"), None);
    let body = captured.json();
    assert_eq!(body["model"], "nimble");
    assert_eq!(body["state"], "hi");
    assert_eq!(body["questions"]["q1"]["type"], "noul");
    // Optional fields are omitted when absent, not sent as null.
    assert!(body.get("images").is_none());
    assert!(body.get("keep_alive").is_none());
}

#[tokio::test]
async fn explicit_model_overrides_default() {
    let server = MockServer::start(MockReply::json(
        200,
        json!({ "model": "clef", "answers": {}, "usage": { "input_tokens": 1, "output_tokens": 1 } })
            .to_string(),
    ));
    let client = SystemOneClient::new(config(&server.base_url, "nimble", Some("secret-key")));
    client
        .evaluate(&noul_params(json!({ "model": "clef" })))
        .await
        .expect("evaluate succeeds");

    let captured = server.captured();
    assert_eq!(captured.json()["model"], "clef");
    assert_eq!(captured.header("authorization"), Some("Bearer secret-key"));
}

#[tokio::test]
async fn maps_non_2xx_to_error_with_status_and_body() {
    let server = MockServer::start(MockReply::json(404, r#"{"error":"not found"}"#));
    let client = SystemOneClient::new(config(&server.base_url, "nimble", None));
    let err = client
        .evaluate(&noul_params(json!({})))
        .await
        .expect_err("404 must fail");

    match &err {
        ClientError::Http(http) => {
            assert_eq!(http.status, 404);
            assert_eq!(http.body, r#"{"error":"not found"}"#);
            assert_eq!(http.retry_after, None);
        }
        other => panic!("expected HTTP error, got {other:?}"),
    }
    assert_eq!(
        err.to_string(),
        r#"SystemOne HTTP 404: {"error":"not found"}"#
    );
}

#[tokio::test]
async fn round_trips_choice_and_score_answers() {
    let payload = json!({
        "model": "nimble",
        "answers": {
            "color": { "type": "choice", "choice": "red" },
            "quality": { "type": "score", "score": 8 }
        },
        "usage": { "input_tokens": 20, "output_tokens": 2 }
    });
    let server = MockServer::start(MockReply::json(200, payload.to_string()));
    let client = SystemOneClient::new(config(&server.base_url, "nimble", None));
    let res = client
        .evaluate(&params(json!({
            "state": "pick a color",
            "questions": {
                "color": { "type": "choice", "instructions": "Pick one", "criteria": { "red": "warm", "blue": "cool" } },
                "quality": { "type": "score", "instructions": "Rate it", "criteria": ["speed", "clarity"] }
            }
        })))
        .await
        .expect("evaluate succeeds");

    assert_eq!(
        res["answers"]["color"],
        json!({ "type": "choice", "choice": "red" })
    );
    assert_eq!(
        res["answers"]["quality"],
        json!({ "type": "score", "score": 8 })
    );
    assert_eq!(res["usage"]["input_tokens"], 20);
    let sent = server.captured().json();
    assert_eq!(
        sent["questions"]["color"]["criteria"],
        json!({ "red": "warm", "blue": "cool" })
    );
    assert_eq!(
        sent["questions"]["quality"]["criteria"],
        json!(["speed", "clarity"])
    );
}

#[tokio::test]
async fn sends_multi_question_batch_in_one_request() {
    let server = MockServer::start(MockReply::json(
        200,
        json!({
            "model": "nimble",
            "answers": { "a": 1, "b": 2, "c": 3 },
            "usage": { "input_tokens": 1, "output_tokens": 1 }
        })
        .to_string(),
    ));
    let client = SystemOneClient::new(config(&server.base_url, "nimble", None));
    client
        .evaluate(&params(json!({
            "state": "batch",
            "questions": {
                "a": { "type": "noul", "instructions": "a?" },
                "b": { "type": "noul", "instructions": "b?" },
                "c": { "type": "noul", "instructions": "c?" }
            }
        })))
        .await
        .expect("evaluate succeeds");

    let sent = server.captured().json();
    let keys: Vec<&str> = sent["questions"]
        .as_object()
        .expect("questions object")
        .keys()
        .map(String::as_str)
        .collect();
    assert_eq!(keys, ["a", "b", "c"]);
}

#[tokio::test]
async fn passes_images_and_keep_alive_through_to_the_wire() {
    for keep_alive in [json!("10m"), json!(30)] {
        let server = MockServer::start(MockReply::json(
            200,
            json!({
                "model": "nimble",
                "answers": {},
                "usage": { "input_tokens": 1, "output_tokens": 1 }
            })
            .to_string(),
        ));
        let client = SystemOneClient::new(config(&server.base_url, "nimble", None));
        client
            .evaluate(&noul_params(json!({
                "state": "img",
                "images": ["base64data"],
                "keep_alive": keep_alive
            })))
            .await
            .expect("evaluate succeeds");

        let sent = server.captured().json();
        assert_eq!(sent["images"], json!(["base64data"]));
        assert_eq!(sent["keep_alive"], keep_alive);
    }
}

#[tokio::test]
async fn structured_state_is_forwarded_unchanged() {
    let server = MockServer::start(MockReply::json(
        200,
        json!({ "model": "nimble", "answers": {}, "usage": { "input_tokens": 1, "output_tokens": 1 } })
            .to_string(),
    ));
    let client = SystemOneClient::new(config(&server.base_url, "nimble", None));
    let state = json!({ "order_id": 42, "events": ["created", "failed"] });
    client
        .evaluate(&noul_params(json!({ "state": state })))
        .await
        .expect("evaluate succeeds");
    assert_eq!(server.captured().json()["state"], state);
}

#[tokio::test]
async fn returns_list_models_payload() {
    let payload = json!({
        "models": [
            { "name": "nimble", "description": "fast", "release_date": "2026-01-01" }
        ]
    });
    let server = MockServer::start(MockReply::json(200, payload.to_string()));
    let client = SystemOneClient::new(config(&server.base_url, "nimble", Some("key-123")));
    let res = client.list_models().await.expect("list models succeeds");
    assert_eq!(res["models"], payload["models"]);

    let captured = server.captured();
    assert_eq!(captured.method, "GET");
    assert_eq!(captured.path, "/v1/models");
    assert_eq!(captured.body, "");
    assert_eq!(captured.header("authorization"), Some("Bearer key-123"));
    assert_eq!(captured.header("content-type"), Some("application/json"));
}

#[tokio::test]
async fn maps_429_to_error_with_retry_after_hint() {
    let server = MockServer::start(
        MockReply::json(429, r#"{"error":"rate limited"}"#).with_header("retry-after", "30"),
    );
    let client = SystemOneClient::new(config(&server.base_url, "nimble", None));
    let err = client
        .evaluate(&noul_params(json!({})))
        .await
        .expect_err("429 must fail");

    match &err {
        ClientError::Http(http) => {
            assert_eq!(http.status, 429);
            assert_eq!(http.retry_after.as_deref(), Some("30"));
        }
        other => panic!("expected HTTP error, got {other:?}"),
    }
    assert_eq!(
        err.to_string(),
        r#"SystemOne HTTP 429: {"error":"rate limited"} (retry-after: 30)"#
    );
}

#[tokio::test]
async fn maps_529_to_error_with_retry_after_hint() {
    let server = MockServer::start(
        MockReply::json(529, r#"{"error":"overloaded"}"#).with_header("retry-after", "12"),
    );
    let client = SystemOneClient::new(config(&server.base_url, "nimble", None));
    let err = client.list_models().await.expect_err("529 must fail");
    match &err {
        ClientError::Http(http) => {
            assert_eq!(http.status, 529);
            assert_eq!(http.retry_after.as_deref(), Some("12"));
        }
        other => panic!("expected HTTP error, got {other:?}"),
    }
    assert!(err.to_string().contains("(retry-after: 12)"));
}

#[tokio::test]
async fn ignores_retry_after_on_non_rate_limit_errors() {
    let server = MockServer::start(
        MockReply::json(500, r#"{"error":"boom"}"#).with_header("retry-after", "30"),
    );
    let client = SystemOneClient::new(config(&server.base_url, "nimble", None));
    let err = client.list_models().await.expect_err("500 must fail");
    match &err {
        ClientError::Http(http) => {
            assert_eq!(http.status, 500);
            assert_eq!(http.retry_after, None);
        }
        other => panic!("expected HTTP error, got {other:?}"),
    }
    assert!(!err.to_string().contains("retry-after"));
}

#[tokio::test]
async fn truncates_long_error_bodies_in_message_only() {
    let server = MockServer::start(MockReply::json(400, "x".repeat(600)));
    let client = SystemOneClient::new(config(&server.base_url, "nimble", None));
    let err = client
        .evaluate(&noul_params(json!({})))
        .await
        .expect_err("400 must fail");
    match &err {
        ClientError::Http(http) => {
            assert_eq!(http.body.len(), 600);
        }
        other => panic!("expected HTTP error, got {other:?}"),
    }
    let message = err.to_string();
    assert_eq!(message.len(), "SystemOne HTTP 400: ".len() + 500);
}

#[tokio::test]
async fn invalid_json_on_success_is_a_decode_error() {
    let server = MockServer::start(MockReply::json(200, "not json"));
    let client = SystemOneClient::new(config(&server.base_url, "nimble", None));
    let err = client
        .evaluate(&noul_params(json!({})))
        .await
        .expect_err("invalid JSON must fail");
    assert!(matches!(err, ClientError::Decode(_)), "got {err:?}");
}

#[tokio::test]
async fn connection_refused_is_a_request_error() {
    // Grab a free port, then close the listener so the connection is refused.
    let listener = std::net::TcpListener::bind(("127.0.0.1", 0)).unwrap();
    let port = listener.local_addr().unwrap().port();
    drop(listener);

    let client = SystemOneClient::new(config(&format!("http://127.0.0.1:{port}"), "nimble", None));
    let err = client
        .evaluate(&noul_params(json!({})))
        .await
        .expect_err("connection refused must fail");
    assert!(matches!(err, ClientError::Request(_)), "got {err:?}");
}
