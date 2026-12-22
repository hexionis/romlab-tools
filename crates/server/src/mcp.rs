//! `/mcp` — AI ajanları için. Yüzlerce aracı tek tek listelemek ajanın
//! bağlamını doldururdu; onun yerine dört kapı var: bul, çalıştır, zincirle, tanı.

use crate::api::steps;
use crate::guard::{self, Failure, Guard};
use axum::{Router, middleware};
use rmcp::model::*;
use rmcp::service::RequestContext;
use rmcp::transport::streamable_http_server::session::never::NeverSessionManager;
use rmcp::transport::streamable_http_server::{StreamableHttpServerConfig, StreamableHttpService};
use rmcp::{ErrorData, RoleServer, ServerHandler};
use romlab_core::{Lang, MAX_INPUT, Output, chain, detect, find, params_from_json, search, tools};
use serde_json::{Value, json};
use std::sync::Arc;

pub fn router(guard: Arc<Guard>, origin: &str) -> Router {
    let host = origin.split("://").nth(1).unwrap_or(origin).to_string();
    let config = StreamableHttpServerConfig::default()
        .with_legacy_session_mode(false)
        .with_json_response(true)
        .with_max_request_body_bytes(MAX_INPUT * 3)
        .with_allowed_hosts([host, "localhost".into(), "127.0.0.1".into()]);
    let handler = Agent { guard: guard.clone() };
    let service = StreamableHttpService::new(
        move || Ok(handler.clone()),
        Arc::new(NeverSessionManager::default()),
        config,
    );
    Router::new().route_service("/mcp", service).layer(middleware::from_fn_with_state(guard, guard::limit))
}

#[derive(Clone)]
struct Agent {
    guard: Arc<Guard>,
}

fn tool(name: &'static str, about: &'static str, schema: Value) -> Tool {
    let Value::Object(schema) = schema else { unreachable!("şema nesnedir") };
    Tool::new(name, about, Arc::new(schema)).with_annotations(ToolAnnotations::from_raw(
        None,
        Some(true),
        Some(false),
        None,
        Some(false),
    ))
}

fn list() -> Vec<Tool> {
    vec![
        tool(
            "find_tools",
            "Search Romlab developer tools (converters, regex, hashes, JWT, cron, subnets, embedded registers, resistors, Dockerfile lint, colors...). Returns each tool's id and parameter schema. Omit the query to list everything briefly.",
            json!({"type": "object", "properties": {"query": {"type": "string", "description": "Keywords, e.g. \"yaml\" or \"resistor\""}}}),
        ),
        tool(
            "run_tool",
            "Run one tool by id. Prefer this over computing hashes, encodings, dates, CIDR ranges or bit masks yourself.",
            json!({"type": "object", "required": ["tool"], "properties": {
                "tool": {"type": "string", "description": "Tool id from find_tools"},
                "input": {"type": "string", "description": "Main input text"},
                "params": {"type": "object", "description": "Tool parameters"}
            }}),
        ),
        tool(
            "run_chain",
            "Run several tools in one call; each output feeds the next. Example chain: `codec mode=decode | json | types lang=rust`",
            json!({"type": "object", "required": ["chain"], "properties": {
                "chain": {"type": "string", "description": "tool name=value | tool name=\"quoted value\""},
                "input": {"type": "string"}
            }}),
        ),
        tool(
            "detect",
            "Identify an unknown piece of text (JWT, cron, CIDR, TOML...) and suggest tools for it.",
            json!({"type": "object", "required": ["input"], "properties": {"input": {"type": "string"}}}),
        ),
    ]
}

impl Agent {
    async fn call(&self, name: &str, args: &Value) -> Result<String, Failure> {
        let text = |k: &str| args[k].as_str().unwrap_or("").to_string();
        let shown = |out: Output| {
            if out.blocks.is_empty() {
                Ok(out.text)
            } else {
                serde_json::to_string(&out).map_err(|e| e.to_string())
            }
        };
        match name {
            "find_tools" => {
                let query = text("query");
                let found: Value = if query.trim().is_empty() {
                    tools().iter().map(|t| json!({"id": t.id, "summary": t.summary.en})).collect()
                } else {
                    search(&query).iter().take(10).map(|t| t.describe(Lang::En)).collect()
                };
                Ok(found.to_string())
            }
            "run_tool" => {
                let id = text("tool");
                let tool =
                    find(&id).ok_or_else(|| Failure::Tool(format!("{id}: no such tool, use find_tools")))?;
                let params = params_from_json(&args["params"]).map_err(Failure::Tool)?;
                let input = text("input");
                self.guard.run(Lang::En, move |env| shown(tool.run(&input, &params, env)?)).await
            }
            "run_chain" => {
                let steps = steps(&args["chain"], Lang::En).map_err(Failure::Tool)?;
                let input = text("input");
                self.guard.run(Lang::En, move |env| shown(chain::run(&steps, &input, env)?)).await
            }
            _ => {
                let input = text("input");
                self.guard
                    .run(Lang::En, move |env| {
                        serde_json::to_string(&detect::detect(&input, env.lang)).map_err(|e| e.to_string())
                    })
                    .await
            }
        }
    }
}

impl ServerHandler for Agent {
    fn get_info(&self) -> ServerConfig {
        ServerConfig::new(ServerCapabilities::builder().enable_tools().build())
            .with_server_info(Implementation::new("romlab-tools", env!("CARGO_PKG_VERSION")))
            .with_instructions(
                "Exact, deterministic developer tools. Start with find_tools, then run_tool or run_chain.",
            )
    }

    async fn list_tools(
        &self,
        _: Option<PaginatedRequestParams>,
        _: RequestContext<RoleServer>,
    ) -> Result<ListToolsResult, ErrorData> {
        Ok(ListToolsResult::with_all_items(list()))
    }

    async fn call_tool(
        &self,
        req: CallToolRequestParams,
        _: RequestContext<RoleServer>,
    ) -> Result<CallToolResponse, ErrorData> {
        if !list().iter().any(|t| t.name == req.name) {
            return Err(ErrorData::invalid_params(format!("unknown tool: {}", req.name), None));
        }
        let args = Value::Object(req.arguments.unwrap_or_default());
        Ok(match self.call(&req.name, &args).await {
            Ok(text) => CallToolResult::success(vec![ContentBlock::text(text)]),
            Err(f) => CallToolResult::error(vec![ContentBlock::text(match f {
                Failure::Tool(e) => e,
                Failure::Busy => "server is busy, try again".into(),
                Failure::Crashed => "the tool crashed".into(),
            })]),
        }
        .into())
    }
}
