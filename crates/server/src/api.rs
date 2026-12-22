//! `/api/v1` — her araç için aynı kapı.

use crate::guard::{self, Failure, Guard};
use axum::body::Bytes;
use axum::extract::{DefaultBodyLimit, Path, Query, State};
use axum::http::{HeaderMap, StatusCode, header};
use axum::response::{IntoResponse, Response};
use axum::routing::{get, post};
use axum::{Json, Router, middleware};
use romlab_core::{Lang, MAX_INPUT, Output, chain, detect, find, params_from_json, search, tools};
use serde_json::{Map, Value, json};
use std::collections::BTreeMap;
use std::sync::Arc;
use tower_http::cors::{Any, CorsLayer};

type App = State<Arc<Guard>>;
type Q = Query<BTreeMap<String, String>>;

pub fn router(guard: Arc<Guard>) -> Router {
    let cors = CorsLayer::new().allow_origin(Any).allow_methods(Any).allow_headers(Any);
    Router::new()
        .route("/api/v1/tools", get(list))
        .route("/api/v1/tools/{id}", get(describe).post(run))
        .route("/api/v1/chain", post(run_chain))
        .route("/api/v1/detect", post(run_detect))
        .route("/openapi.json", get(async || Json(openapi())))
        // JSON kaçışları girdiyi şişirebilir; asıl 1 MB sınırını araç uygular.
        .layer(DefaultBodyLimit::max(MAX_INPUT * 3))
        .layer(middleware::from_fn_with_state(guard.clone(), guard::limit))
        .layer(cors)
        .route("/healthz", get(async || "ok"))
        .with_state(guard)
}

fn fail(status: StatusCode, message: impl Into<String>) -> Response {
    (status, Json(json!({"error": message.into()}))).into_response()
}

fn lang(v: Option<&str>) -> Lang {
    if v == Some("tr") { Lang::Tr } else { Lang::En }
}

fn reply(result: Result<Output, Failure>, plain: bool) -> Response {
    match result {
        Ok(out) if plain => ([(header::CONTENT_TYPE, "text/plain; charset=utf-8")], out.text).into_response(),
        Ok(out) => Json(out).into_response(),
        Err(Failure::Tool(e)) => fail(StatusCode::UNPROCESSABLE_ENTITY, e),
        Err(Failure::Busy) => fail(StatusCode::SERVICE_UNAVAILABLE, "server is busy, try again"),
        Err(Failure::Crashed) => {
            fail(StatusCode::INTERNAL_SERVER_ERROR, "the tool crashed; please report it")
        }
    }
}

async fn list(Query(q): Q) -> Json<Value> {
    let l = lang(q.get("lang").map(String::as_str));
    let found = q.get("q").map_or_else(|| tools().to_vec(), |q| search(q));
    Json(found.iter().map(|t| t.describe(l)).collect())
}

async fn describe(Path(id): Path<String>, Query(q): Q) -> Response {
    match find(&id) {
        Some(t) => Json(t.describe(lang(q.get("lang").map(String::as_str)))).into_response(),
        None => fail(StatusCode::NOT_FOUND, "no such tool; see /api/v1/tools"),
    }
}

/// İki biçim: JSON `{"input": ..., "params": {...}}` ya da ham gövde ve
/// `?ad=değer` ayarları. İkincisi `curl --data-binary @dosya` içindir ve
/// düz metin döner.
async fn run(
    State(guard): App,
    Path(id): Path<String>,
    Query(mut q): Q,
    headers: HeaderMap,
    body: Bytes,
) -> Response {
    let Some(tool) = find(&id) else {
        return fail(StatusCode::NOT_FOUND, "no such tool; see /api/v1/tools");
    };
    let is_json = headers
        .get(header::CONTENT_TYPE)
        .and_then(|v| v.to_str().ok())
        .is_some_and(|v| v.starts_with("application/json"));
    let parsed = if is_json {
        parse_body(&body)
            .and_then(|v| Ok((text(&v, "input")?, params_from_json(&v["params"])?, text(&v, "lang")?)))
    } else {
        let l = q.remove("lang").unwrap_or_default();
        String::from_utf8(body.into()).map(|s| (s, q, l)).map_err(|_| "body must be UTF-8 text".into())
    };
    match parsed {
        Ok((input, params, l)) => {
            let result = guard.run(lang(Some(&l)), move |env| tool.run(&input, &params, env)).await;
            reply(result, !is_json)
        }
        Err(e) => fail(StatusCode::BAD_REQUEST, e),
    }
}

