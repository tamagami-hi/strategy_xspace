pub mod call;
pub mod cut;
pub mod headline;
pub mod instructions;
mod left_out;
pub mod manuals;
pub mod market;
pub mod research;
pub mod results;
pub mod runs;
pub mod strategies;
pub mod sweeps;
pub mod tools;
pub mod turns;
pub mod underlyings;
pub mod words;

use crate::auth::mcp::McpCaller;
use crate::http::{AppState, BODY_LIMIT};
use call::Logged;
use rmcp::model::{
    CallToolRequestParams, CallToolResponse, CallToolResult, ContentBlock, Implementation,
    ListToolsResult, PaginatedRequestParams, ServerCapabilities, ServerConfig,
};
use rmcp::service::RequestContext;
use rmcp::transport::streamable_http_server::session::never::NeverSessionManager;
use rmcp::transport::streamable_http_server::{StreamableHttpServerConfig, StreamableHttpService};
use rmcp::{ErrorData, RoleServer, ServerHandler};
use serde_json::Value;
use std::sync::Arc;
use std::time::Instant;
use turns::Turns;

pub const NAME: &str = "strategyspace";
const UNKNOWN_TOOL: &str = "unknown_tool";

#[derive(Clone)]
pub struct Server {
    state: AppState,
    turns: Arc<Turns>,
}

pub type Service = StreamableHttpService<Server, NeverSessionManager>;

impl Server {
    async fn log(&self, caller: &McpCaller, logged: Logged<'_>) -> Result<(), ErrorData> {
        call::log(&self.state, caller, logged)
            .await
            .map_err(|error| {
                tracing::error!("an MCP call could not be written to the audit log: {error}");
                ErrorData::internal_error("the call could not be logged", None)
            })
    }
}

pub fn service(state: AppState, turns: Arc<Turns>) -> Service {
    let public = matches!(&*state.mcp_gate, crate::auth::mcp::McpGate::Jwt(_));
    let mut config = StreamableHttpServerConfig::default()
        .with_legacy_session_mode(false)
        .with_json_response(true)
        .with_sse_keep_alive(None)
        .with_max_request_body_bytes(BODY_LIMIT)
        .enforce_origin_validation();
    if public {
        config = config.disable_allowed_hosts();
    }
    let server = Server { state, turns };
    StreamableHttpService::new(
        move || Ok(server.clone()),
        Arc::new(NeverSessionManager::default()),
        config,
    )
}

fn caller(context: &RequestContext<RoleServer>) -> Option<McpCaller> {
    context
        .extensions
        .get::<axum::http::request::Parts>()?
        .extensions
        .get::<McpCaller>()
        .cloned()
}

fn text(body: &Value) -> Vec<ContentBlock> {
    vec![ContentBlock::text(body.to_string())]
}

impl ServerHandler for Server {
    fn get_info(&self) -> ServerConfig {
        ServerConfig::new(ServerCapabilities::builder().enable_tools().build())
            .with_server_info(Implementation::new(NAME, env!("CARGO_PKG_VERSION")))
            .with_instructions(instructions::INSTRUCTIONS)
    }

    async fn list_tools(
        &self,
        _: Option<PaginatedRequestParams>,
        _: RequestContext<RoleServer>,
    ) -> Result<ListToolsResult, ErrorData> {
        Ok(ListToolsResult::with_all_items(
            tools::all().into_iter().map(tools::listed).collect(),
        ))
    }

    async fn call_tool(
        &self,
        request: CallToolRequestParams,
        context: RequestContext<RoleServer>,
    ) -> Result<CallToolResponse, ErrorData> {
        let started = Instant::now();
        let caller = caller(&context)
            .ok_or_else(|| ErrorData::internal_error("no connection signed in", None))?;
        let arguments = request.arguments.map(Value::Object).unwrap_or(Value::Null);
        let Some(tool) = tools::find(&request.name) else {
            let logged = Logged {
                tool: &call::logged_name(&request.name),
                arguments: &arguments,
                code: Some(UNKNOWN_TOOL.to_string()),
                bytes: 0,
                started,
            };
            self.log(&caller, logged).await?;
            return Err(ErrorData::invalid_params(
                format!("no tool is named {}", request.name),
                None,
            ));
        };
        let answered = call::call(&self.state, &self.turns, &caller, tool, arguments.clone()).await;
        let (result, code, bytes) = match answered {
            Ok(text) => {
                let bytes = text.len();
                (
                    CallToolResult::success(vec![ContentBlock::text(text)]),
                    None,
                    bytes,
                )
            }
            Err(error) => {
                let body = error.body();
                let bytes = body.to_string().len();
                (
                    CallToolResult::error(text(&body)),
                    Some(error.code()),
                    bytes,
                )
            }
        };
        if code.as_deref() == Some(call::BUSY) {
            return Ok(result.into());
        }
        let logged = Logged {
            tool: tool.name,
            arguments: &arguments,
            code,
            bytes,
            started,
        };
        self.log(&caller, logged).await?;
        Ok(result.into())
    }
}

#[cfg(test)]
#[path = "../../../../tests/unit/app/mcp/support.rs"]
mod support;
