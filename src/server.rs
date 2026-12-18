use std::sync::Arc;

use rmcp::handler::server::wrapper::Parameters;
use rmcp::model::{CallToolResult, ContentBlock, Implementation, ServerCapabilities, ServerConfig};
use rmcp::{ServerHandler, tool, tool_handler, tool_router};

use crate::client::SystemOneClient;
use crate::schemas::{EvaluateParams, ListModelsParams};

/// MCP server exposing the two System One tools.
#[derive(Clone)]
pub struct SystemOneServer {
    client: Arc<SystemOneClient>,
}

impl SystemOneServer {
    pub fn new(client: SystemOneClient) -> Self {
        Self {
            client: Arc::new(client),
        }
    }
}

fn error_result(message: impl std::fmt::Display) -> CallToolResult {
    CallToolResult::error(vec![ContentBlock::text(format!("Error: {message}"))])
}

fn json_result(value: &serde_json::Value) -> CallToolResult {
    CallToolResult::success(vec![ContentBlock::text(value.to_string())])
}

#[tool_router]
impl SystemOneServer {
    #[tool(
        name = "systemone_evaluate",
        description = "Answer typed choice/score/noul questions with a System One model (jev/nimble/kev/tev/laya)."
    )]
    async fn systemone_evaluate(
        &self,
        Parameters(params): Parameters<EvaluateParams>,
    ) -> CallToolResult {
        if let Err(message) = params.validate() {
            return error_result(message);
        }
        match self.client.evaluate(&params).await {
            Ok(response) => json_result(&response),
            Err(err) => error_result(err),
        }
    }

    #[tool(
        name = "systemone_list_models",
        description = "List available System One models on the configured backend."
    )]
    async fn systemone_list_models(
        &self,
        Parameters(_params): Parameters<ListModelsParams>,
    ) -> CallToolResult {
        match self.client.list_models().await {
            Ok(response) => json_result(&response),
            Err(err) => error_result(err),
        }
    }
}

#[tool_handler]
impl ServerHandler for SystemOneServer {
    fn get_info(&self) -> ServerConfig {
        ServerConfig::new(ServerCapabilities::builder().enable_tools().build()).with_server_info(
            Implementation::new(env!("CARGO_PKG_NAME"), env!("CARGO_PKG_VERSION")),
        )
    }
}
