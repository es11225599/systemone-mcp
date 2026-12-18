use std::borrow::Cow;
use std::collections::BTreeMap;

use schemars::{JsonSchema, Schema, SchemaGenerator, json_schema};
use serde::{Deserialize, Serialize};
use serde_json::Value;

/// `string | object | array` content used for `state` and `instructions`.
///
/// Mirrors the Zod union `z.union([z.string().min(1), z.record(z.unknown()), z.array(z.unknown())])`.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(untagged)]
pub enum Content {
    Text(String),
    Object(serde_json::Map<String, Value>),
    Array(Vec<Value>),
}

impl Content {
    fn validate(&self, field: &str) -> Result<(), String> {
        match self {
            Self::Text(text) if text.is_empty() => {
                Err(format!("{field} must be a non-empty string"))
            }
            _ => Ok(()),
        }
    }
}

impl JsonSchema for Content {
    fn schema_name() -> Cow<'static, str> {
        "Content".into()
    }

    fn json_schema(_gen: &mut SchemaGenerator) -> Schema {
        json_schema!({
            "description": "A non-empty string, a JSON object, or a JSON array.",
            "anyOf": [
                { "type": "string", "minLength": 1 },
                { "type": "object" },
                { "type": "array" }
            ]
        })
    }
}

/// `keep_alive`: Ollama-only passthrough, either a duration string ("10m") or seconds as a number.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(untagged)]
pub enum KeepAlive {
    Text(String),
    Seconds(serde_json::Number),
}

impl JsonSchema for KeepAlive {
    fn schema_name() -> Cow<'static, str> {
        "KeepAlive".into()
    }

    fn json_schema(_gen: &mut SchemaGenerator) -> Schema {
        json_schema!({
            "anyOf": [{ "type": "string" }, { "type": "number" }]
        })
    }
}

/// Optional `criteria` for a `noul` question. Strict: unknown keys are rejected.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct NoulCriteria {
    /// Optional description of what makes the answer true.
    #[serde(rename = "true", default, skip_serializing_if = "Option::is_none")]
    pub is_true: Option<String>,
    /// Optional description of what makes the answer false.
    #[serde(rename = "false", default, skip_serializing_if = "Option::is_none")]
    pub is_false: Option<String>,
}

/// One typed question. `type` is the discriminant (`choice` | `noul` | `score`).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(tag = "type", rename_all = "lowercase")]
pub enum Question {
    /// Pick one option key from `criteria` (2-255 options). Values are descriptions or null.
    Choice {
        instructions: Content,
        #[schemars(extend("minProperties" = 2, "maxProperties" = 255))]
        criteria: BTreeMap<String, Option<String>>,
    },
    /// Yes/no (boolean) question with an optional `{ "true"?, "false"? }` criteria object.
    Noul {
        instructions: Content,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        criteria: Option<NoulCriteria>,
    },
    /// Score from a list of 2-10 options (e.g. `["speed", "clarity"]`).
    Score {
        instructions: Content,
        #[schemars(extend("minItems" = 2, "maxItems" = 10))]
        criteria: Vec<String>,
    },
}

impl Question {
    fn validate(&self, id: &str) -> Result<(), String> {
        match self {
            Self::Choice {
                instructions,
                criteria,
            } => {
                instructions.validate(&format!("questions.{id}.instructions"))?;
                if !(2..=255).contains(&criteria.len()) {
                    return Err("choice criteria must have 2-255 options".to_string());
                }
            }
            Self::Noul { instructions, .. } => {
                instructions.validate(&format!("questions.{id}.instructions"))?;
            }
            Self::Score {
                instructions,
                criteria,
            } => {
                instructions.validate(&format!("questions.{id}.instructions"))?;
                if !(2..=10).contains(&criteria.len()) {
                    return Err("score criteria must have 2-10 items".to_string());
                }
            }
        }
        Ok(())
    }
}

/// Input for the `systemone_evaluate` tool.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema)]
pub struct EvaluateParams {
    /// Model id (free-form, e.g. `nimble`, `tev`, `clef`, `jev`, `kev`, `laya`).
    /// Defaults to `SYSTEMONE_MODEL` (or `nimble`) when omitted.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[schemars(length(min = 1))]
    pub model: Option<String>,
    /// The situation/context the model reasons over.
    pub state: Content,
    /// Questions keyed by question id. 1-64 entries; all are evaluated in one request.
    #[schemars(extend("minProperties" = 1, "maxProperties" = 64))]
    pub questions: BTreeMap<String, Question>,
    /// Optional base64 images (vision models such as Clef only).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub images: Option<Vec<String>>,
    /// Optional Ollama keep-alive passthrough (string duration or number of seconds).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub keep_alive: Option<KeepAlive>,
}

