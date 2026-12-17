use crate::engine::DownloadManager;
use axum::{
    extract::State,
    response::{Html, Json},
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
        .add_download(payload.url, payload.filename, auto_dir, None, payload.format_id, Some(payload.headers), None, None)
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

#[derive(Deserialize)]
pub struct RemoteAddPayload {
    pub url: String,
    pub filename: Option<String>,
    pub save_dir: Option<String>,
}

async fn api_add_handler(
    State(mgr): State<DownloadManager>,
    Json(payload): Json<RemoteAddPayload>,
) -> Json<Value> {
    match mgr
        .add_download(payload.url, payload.filename, payload.save_dir, None, None, None, None, None)
        .await
    {
        Ok(task) => Json(json!({ "success": true, "task_id": task.task_id })),
        Err(e) => Json(json!({ "success": false, "error": e })),
    }
}

#[derive(Deserialize)]
pub struct RemoteActionPayload {
    pub task_id: String,
    pub action: String,
}

async fn api_action_handler(
    State(mgr): State<DownloadManager>,
    Json(payload): Json<RemoteActionPayload>,
) -> Json<Value> {
    match payload.action.as_str() {
        "pause" => mgr.pause_task(&payload.task_id).await,
        "resume" => mgr.resume_task(&payload.task_id).await,
        "remove" => mgr.remove_task(&payload.task_id, false).await,
        other => return Json(json!({ "success": false, "error": format!("Unknown action: {}", other) })),
    }
    Json(json!({ "success": true }))
}

async fn remote_ui_handler() -> Html<String> {
    let ver = env!("CARGO_PKG_VERSION");
    Html(format!(
        r#"<!doctype html>
<html lang="en">
<head>
<meta charset="utf-8" />
<meta name="viewport" content="width=device-width,initial-scale=1" />
<title>FalconDM v{ver} Web Remote</title>
<style>
  * {{ box-sizing: border-box; font-family: -apple-system, BlinkMacSystemFont, "Segoe UI", sans-serif; }}
  body {{ margin: 0; padding: 16px; background: #0b1120; color: #f8fafc; }}
  .wrap {{ max-width: 720px; margin: 0 auto; display: flex; flex-direction: column; gap: 12px; }}
  .head {{ display: flex; justify-content: space-between; align-items: center; background: #111827; padding: 14px 16px; border-radius: 14px; border: 1px solid #1e293b; }}
  .pill {{ font-size: 12px; padding: 3px 10px; border-radius: 999px; background: rgba(56,189,248,0.16); color: #38bdf8; font-weight: 700; }}
  .add {{ display: flex; gap: 8px; }}
  input {{ flex: 1; padding: 10px 12px; border-radius: 10px; border: 1px solid #334155; background: #0f172a; color: #f8fafc; font-size: 14px; outline: none; }}
  button {{ border: 1px solid #334155; background: #1e293b; color: #f8fafc; padding: 8px 12px; border-radius: 10px; font-weight: 600; cursor: pointer; }}
  button.primary {{ background: #2563eb; border-color: #3b82f6; color: #fff; }}
  .card {{ background: #111827; border: 1px solid #1e293b; border-radius: 12px; padding: 12px; display: flex; flex-direction: column; gap: 8px; }}
  .row {{ display: flex; justify-content: space-between; align-items: center; gap: 8px; }}
  .name {{ font-weight: 700; font-size: 14px; word-break: break-word; }}
  .meta {{ font-size: 12px; color: #94a3b8; }}
  .bar {{ height: 6px; border-radius: 99px; background: #1e293b; overflow: hidden; }}
  .fill {{ height: 100%; background: linear-gradient(90deg,#2563eb,#38bdf8); }}
</style>
</head>
<body>
<div class="wrap">
  <div class="head">
    <div><strong>FalconDM v{ver}</strong> <span class="pill">Web Remote</span></div>
    <div id="stats" class="meta">Loading...</div>
  </div>
  <form class="add" onsubmit="return addUrl(event)">
    <input id="urlIn" placeholder="Paste HTTP, magnet, or video URL..." required />
    <button class="primary" type="submit">Download</button>
  </form>
  <div id="list" style="display:flex;flex-direction:column;gap:8px;"></div>
</div>
<script>
function fmtB(b){{if(!b||b<=0)return'0 B';const u=['B','KB','MB','GB'];let i=0;while(b>=1024&&i<u.length-1){{b/=1024;i++}}return b.toFixed(i?1:0)+' '+u[i]}}
async function act(id,action){{await fetch('/api/action',{{method:'POST',headers:{{'Content-Type':'application/json'}},body:JSON.stringify({{task_id:id,action}})}});refresh()}}
async function addUrl(e){{e.preventDefault();const el=document.getElementById('urlIn');const url=el.value.trim();if(!url)return false;el.value='';await fetch('/api/add',{{method:'POST',headers:{{'Content-Type':'application/json'}},body:JSON.stringify({{url}})}});refresh();return false}}
async function refresh(){{try{{const r=await fetch('/tasks');const d=await r.json();const t=d.tasks||[];let spd=0,actv=0,done=0;t.forEach(x=>{{if(x.status==='Downloading'){{actv++;spd+=x.speed_bps||0}}else if(x.status==='Completed')done++}});document.getElementById('stats').textContent=actv+' Active • '+done+' Done • '+fmtB(spd)+'/s';document.getElementById('list').innerHTML=t.slice(0,30).map(x=>`<div class="card"><div class="row"><div class="name">${{(x.filename||'Download').replace(/[<>&]/g,'')}}</div><span class="meta">${{x.status}}</span></div><div class="bar"><div class="fill" style="width:${{Math.min(100,x.progress_pct||0)}}%"></div></div><div class="row"><span class="meta">${{fmtB(x.downloaded_bytes)}} / ${{fmtB(x.file_size)}} (${{(x.progress_pct||0).toFixed(0)}}%)</span><div style="display:flex;gap:6px">${{x.status==='Downloading'?`<button onclick="act('${{x.task_id}}','pause')">Pause</button>`:`<button class="primary" onclick="act('${{x.task_id}}','resume')">Resume</button>`}}<button onclick="act('${{x.task_id}}','remove')">Remove</button></div></div></div>`).join('')||'<div class="meta">No downloads yet.</div>'}}catch(e){{}}}}
refresh();setInterval(refresh,1500);
</script>
</body>
</html>"#
    ))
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
            match mgr.add_download(url, out_name, save_dir, None, None, None, None, None).await {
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

    let lan_remote = mgr.settings.read().await.lan_remote_enabled;
    let app = Router::new()
        .route("/", get(remote_ui_handler))
        .route("/remote", get(remote_ui_handler))
        .route("/ping", get(ping_handler).post(ping_handler))
        .route("/status", get(ping_handler).post(ping_handler))
        .route("/api/ping", get(ping_handler).post(ping_handler))
        .route("/api/status", get(ping_handler).post(ping_handler))
        .route("/download", post(download_post_handler))
        .route("/api/download", post(download_post_handler))
        .route("/api/add", post(api_add_handler))
        .route("/api/action", post(api_action_handler))
        .route("/tasks", get(tasks_handler))
        .route("/jsonrpc", post(aria2_jsonrpc_handler))
        .layer(cors)
        .with_state(mgr);

    let app_compat = app.clone();
    let app_aria2 = app.clone();
    let bind_addr = if lan_remote { "0.0.0.0:9666" } else { "127.0.0.1:9666" };

    tokio::spawn(async move {
        if let Ok(listener) = tokio::net::TcpListener::bind(bind_addr).await {
            let _ = axum::serve(listener, app).await;
        } else if bind_addr != "127.0.0.1:9666" {
            if let Ok(listener) = tokio::net::TcpListener::bind("127.0.0.1:9666").await {
                let _ = axum::serve(listener, app).await;
            }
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
