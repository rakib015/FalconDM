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

    let auto_dir = mgr.suggested_dir_for_page(payload.page_title.as_deref()).await;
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
        .layer(cors)
        .with_state(mgr);

    let app_compat = app.clone();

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
}