impl EvaluateParams {
    /// Semantic validation mirroring the original Zod refinements.
    pub fn validate(&self) -> Result<(), String> {
        if self.model.as_deref() == Some("") {
            return Err("model must be a non-empty string".to_string());
        }
        self.state.validate("state")?;
        if self.questions.is_empty() || self.questions.len() > 64 {
            return Err("questions must have 1-64 entries".to_string());
        }
        for (id, question) in &self.questions {
            question.validate(id)?;
        }
        if let Some(images) = &self.images
            && images.iter().any(|image| image.is_empty())
        {
            return Err("images must contain non-empty strings".to_string());
        }
        Ok(())
    }
}

/// Input for the `systemone_list_models` tool: an empty object.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize, JsonSchema)]
pub struct ListModelsParams {}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn evaluate(value: Value) -> Result<EvaluateParams, String> {
        let params: EvaluateParams = serde_json::from_value(value).map_err(|e| e.to_string())?;
        params.validate()?;
        Ok(params)
    }

    #[test]
    fn accepts_minimal_noul_evaluate() {
        let parsed = evaluate(json!({
            "state": "Our checkout has returned 500 errors since 9am.",
            "questions": {
                "label": { "type": "noul", "instructions": "Is a refund requested?" }
            }
        }))
        .unwrap();
        assert!(matches!(parsed.questions["label"], Question::Noul { .. }));
    }

    #[test]
    fn rejects_empty_questions() {
        let err = evaluate(json!({ "state": "x", "questions": {} })).unwrap_err();
        assert_eq!(err, "questions must have 1-64 entries");
    }

    #[test]
    fn rejects_more_than_64_questions() {
        let questions: serde_json::Map<String, Value> = (0..65)
            .map(|i| {
                (
                    format!("q{i}"),
                    json!({ "type": "noul", "instructions": "yes?" }),
                )
            })
            .collect();
        let err = evaluate(json!({ "state": "x", "questions": questions })).unwrap_err();
        assert_eq!(err, "questions must have 1-64 entries");
    }

    #[test]
    fn accepts_all_three_question_types() {
        let parsed = evaluate(json!({
            "model": "clef",
            "state": "pick a color",
            "questions": {
                "color": {
                    "type": "choice",
                    "instructions": "Pick one",
                    "criteria": { "red": "warm", "blue": "cool", "green": null }
                },
                "quality": {
                    "type": "score",
                    "instructions": "Rate it",
                    "criteria": ["speed", "clarity"]
                },
                "refund": {
                    "type": "noul",
                    "instructions": "Refund?",
                    "criteria": { "true": "asked", "false": "not asked" }
                }
            }
        }))
        .unwrap();
        assert_eq!(parsed.model.as_deref(), Some("clef"));
        let empty_noul = evaluate(json!({
            "state": "x",
            "questions": { "q": { "type": "noul", "instructions": "y?" } }
        }))
        .unwrap();
        assert!(matches!(
            empty_noul.questions["q"],
            Question::Noul { criteria: None, .. }
        ));
    }

    #[test]
    fn rejects_empty_instructions_and_state() {
        let err = evaluate(json!({
            "state": "x",
            "questions": { "q": { "type": "noul", "instructions": "" } }
        }))
        .unwrap_err();
        assert_eq!(err, "questions.q.instructions must be a non-empty string");

        let err = evaluate(json!({
            "state": "",
            "questions": { "q": { "type": "noul", "instructions": "y?" } }
        }))
        .unwrap_err();
        assert_eq!(err, "state must be a non-empty string");
    }

    #[test]
    fn accepts_structured_state() {
        for state in [json!({ "order_id": 42 }), json!(["a", "b"])] {
            evaluate(json!({
                "state": state,
                "questions": { "q": { "type": "noul", "instructions": "y?" } }
            }))
            .unwrap();
        }
        // Numbers/booleans are not content.
        assert!(
            evaluate(json!({
                "state": 42,
                "questions": { "q": { "type": "noul", "instructions": "y?" } }
            }))
            .is_err()
        );
    }

    #[test]
    fn rejects_empty_model() {
        let err = evaluate(json!({
            "model": "",
            "state": "x",
            "questions": { "q": { "type": "noul", "instructions": "y?" } }
        }))
        .unwrap_err();
        assert_eq!(err, "model must be a non-empty string");
    }

    #[test]
    fn enforces_choice_criteria_bounds() {
        for len in [0usize, 1, 256] {
            let criteria: serde_json::Map<String, Value> = (0..len)
                .map(|i| (format!("opt{i}"), json!(format!("desc {i}"))))
                .collect();
            let err = evaluate(json!({
                "state": "x",
                "questions": {
                    "q": { "type": "choice", "instructions": "pick", "criteria": criteria }
                }
            }))
            .unwrap_err();
            assert_eq!(err, "choice criteria must have 2-255 options");
        }
        for len in [2usize, 255] {
            let criteria: serde_json::Map<String, Value> =
                (0..len).map(|i| (format!("opt{i}"), json!(null))).collect();
            evaluate(json!({
                "state": "x",
                "questions": {
                    "q": { "type": "choice", "instructions": "pick", "criteria": criteria }
                }
            }))
            .unwrap();
        }
    }

    #[test]
    fn enforces_score_criteria_bounds() {
        for len in [0usize, 1, 11] {
            let criteria: Vec<String> = (0..len).map(|i| format!("level {i}")).collect();
            let err = evaluate(json!({
                "state": "x",
                "questions": {
                    "q": { "type": "score", "instructions": "rate", "criteria": criteria }
                }
            }))
            .unwrap_err();
            assert_eq!(err, "score criteria must have 2-10 items");
        }
        for len in [2usize, 10] {
            let criteria: Vec<String> = (0..len).map(|i| format!("level {i}")).collect();
            evaluate(json!({
                "state": "x",
                "questions": {
                    "q": { "type": "score", "instructions": "rate", "criteria": criteria }
                }
            }))
            .unwrap();
        }
    }

    #[test]
    fn rejects_unknown_noul_criteria_keys() {
        let result: Result<EvaluateParams, _> = serde_json::from_value(json!({
            "state": "x",
            "questions": {
                "q": {
                    "type": "noul",
                    "instructions": "y?",
                    "criteria": { "true": "a", "false": "b", "maybe": "c" }
                }
            }
        }));
        assert!(result.is_err());
    }

    #[test]
    fn ignores_unknown_fields_like_zod_objects() {
        evaluate(json!({
            "state": "x",
            "extra": true,
            "questions": {
                "q": { "type": "noul", "instructions": "y?", "extra": 1 }
            }
        }))
        .unwrap();
        let parsed: ListModelsParams = serde_json::from_value(json!({ "ignored": 1 })).unwrap();
        assert_eq!(parsed, ListModelsParams {});
    }

    #[test]
    fn rejects_unknown_question_type() {
        let result: Result<EvaluateParams, _> = serde_json::from_value(json!({
            "state": "x",
            "questions": { "q": { "type": "essay", "instructions": "write" } }
        }));
        assert!(result.is_err());
    }

    #[test]
    fn validates_images_and_keep_alive() {
        let ok = evaluate(json!({
            "state": "img",
            "questions": { "q": { "type": "noul", "instructions": "y?" } },
            "images": ["base64data"],
            "keep_alive": "10m"
        }))
        .unwrap();
        assert_eq!(ok.images, Some(vec!["base64data".to_string()]));
        assert_eq!(ok.keep_alive, Some(KeepAlive::Text("10m".into())));

        let ok = evaluate(json!({
            "state": "img",
            "questions": { "q": { "type": "noul", "instructions": "y?" } },
            "keep_alive": 30
        }))
        .unwrap();
        assert_eq!(ok.keep_alive, Some(KeepAlive::Seconds(30.into())));

        let err = evaluate(json!({
            "state": "img",
            "questions": { "q": { "type": "noul", "instructions": "y?" } },
            "images": ["ok", ""]
        }))
        .unwrap_err();
        assert_eq!(err, "images must contain non-empty strings");
    }

    #[test]
    fn keep_alive_round_trips_string_and_number_shapes() {
        assert_eq!(
            serde_json::to_value(KeepAlive::Text("10m".into())).unwrap(),
            json!("10m")
        );
        assert_eq!(
            serde_json::to_value(KeepAlive::Seconds(30.into())).unwrap(),
            json!(30)
        );
    }

    #[test]
    fn json_schema_for_tools_describes_parameters() {
        let schema = serde_json::to_value(schemars::schema_for!(EvaluateParams)).unwrap();
        let text = schema.to_string();
        for expected in [
            "state",
            "questions",
            "model",
            "images",
            "keep_alive",
            "choice",
        ] {
            assert!(text.contains(expected), "schema missing {expected}: {text}");
        }
        let list = serde_json::to_value(schemars::schema_for!(ListModelsParams)).unwrap();
        assert_eq!(list["type"], "object");
    }
}
