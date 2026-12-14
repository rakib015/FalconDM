use crate::engine::DownloadManager;
use axum::{
    extract::State,
    response::Json,
    routing::{get, post},
    Router,
};
use serde::Deserialize;
use serde_json::{json, Value};
use std::collections::HashMap;
use tower_http::cors::{Any, CorsLayer};

#[derive(Deserialize)]
pub struct IncomingDownload {
    pub url: String,
    pub filename: Option<String>,
    pub format_id: Option<String>,
    #[serde(default)]
    pub page_title: Option<String>,
    #[serde(default)]
    pub headers: HashMap<String, String>,
}

async fn ping_handler() -> Json<Value> {
    Json(json!({
        "status": "ok",
        "app": "FalconDM",
        "name": "FalconDM",
        "version": env!("CARGO_PKG_VERSION"),
        "connected": true,
        "is_running": true
    }))
}

async fn download_post_handler(
    State(mgr): State<DownloadManager>,
    Json(payload): Json<IncomingDownload>,
) -> Json<Value> {
    if let Some(dir) = mgr.state_path.parent() {
        use std::io::Write;
        if let Ok(mut f) = std::fs::OpenOptions::new()
            .create(true)
            .append(true)
            .open(dir.join("bridge.log"))
        {
            let ts = std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .map(|d| d.as_secs())
                .unwrap_or(0);
            let _ = writeln!(f, "[{}] POST /download url={} filename={:?}", ts, payload.url, payload.filename);
        }
    }

    if mgr
        .prompt_incoming_download(
            payload.url.clone(),
            payload.filename.clone(),
            payload.format_id.clone(),
            payload.page_title.clone(),
            payload.headers.clone(),
        )
        .await
    {
        return Json(json!({ "success": true, "prompted": true }));
    }

    let auto_dir = mgr
        .suggested_dir_for_page(payload.page_title.as_deref(), payload.filename.as_deref())
        .await;
    match mgr
        .add_download(payload.url, payload.filename, auto_dir, None, payload.format_id, Some(payload.headers))
        .await
    {
        Ok(task) => {
            mgr.show_main_window().await;
            Json(json!({ "success": true, "task_id": task.task_id }))
        }
        Err(e) => Json(json!({ "success": false, "error": e })),
    }
}

async fn tasks_handler(State(mgr): State<DownloadManager>) -> Json<Value> {
    let list = mgr.list_tasks().await;
    Json(json!({ "tasks": list }))
}

async fn aria2_jsonrpc_handler(
    State(mgr): State<DownloadManager>,
    Json(req): Json<Value>,
) -> Json<Value> {
    let id = req.get("id").cloned().unwrap_or_else(|| json!("1"));
    let method = req.get("method").and_then(|v| v.as_str()).unwrap_or("");
    let params = req.get("params").and_then(|v| v.as_array()).cloned().unwrap_or_default();

    let result = match method {
        "aria2.getVersion" => json!({ "version": env!("CARGO_PKG_VERSION"), "enabledFeatures": ["HTTPS", "Multi-Segment", "FalconDM"] }),
        "aria2.addUri" => {
            let uris_idx = if params.first().and_then(|v| v.as_str()).map(|s| s.starts_with("token:")).unwrap_or(false) { 1 } else { 0 };
            let url = params
                .get(uris_idx)
                .and_then(|v| v.as_array())
                .and_then(|a| a.first())
                .and_then(|u| u.as_str())
                .unwrap_or("")
                .to_string();
            let opts = params.get(uris_idx + 1).and_then(|v| v.as_object());
            let out_name = opts.and_then(|o| o.get("out")).and_then(|v| v.as_str()).map(|s| s.to_string());
            let save_dir = opts.and_then(|o| o.get("dir")).and_then(|v| v.as_str()).map(|s| s.to_string());
            if url.is_empty() {
                return Json(json!({ "jsonrpc": "2.0", "id": id, "error": { "code": 1, "message": "Missing URI" } }));
            }
            match mgr.add_download(url, out_name, save_dir, None, None, None).await {
                Ok(task) => json!(task.task_id),
                Err(e) => return Json(json!({ "jsonrpc": "2.0", "id": id, "error": { "code": 1, "message": e } })),
            }
        }
        "aria2.pause" => {
            let gid = params.last().and_then(|v| v.as_str()).unwrap_or("");
            mgr.pause_task(gid).await;
            json!(gid)
        }
        "aria2.unpause" => {
            let gid = params.last().and_then(|v| v.as_str()).unwrap_or("");
            mgr.resume_task(gid).await;
            json!(gid)
        }
        "aria2.remove" => {
            let gid = params.last().and_then(|v| v.as_str()).unwrap_or("");
            mgr.remove_task(gid, false).await;
            json!(gid)
        }
        "aria2.tellActive" | "aria2.tellWaiting" | "aria2.tellStopped" => {
            let list = mgr.list_tasks().await;
            let mapped: Vec<Value> = list.into_iter().map(|t| {
                json!({
                    "gid": t.task_id,
                    "status": format!("{:?}", t.status).to_lowercase(),
                    "totalLength": t.file_size.to_string(),
                    "completedLength": t.downloaded_bytes.to_string(),
                    "downloadSpeed": (t.speed_bps as u64).to_string(),
                    "files": [{ "path": t.save_path, "uris": [{ "uri": t.url }] }]
                })
            }).collect();
            json!(mapped)
        }
        _ => json!("OK"),
    };

    Json(json!({ "jsonrpc": "2.0", "id": id, "result": result }))
}

pub async fn start_bridge_servers(mgr: DownloadManager) {
    let cors = CorsLayer::new()
        .allow_origin(Any)
        .allow_methods(Any)
        .allow_headers(Any);

    let app = Router::new()
        .route("/ping", get(ping_handler).post(ping_handler))
        .route("/status", get(ping_handler).post(ping_handler))
        .route("/api/ping", get(ping_handler).post(ping_handler))
        .route("/api/status", get(ping_handler).post(ping_handler))
        .route("/download", post(download_post_handler))
        .route("/api/download", post(download_post_handler))
        .route("/tasks", get(tasks_handler))
        .route("/jsonrpc", post(aria2_jsonrpc_handler))
        .layer(cors)
        .with_state(mgr);

    let app_compat = app.clone();
    let app_aria2 = app.clone();

    tokio::spawn(async move {
        if let Ok(listener) = tokio::net::TcpListener::bind("127.0.0.1:9666").await {
            let _ = axum::serve(listener, app).await;
        }
    });

    tokio::spawn(async move {
        if let Ok(listener) = tokio::net::TcpListener::bind("127.0.0.1:15151").await {
            let _ = axum::serve(listener, app_compat).await;
        }
    });

    tokio::spawn(async move {
        if let Ok(listener) = tokio::net::TcpListener::bind("127.0.0.1:6800").await {
            let _ = axum::serve(listener, app_aria2).await;
        }
    });
}