fn parse_body(body: &[u8]) -> Result<Value, String> {
    if body.is_empty() {
        return Ok(json!({}));
    }
    let v: Value = serde_json::from_slice(body).map_err(|e| format!("invalid JSON body: {e}"))?;
    if v.is_object() { Ok(v) } else { Err("body must be a JSON object".into()) }
}

fn text(v: &Value, key: &str) -> Result<String, String> {
    match &v[key] {
        Value::Null => Ok(String::new()),
        Value::String(s) => Ok(s.clone()),
        _ => Err(format!("{key}: string expected")),
    }
}

/// `chain` bir ifade ("json | hash") ya da adım listesi olabilir.
pub fn steps(v: &Value, l: Lang) -> Result<Vec<chain::Step>, String> {
    match v {
        Value::String(s) => chain::parse(s, l),
        Value::Array(a) => a
            .iter()
            .map(|s| Ok(chain::Step { tool: text(s, "tool")?, params: params_from_json(&s["params"])? }))
            .collect(),
        _ => Err("chain: expected an expression or a list of steps".into()),
    }
}

async fn run_chain(State(guard): App, body: Bytes) -> Response {
    let parsed = parse_body(&body).and_then(|v| {
        let l = lang(v["lang"].as_str());
        Ok((steps(&v["chain"], l)?, text(&v, "input")?, l))
    });
    match parsed {
        Ok((steps, input, l)) => reply(guard.run(l, move |env| chain::run(&steps, &input, env)).await, false),
        Err(e) => fail(StatusCode::BAD_REQUEST, e),
    }
}

async fn run_detect(State(guard): App, body: Bytes) -> Response {
    let parsed = parse_body(&body).and_then(|v| Ok((text(&v, "input")?, lang(v["lang"].as_str()))));
    match parsed {
        Ok((input, l)) => match guard.run(l, move |env| Ok(detect::detect(&input, env.lang))).await {
            Ok(found) => Json(found).into_response(),
            Err(e) => reply(Err(e), false),
        },
        Err(e) => fail(StatusCode::BAD_REQUEST, e),
    }
}

fn openapi() -> Value {
    let op = |summary: &str, id: &str, schema: Value| {
        json!({"post": {
            "summary": summary,
            "operationId": id,
            "requestBody": {"required": true, "content": {"application/json": {"schema": schema}}},
            "responses": {
                "200": {"description": "Result", "content": {"application/json": {"schema": {"$ref": "#/components/schemas/Output"}}}},
                "422": {"description": "The tool rejected the input", "content": {"application/json": {"schema": {"$ref": "#/components/schemas/Error"}}}},
                "429": {"description": "Rate limited (120 requests per minute)"}
            }
        }})
    };
    let mut paths: Map<String, Value> = tools()
        .iter()
        .map(|t| (format!("/api/v1/tools/{}", t.id), op(t.summary.en, t.id, t.schema(Lang::En))))
        .collect();
    paths.insert(
        "/api/v1/chain".into(),
        op(
            "Run several tools, each feeding the next",
            "chain",
            json!({"type": "object", "required": ["chain"], "properties": {
                "chain": {"type": "string", "examples": ["codec mode=decode | json indent=2"]},
                "input": {"type": "string"}
            }}),
        ),
    );
    json!({
        "openapi": "3.1.0",
        "info": {"title": "Romlab Tools", "version": env!("CARGO_PKG_VERSION"), "description": "Every tool on tools.romlab.dev, over HTTP. No key needed."},
        "servers": [{"url": crate::origin()}],
        "paths": paths,
        "components": {"schemas": {
            "Output": {"type": "object", "required": ["text"], "properties": {
                "text": {"type": "string", "description": "Plain result; what flows through a chain"},
                "blocks": {"type": "array", "items": {"type": "object"}, "description": "Structured view of the same result"}
            }},
            "Error": {"type": "object", "properties": {"error": {"type": "string"}}}
        }}
    })
}
