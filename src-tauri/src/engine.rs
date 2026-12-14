use crate::models::{
    detect_category, is_media_site, sanitize_filename, AppSettings, DownloadTask, MediaFormat,
    MediaProbeResult, Segment, TaskStatus,
};
use crate::resolvers::resolve_url;
use futures_util::StreamExt;
use md5::{Digest as Md5Digest, Md5};
use reqwest::header::{CONTENT_DISPOSITION, CONTENT_LENGTH, CONTENT_RANGE, RANGE};
use sha2::Sha256;
use std::collections::HashMap;
use std::fs::{self, File, OpenOptions};
use std::io::{BufReader, Read};
#[cfg(windows)]
use std::os::windows::fs::FileExt;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::Arc;

static YT_DLP_NO_CHECK_CERT: AtomicBool = AtomicBool::new(false);
static TOOL_INSTALL_LOCK: tokio::sync::Mutex<()> = tokio::sync::Mutex::const_new(());
pub const MEDIA_ENGINE_MISSING_MSG: &str = "Media engine is missing or blocked by antivirus. Click Repair.";
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};
use tauri::{AppHandle, Emitter, Manager};
use tokio::io::{AsyncBufReadExt, BufReader as AsyncBufReader};
use tokio::process::Command;
use tokio::sync::RwLock;
use uuid::Uuid;

#[derive(Clone)]
pub struct DownloadManager {
    pub tasks: Arc<RwLock<HashMap<String, DownloadTask>>>,
    pub cancel_flags: Arc<RwLock<HashMap<String, Arc<AtomicBool>>>>,
    pub settings: Arc<RwLock<AppSettings>>,
    pub client: reqwest::Client,
    pub insecure_client: reqwest::Client,
    pub state_path: PathBuf,
    pub settings_path: PathBuf,
    pub app_handle: Arc<RwLock<Option<AppHandle>>>,
    pub pending_prompts: Arc<RwLock<Vec<serde_json::Value>>>,
    pub speed_limit_kbps: Arc<AtomicU64>,
    pub rate_window_start_ms: Arc<AtomicU64>,
    pub rate_window_bytes: Arc<AtomicU64>,
}

impl DownloadManager {
    pub fn new() -> Self {
        let base_dir = dirs::data_local_dir()
            .unwrap_or_else(|| PathBuf::from("."))
            .join("FalconDM");
        let _ = fs::create_dir_all(&base_dir);
        let state_path = base_dir.join("downloads_v3.json");
        let settings_path = base_dir.join("settings_v3.json");

        let settings: AppSettings = fs::read_to_string(&settings_path)
            .ok()
            .and_then(|s| serde_json::from_str(&s).ok())
            .unwrap_or_default();

        let _ = fs::create_dir_all(&settings.default_download_dir);

        let mut loaded_tasks: HashMap<String, DownloadTask> = fs::read_to_string(&state_path)
            .ok()
            .and_then(|s| serde_json::from_str(&s).ok())
            .unwrap_or_default();

        for t in loaded_tasks.values_mut() {
            if t.status == TaskStatus::Downloading {
                t.status = TaskStatus::Paused;
                t.speed_bps = 0.0;
                t.eta_seconds = 0;
            }
        }

        let client = reqwest::Client::builder()
            .user_agent("Mozilla/5.0 (Windows NT 10.0; Win64; x64) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/131.0.0.0 Safari/537.36 FalconDM/3.0")
            .connect_timeout(Duration::from_secs(15))
            .build()
            .unwrap_or_else(|_| reqwest::Client::new());

        let insecure_client = reqwest::Client::builder()
            .user_agent("Mozilla/5.0 (Windows NT 10.0; Win64; x64) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/131.0.0.0 Safari/537.36 FalconDM/3.0")
            .connect_timeout(Duration::from_secs(15))
            .danger_accept_invalid_certs(true)
            .build()
            .unwrap_or_else(|_| client.clone());

        let initial_speed_limit = settings.speed_limit_kbps;
        Self {
            tasks: Arc::new(RwLock::new(loaded_tasks)),
            cancel_flags: Arc::new(RwLock::new(HashMap::new())),
            settings: Arc::new(RwLock::new(settings)),
            client,
            insecure_client,
            state_path,
            settings_path,
            app_handle: Arc::new(RwLock::new(None)),
            pending_prompts: Arc::new(RwLock::new(Vec::new())),
            speed_limit_kbps: Arc::new(AtomicU64::new(initial_speed_limit)),
            rate_window_start_ms: Arc::new(AtomicU64::new(0)),
            rate_window_bytes: Arc::new(AtomicU64::new(0)),
        }
    }

    pub async fn set_app_handle(&self, handle: AppHandle) {
        *self.app_handle.write().await = Some(handle);
    }

    pub async fn emit_tasks(&self) {
        if let Some(handle) = self.app_handle.read().await.as_ref() {
            if handle.webview_windows().is_empty() {
                return;
            }
            let list = self.list_tasks().await;
            let _ = handle.emit("tasks-updated", list);
        }
    }

    pub async fn show_main_window(&self) {
        if let Some(handle) = self.app_handle.read().await.as_ref() {
            crate::open_main_window(handle);
        }
    }

    pub fn sanitize_folder_component(raw: &str) -> String {
        let mut clean: String = raw
            .chars()
            .map(|c| {
                if matches!(c, '<' | '>' | ':' | '"' | '/' | '\\' | '|' | '?' | '*') || c.is_control() {
                    '_'
                } else {
                    c
                }
            })
            .collect();
        clean = clean.split_whitespace().collect::<Vec<_>>().join(" ");
        clean = clean.trim_matches(|c| c == '.' || c == ' ' || c == '_').to_string();
        if clean.len() > 64 {
            clean = clean.chars().take(64).collect::<String>().trim().to_string();
        }
        let lower = clean.to_lowercase();
        if clean.len() < 2
            || matches!(
                lower.as_str(),
                "new tab" | "untitled" | "about:blank" | "download" | "index" | "home"
            )
        {
            return String::new();
        }
        clean
    }

    fn strip_filename_ext(filename: &str) -> &str {
        if let Some(dot) = filename.rfind('.') {
            let ext = &filename[dot + 1..];
            if !ext.is_empty() && ext.len() <= 8 && ext.chars().all(|c| c.is_ascii_alphanumeric()) {
                return &filename[..dot];
            }
        }
        filename
    }

    fn normalize_for_similarity(s: &str) -> String {
        s.chars()
            .filter(|c| c.is_alphanumeric())
            .flat_map(|c| c.to_lowercase())
            .collect()
    }

    pub fn is_page_title_similar_to_filename(page_title: &str, filename: &str) -> bool {
        let norm_title = Self::normalize_for_similarity(page_title);
        let stem = Self::strip_filename_ext(filename.trim());
        let norm_file = Self::normalize_for_similarity(stem);
        if norm_title.is_empty() || norm_file.is_empty() {
            return false;
        }
        if norm_title.contains(&norm_file) || norm_file.contains(&norm_title) {
            return true;
        }
        if norm_title.chars().count() >= 24 && norm_file.chars().count() >= 24 {
            return norm_title.chars().take(24).eq(norm_file.chars().take(24));
        }
        false
    }

    pub async fn suggested_dir_for_page(
        &self,
        page_title: Option<&str>,
        filename: Option<&str>,
    ) -> Option<String> {
        let s = self.settings.read().await;
        if !s.auto_folder_by_page_title {
            return None;
        }
        let raw_title = page_title?;
        let folder_name = Self::sanitize_folder_component(raw_title);
        if folder_name.is_empty() {
            return None;
        }
        if let Some(fname) = filename.map(str::trim).filter(|f| !f.is_empty()) {
            if Self::is_page_title_similar_to_filename(&folder_name, fname)
                || Self::is_page_title_similar_to_filename(raw_title, fname)
            {
                return None;
            }
        }
        let full = PathBuf::from(&s.default_download_dir).join(folder_name);
        Some(full.to_string_lossy().to_string())
    }

    pub async fn prompt_incoming_download(
        &self,
        url: String,
        filename: Option<String>,
        format_id: Option<String>,
        page_title: Option<String>,
        headers: HashMap<String, String>,
    ) -> bool {
        let is_media = is_media_site(&url)
            || format_id.as_ref().map(|f| !f.trim().is_empty()).unwrap_or(false);
        let suggested_dir = self
            .suggested_dir_for_page(page_title.as_deref(), filename.as_deref())
            .await
            .unwrap_or_default();
        let clean_title = if suggested_dir.is_empty() {
            String::new()
        } else {
            page_title
                .as_deref()
                .map(Self::sanitize_folder_component)
                .unwrap_or_default()
        };
        let payload = serde_json::json!({
            "url": url,
            "filename": filename.unwrap_or_default(),
            "format_id": format_id.unwrap_or_default(),
            "is_media": is_media,
            "page_title": clean_title,
            "suggested_dir": suggested_dir,
            "headers": headers,
        });
        let mut q = self.pending_prompts.write().await;
        if !q.iter().any(|item| item.get("url").and_then(|v| v.as_str()) == Some(payload["url"].as_str().unwrap_or(""))) {
            q.push(payload.clone());
        }
        drop(q);

        if let Some(handle) = self.app_handle.read().await.as_ref() {
            if let Some(win) = handle.get_webview_window("popup") {
                let _ = handle.emit_to("popup", "incoming-download", payload);
                let _ = win.unminimize();
                let _ = win.show();
                let _ = win.set_always_on_top(true);
                let _ = win.set_focus();
                let _ = win.set_always_on_top(false);
            } else if let Ok(win) = tauri::WebviewWindowBuilder::new(
                handle,
                "popup",
                tauri::WebviewUrl::App("index.html?mode=popup".into()),
            )
            .title("FalconDM Download")
            .inner_size(540.0, 440.0)
            .resizable(false)
            .decorations(false)
            .transparent(true)
            .center()
            .build()
            {
                #[cfg(target_os = "windows")]
                {
                    let is_dark = self.settings.read().await.theme_mode != "light";
                    if window_vibrancy::apply_mica(&win, Some(is_dark)).is_err() {
                        let _ = window_vibrancy::apply_acrylic(
                            &win,
                            Some(if is_dark { (18, 22, 34, 200) } else { (245, 247, 252, 210) }),
                        );
                    }
                }
                let _ = win.set_always_on_top(true);
                let _ = win.set_focus();
                let _ = win.set_always_on_top(false);
            }
            return true;
        }
        false
    }

    pub async fn take_pending_prompts(&self) -> Vec<serde_json::Value> {
        let mut q = self.pending_prompts.write().await;
        std::mem::take(&mut *q)
    }

    pub async fn save_state(&self) {
        let tasks = self.tasks.read().await;
        if let Ok(json) = serde_json::to_string_pretty(&*tasks) {
            let _ = fs::write(&self.state_path, json);
        }
    }

    pub async fn save_settings(&self, new_settings: AppSettings) {
        let _ = fs::create_dir_all(&new_settings.default_download_dir);
        self.speed_limit_kbps.store(new_settings.speed_limit_kbps, Ordering::Relaxed);
        if let Ok(json) = serde_json::to_string_pretty(&new_settings) {
            let _ = fs::write(&self.settings_path, json);
        }
        *self.settings.write().await = new_settings;
        let mgr_p = self.clone();
        tokio::spawn(async move {
            mgr_p.promote_queued_tasks().await;
        });
    }

    pub async fn list_tasks(&self) -> Vec<DownloadTask> {
        let map = self.tasks.read().await;
        let mut list: Vec<DownloadTask> = map.values().cloned().collect();
        list.sort_by(|a, b| b.created_at.cmp(&a.created_at));
        list
    }

    pub async fn add_download(
        &self,
        raw_url: String,
        custom_filename: Option<String>,
        custom_dir: Option<String>,
        connections: Option<usize>,
        format_id: Option<String>,
        headers: Option<HashMap<String, String>>,
    ) -> Result<DownloadTask, String> {
        let settings = self.settings.read().await.clone();
        let resolved = resolve_url(
            &raw_url,
            settings.github_acceleration_enabled,
            settings.huggingface_acceleration_enabled,
        );

        let url_name = Self::extract_filename_from_url(&resolved.resolved_url);
        let initial_name = custom_filename
            .map(|s| s.trim().to_string())
            .filter(|s| !s.is_empty())
            .map(|s| {
                let has_ext = Path::new(&s).extension().is_some();
                if !has_ext && Path::new(&url_name).extension().is_some() && url_name != "download.bin" {
                    url_name.clone()
                } else {
                    s
                }
            })
            .unwrap_or(url_name);
        let clean_name = sanitize_filename(&initial_name);
        let category = detect_category(&clean_name, &resolved.resolved_url);

        let target_dir = custom_dir
            .filter(|s| !s.trim().is_empty())
            .unwrap_or_else(|| settings.default_download_dir.clone());
        let _ = fs::create_dir_all(&target_dir);

        let (clean_name, save_path_buf) = Self::unique_save_path(Path::new(&target_dir), &clean_name);
        let save_path = save_path_buf.to_string_lossy().to_string();

        let task_id = Uuid::new_v4().to_string();
        let now = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map(|d| d.as_secs())
            .unwrap_or(0);

        let active_count = self
            .tasks
            .read()
            .await
            .values()
            .filter(|t| t.status == TaskStatus::Downloading)
            .count();
        let should_queue = settings.max_concurrent_tasks > 0 && active_count >= settings.max_concurrent_tasks;

        let task = DownloadTask {
            task_id: task_id.clone(),
            url: resolved.resolved_url,
            original_url: raw_url,
            mirrors: resolved.mirrors,
            filename: clean_name,
            save_path,
            category,
            file_size: 0,
            downloaded_bytes: 0,
            progress_pct: 0.0,
            speed_bps: 0.0,
            eta_seconds: 0,
            status: if should_queue { TaskStatus::Queued } else { TaskStatus::Downloading },
            error_message: String::new(),
            num_connections: connections.unwrap_or(settings.default_threads).clamp(1, 32),
            latency_ms: 0,
            resumable: false,
            format_id: format_id.unwrap_or_default(),
            sha256: String::new(),
            md5: String::new(),
            segments: Vec::new(),
            headers: headers.unwrap_or_default(),
            created_at: now,
        };

        self.tasks.write().await.insert(task_id.clone(), task.clone());
        self.save_state().await;
        self.emit_tasks().await;

        if !should_queue {
            let mgr = self.clone();
            let tid = task_id.clone();
            tokio::spawn(async move {
                mgr.run_task(tid).await;
            });
        }

        Ok(task)
    }

    pub async fn pause_task(&self, task_id: &str) {
        if let Some(flag) = self.cancel_flags.read().await.get(task_id) {
            flag.store(true, Ordering::SeqCst);
        }
        if let Some(t) = self.tasks.write().await.get_mut(task_id) {
            if t.status == TaskStatus::Downloading || t.status == TaskStatus::Queued {
                t.status = TaskStatus::Paused;
                t.speed_bps = 0.0;
                t.eta_seconds = 0;
            }
        }
        self.save_state().await;
        self.emit_tasks().await;
        self.promote_queued_tasks().await;
    }

    pub async fn resume_task(&self, task_id: &str) {
        let max_conc = self.settings.read().await.max_concurrent_tasks;
        let outcome = {
            let mut map = self.tasks.write().await;
            let active = map.values().filter(|t| t.status == TaskStatus::Downloading).count();
            if let Some(t) = map.get_mut(task_id) {
                if t.status != TaskStatus::Completed && t.status != TaskStatus::Downloading {
                    t.error_message.clear();
                    if max_conc > 0 && active >= max_conc {
                        t.status = TaskStatus::Queued;
                        2 // queued
                    } else {
                        t.status = TaskStatus::Downloading;
                        1 // start now
                    }
                } else {
                    0
                }
            } else {
                0
            }
        };
        if outcome > 0 {
            self.save_state().await;
            self.emit_tasks().await;
            if outcome == 1 {
                let mgr = self.clone();
                let tid = task_id.to_string();
                tokio::spawn(async move {
                    mgr.run_task(tid).await;
                });
            }
        }
    }

    pub async fn remove_task(&self, task_id: &str, delete_file: bool) {
        if let Some(flag) = self.cancel_flags.read().await.get(task_id) {
            flag.store(true, Ordering::SeqCst);
        }
        let removed = self.tasks.write().await.remove(task_id);
        self.cancel_flags.write().await.remove(task_id);
        if delete_file {
            if let Some(t) = removed {
                let _ = fs::remove_file(&t.save_path);
            }
        }
        self.save_state().await;
        self.emit_tasks().await;
        self.promote_queued_tasks().await;
    }

    fn run_task_boxed(&self, task_id: String) -> std::pin::Pin<Box<dyn std::future::Future<Output = ()> + Send>> {
        let mgr = self.clone();
        Box::pin(async move {
            mgr.run_task(task_id).await;
        })
    }

    pub async fn promote_queued_tasks(&self) {
        let max_conc = self.settings.read().await.max_concurrent_tasks;
        loop {
            let next_id = {
                let mut map = self.tasks.write().await;
                let active = map.values().filter(|t| t.status == TaskStatus::Downloading).count();
                if max_conc > 0 && active >= max_conc {
                    None
                } else {
                    let oldest_id = map
                        .values()
                        .filter(|t| t.status == TaskStatus::Queued)
                        .min_by_key(|t| t.created_at)
                        .map(|t| t.task_id.clone());
                    if let Some(ref id) = oldest_id {
                        if let Some(t) = map.get_mut(id) {
                            t.status = TaskStatus::Downloading;
                            t.error_message.clear();
                        }
                    }
                    oldest_id
                }
            };
            match next_id {
                Some(tid) => {
                    self.save_state().await;
                    self.emit_tasks().await;
                    let mgr = self.clone();
                    tokio::spawn(mgr.run_task_boxed(tid));
                }
                None => break,
            }
        }
    }

    pub async fn pause_all(&self) {
        let ids: Vec<String> = self.tasks.read().await.keys().cloned().collect();
        for id in ids {
            self.pause_task(&id).await;
        }
    }

    pub async fn resume_all(&self) {
        let ids: Vec<String> = self.tasks.read().await.keys().cloned().collect();
        for id in ids {
            self.resume_task(&id).await;
        }
    }

    pub async fn clear_by_status(&self, target: TaskStatus) -> usize {
        let mut map = self.tasks.write().await;
        let before = map.len();
        map.retain(|_, t| t.status != target);
        let removed = before.saturating_sub(map.len());
        drop(map);
        if removed > 0 {
            self.save_state().await;
            self.emit_tasks().await;
        }
        removed
    }

    async fn run_task(&self, task_id: String) {
        let stop_flag = Arc::new(AtomicBool::new(false));
        self.cancel_flags.write().await.insert(task_id.clone(), stop_flag.clone());

        let task_snapshot = match self.tasks.read().await.get(&task_id).cloned() {
            Some(t) => t,
            None => return,
        };

        // Check if media site or explicit yt-dlp format
        if is_media_site(&task_snapshot.original_url) || !task_snapshot.format_id.is_empty() {
            self.run_media_task(task_id, task_snapshot, stop_flag).await;
            return;
        }

        // Probe HTTP target (try primary + mirrors)
        let mut candidate_urls = vec![task_snapshot.url.clone()];
        candidate_urls.extend(task_snapshot.mirrors.clone());

        let mut active_url = task_snapshot.url.clone();
        let mut probed_size = task_snapshot.file_size;
        let mut probed_resumable = task_snapshot.resumable;
        let mut probed_name: Option<String> = None;
        let mut probed_latency = 0u64;
        let mut probe_ok = false;
        let mut use_insecure_tls = false;
        let mut last_probe_err = String::new();

        let http_client = self.build_http_client(false).await;
        let insecure_http_client = self.build_http_client(true).await;

        for cand in &candidate_urls {
            if stop_flag.load(Ordering::SeqCst) {
                return;
            }
            match self.probe_url_with_client(&http_client, cand, &task_snapshot.headers).await {
                Ok((sz, res, fname, lat)) => {
                    active_url = cand.clone();
                    if sz > 0 {
                        probed_size = sz;
                    }
                    probed_resumable = res;
                    if let Some(f) = fname {
                        if !f.is_empty() {
                            probed_name = Some(sanitize_filename(&f));
                        }
                    }
                    probed_latency = lat;
                    probe_ok = true;
                    break;
                }
                Err(e) => {
                    last_probe_err = e.clone();
                    let lower_e = e.to_lowercase();
                    if lower_e.contains("certificate") || lower_e.contains("tls") || lower_e.contains("issuer") || lower_e.contains("handshake") {
                        if let Ok((sz, res, fname, lat)) = self.probe_url_with_client(&insecure_http_client, cand, &task_snapshot.headers).await {
                            active_url = cand.clone();
                            if sz > 0 {
                                probed_size = sz;
                            }
                            probed_resumable = res;
                            if let Some(f) = fname {
                                if !f.is_empty() {
                                    probed_name = Some(sanitize_filename(&f));
                                }
                            }
                            probed_latency = lat;
                            probe_ok = true;
                            use_insecure_tls = true;
                            break;
                        }
                    }
                }
            }
        }

        if !probe_ok {
            if let Some(t) = self.tasks.write().await.get_mut(&task_id) {
                t.status = TaskStatus::Error;
                t.error_message = if last_probe_err.is_empty() {
                    "Unable to reach host or all mirrors failed.".to_string()
                } else {
                    last_probe_err
                };
            }
            self.save_state().await;
            self.emit_tasks().await;
            return;
        }

        // Initialize segments if empty
        let settings = self.settings.read().await.clone();
        let mut final_conns = task_snapshot.num_connections;
        if settings.auto_speed_optimizer && probed_size > 0 {
            if probed_size < 1024 * 1024 || !probed_resumable {
                final_conns = 1;
            } else if probed_latency < 80 && probed_size > 20 * 1024 * 1024 {
                final_conns = final_conns.max(16).min(32);
            }
        }
        if !probed_resumable || probed_size == 0 {
            final_conns = 1;
        }

        let save_path = {
            let mut map = self.tasks.write().await;
            let t = match map.get_mut(&task_id) {
                Some(t) => t,
                None => return,
            };
            t.url = active_url.clone();
            t.file_size = probed_size;
            t.resumable = probed_resumable;
            t.latency_ms = probed_latency;
            t.num_connections = final_conns;
            if let Some(pname) = probed_name {
                let no_ext = Path::new(&t.filename).extension().is_none();
                let is_generic = no_ext || t.filename == "download.bin" || t.filename == "file" || t.filename.len() > 80;
                if is_generic {
                    let parent = Path::new(&t.save_path).parent().unwrap_or_else(|| Path::new(".")).to_path_buf();
                    let (unique_name, unique_path) = Self::unique_save_path(&parent, &pname);
                    t.filename = unique_name;
                    t.category = detect_category(&t.filename, &t.url);
                    t.save_path = unique_path.to_string_lossy().to_string();
                }
            }
            if t.segments.is_empty() {
                if probed_size > 0 && final_conns > 1 {
                    let chunk = probed_size / final_conns as u64;
                    let mut segs = Vec::new();
                    for i in 0..final_conns {
                        let start = i as u64 * chunk;
                        let end = if i == final_conns - 1 {
                            probed_size - 1
                        } else {
                            (i as u64 + 1) * chunk - 1
                        };
                        segs.push(Segment {
                            index: i,
                            start,
                            end,
                            current: start,
                            status: "pending".to_string(),
                        });
                    }
                    t.segments = segs;
                } else {
                    let end = if probed_size > 0 { probed_size - 1 } else { 0 };
                    t.segments = vec![Segment {
                        index: 0,
                        start: 0,
                        end,
                        current: 0,
                        status: "pending".to_string(),
                    }];
                }
            }
            t.save_path.clone()
        };

            let parent = Path::new(&save_path).parent().unwrap_or_else(|| Path::new("."));
            if let Some(free_bytes) = Self::available_disk_space(parent) {
                if probed_size > 0 && free_bytes < probed_size {
                    if let Some(t) = self.tasks.write().await.get_mut(&task_id) {
                        t.status = TaskStatus::Error;
                        t.error_message = format!(
                            "Insufficient disk space ({:.1} MB free, {:.1} MB needed)",
                            free_bytes as f64 / (1024.0 * 1024.0),
                            probed_size as f64 / (1024.0 * 1024.0)
                        );
                    }
                    self.save_state().await;
                    self.emit_tasks().await;
                    self.cancel_flags.write().await.remove(&task_id);
                    return;
                }
            }

        // Pre-allocate output file without blocking the async runtime
        self.emit_tasks().await;
        let sp_clone = save_path.clone();
        let file_open_res = tokio::task::spawn_blocking(move || -> std::io::Result<File> {
            let f = OpenOptions::new().create(true).write(true).read(true).open(&sp_clone)?;
            if probed_size > 0 {
                let _ = f.set_len(probed_size);
            }
            Ok(f)
        })
        .await
        .map_err(|e| std::io::Error::new(std::io::ErrorKind::Other, e.to_string()))
        .and_then(|r| r);

        if let Ok(file) = file_open_res {
            let file_arc = Arc::new(file);

            let seg_list = {
                self.tasks.read().await.get(&task_id).map(|t| t.segments.clone()).unwrap_or_default()
            };
            let seg_progress: Vec<Arc<AtomicU64>> = seg_list
                .iter()
                .map(|s| Arc::new(AtomicU64::new(s.current)))
                .collect();

            let mut handles = Vec::new();
            for seg in seg_list {
                if seg.status == "completed" || (probed_size > 0 && seg.current > seg.end) {
                    continue;
                }
                let client = if use_insecure_tls { insecure_http_client.clone() } else { http_client.clone() };
                let url = active_url.clone();
                let file_ref = file_arc.clone();
                let tasks_ref = self.tasks.clone();
                let tid = task_id.clone();
                let flag = stop_flag.clone();
                let multi = probed_resumable && probed_size > 0 && final_conns > 1;
                let atomic_cur = seg_progress[seg.index].clone();
                let req_headers = task_snapshot.headers.clone();
                let limit_ref = self.speed_limit_kbps.clone();
                let win_start_ref = self.rate_window_start_ms.clone();
                let win_bytes_ref = self.rate_window_bytes.clone();

                let h = tokio::spawn(async move {
                    Self::download_segment(
                        client,
                        url,
                        file_ref,
                        tasks_ref,
                        tid,
                        seg,
                        multi,
                        flag,
                        atomic_cur,
                        req_headers,
                        limit_ref,
                        win_start_ref,
                        win_bytes_ref,
                    )
                    .await;
                });
                handles.push(h);
            }

            // Lock-free progress & speed monitor loop (200ms cadence)
            let mut last_bytes = self.tasks.read().await.get(&task_id).map(|t| t.downloaded_bytes).unwrap_or(0);
            let mut last_tick = Instant::now();
            let mut smooth_speed = 0.0_f64;
            loop {
                tokio::time::sleep(Duration::from_millis(200)).await;
                if stop_flag.load(Ordering::SeqCst) {
                    break;
                }

                let now = Instant::now();
                let dt = now.duration_since(last_tick).as_secs_f64().max(0.05);
                let mut done = false;
                let mut errored = false;

                {
                    let mut map = self.tasks.write().await;
                    if let Some(t) = map.get_mut(&task_id) {
                        for (i, s) in t.segments.iter_mut().enumerate() {
                            if let Some(atom) = seg_progress.get(i) {
                                let cur = atom.load(Ordering::Relaxed);
                                if cur > s.current {
                                    s.current = cur;
                                }
                            }
                        }
                        let total_dl: u64 = t.segments.iter().map(|s| s.downloaded_bytes()).sum();
                        let delta = total_dl.saturating_sub(last_bytes);
                        let inst_speed = delta as f64 / dt;
                        smooth_speed = if smooth_speed > 0.0 {
                            smooth_speed * 0.35 + inst_speed * 0.65
                        } else {
                            inst_speed
                        };
                        last_bytes = total_dl;
                        last_tick = now;

                        t.downloaded_bytes = total_dl;
                        t.speed_bps = smooth_speed;
                        if t.file_size > 0 {
                            t.progress_pct = ((total_dl as f64 / t.file_size as f64) * 100.0).min(100.0);
                            if smooth_speed > 0.0 {
                                t.eta_seconds = ((t.file_size.saturating_sub(total_dl)) as f64 / smooth_speed) as u64;
                            } else {
                                t.eta_seconds = 0;
                            }
                        }

                        let all_completed = !t.segments.is_empty() && t.segments.iter().all(|s| s.status == "completed");
                        let any_active = t.segments.iter().any(|s| {
                            s.status == "downloading" || s.status == "pending" || s.status == "retrying"
                        });
                        let any_err = t.segments.iter().any(|s| s.status == "error");

                        if all_completed {
                            t.status = TaskStatus::Completed;
                            t.progress_pct = 100.0;
                            t.speed_bps = 0.0;
                            t.eta_seconds = 0;
                            done = true;
                        } else if !any_active && any_err {
                            t.status = TaskStatus::Error;
                            t.speed_bps = 0.0;
                            errored = true;
                        }
                    } else {
                        break;
                    }
                }

                self.emit_tasks().await;
                if done || errored {
                    self.save_state().await;
                    break;
                }
            }

            for h in handles {
                let _ = h.await;
            }
            self.cancel_flags.write().await.remove(&task_id);
            let is_completed = self
                .tasks
                .read()
                .await
                .get(&task_id)
                .map(|t| t.status == TaskStatus::Completed)
                .unwrap_or(false);
            if is_completed {
                self.handle_task_finished(&task_id).await;
            }
        } else {
            if let Some(t) = self.tasks.write().await.get_mut(&task_id) {
                t.status = TaskStatus::Error;
                t.error_message = format!("Cannot open file for writing: {}", save_path);
            }
            self.save_state().await;
            self.emit_tasks().await;
        }
    }

    async fn download_segment(
        client: reqwest::Client,
        url: String,
        file: Arc<File>,
        tasks: Arc<RwLock<HashMap<String, DownloadTask>>>,
        task_id: String,
        mut seg: Segment,
        use_range: bool,
        stop_flag: Arc<AtomicBool>,
        seg_atomic: Arc<AtomicU64>,
        req_headers: HashMap<String, String>,
        speed_limit_kbps: Arc<AtomicU64>,
        rate_window_start_ms: Arc<AtomicU64>,
        rate_window_bytes: Arc<AtomicU64>,
    ) {
        const MAX_SEGMENT_RETRIES: u32 = 4;

        for attempt in 0..=MAX_SEGMENT_RETRIES {
            if stop_flag.load(Ordering::SeqCst) {
                if let Some(t) = tasks.write().await.get_mut(&task_id) {
                    if let Some(s) = t.segments.get_mut(seg.index) {
                        s.status = "paused".to_string();
                    }
                }
                return;
            }

            if let Some(t) = tasks.write().await.get_mut(&task_id) {
                if let Some(s) = t.segments.get_mut(seg.index) {
                    s.status = "downloading".to_string();
                }
            }

            let mut req = client.get(&url);
            for (k, v) in &req_headers {
                let kl = k.to_lowercase();
                if !v.trim().is_empty()
                    && !kl.starts_with("sec-")
                    && kl != "origin"
                    && kl != "host"
                    && kl != "content-length"
                    && kl != "range"
                {
                    req = req.header(k.as_str(), v.as_str());
                }
            }
            if use_range {
                req = req.header(RANGE, format!("bytes={}-{}", seg.current, seg.end));
            } else {
                seg.current = 0;
                seg_atomic.store(0, Ordering::Relaxed);
            }

            let retry_reason: String;
            match req.send().await {
                Ok(resp) if resp.status().is_success() => {
                    if !use_range {
                        if let Some(cl) = resp.content_length() {
                            if cl > 0 {
                                if let Some(t) = tasks.write().await.get_mut(&task_id) {
                                    if t.file_size == 0 {
                                        t.file_size = cl;
                                        if let Some(s) = t.segments.get_mut(seg.index) {
                                            s.end = cl.saturating_sub(1);
                                        }
                                    }
                                }
                            }
                        }
                    }
                    if use_range && resp.status().as_u16() == 200 {
                        if seg.index > 0 {
                            if let Some(t) = tasks.write().await.get_mut(&task_id) {
                                t.error_message = "Server ignored Range header on segmented download.".to_string();
                                if let Some(s) = t.segments.get_mut(seg.index) {
                                    s.status = "error".to_string();
                                }
                            }
                            return;
                        }
                        seg.current = 0;
                        seg_atomic.store(0, Ordering::Relaxed);
                    }
                    let mut stream = resp.bytes_stream();
                    let mut stream_err: Option<String> = None;
                    while let Some(item) = stream.next().await {
                        if stop_flag.load(Ordering::SeqCst) {
                            if let Some(t) = tasks.write().await.get_mut(&task_id) {
                                if let Some(s) = t.segments.get_mut(seg.index) {
                                    s.status = "paused".to_string();
                                }
                            }
                            return;
                        }
                        match item {
                            Ok(bytes) => {
                                let offset = seg.current;
                                let mut slice = bytes.as_ref();
                                if use_range && seg.end >= seg.current {
                                    let max_write = (seg.end - seg.current + 1) as usize;
                                    if slice.len() > max_write {
                                        slice = &slice[..max_write];
                                    }
                                }
                                #[cfg(windows)]
                                let write_res = file.seek_write(slice, offset);
                                #[cfg(not(windows))]
                                let write_res: std::io::Result<usize> = Ok(slice.len());

                                match write_res {
                                    Ok(written) => {
                                        seg.current += written as u64;
                                        seg_atomic.store(seg.current, Ordering::Relaxed);
                                        if use_range && seg.current > seg.end {
                                            break;
                                        }
                                        let limit_kbps = speed_limit_kbps.load(Ordering::Relaxed);
                                        if limit_kbps > 0 {
                                            let budget = ((limit_kbps * 1024) / 4).max(4096);
                                            let now_ms = SystemTime::now()
                                                .duration_since(UNIX_EPOCH)
                                                .map(|d| d.as_millis() as u64)
                                                .unwrap_or(0);
                                            let win_start = rate_window_start_ms.load(Ordering::Relaxed);
                                            if now_ms.saturating_sub(win_start) >= 250 {
                                                rate_window_start_ms.store(now_ms, Ordering::Relaxed);
                                                rate_window_bytes.store(written as u64, Ordering::Relaxed);
                                            } else {
                                                let used = rate_window_bytes.fetch_add(written as u64, Ordering::Relaxed) + written as u64;
                                                if used > budget && !stop_flag.load(Ordering::SeqCst) {
                                                    let rem_ms = 250u64.saturating_sub(now_ms.saturating_sub(win_start)).clamp(15, 250);
                                                    tokio::time::sleep(Duration::from_millis(rem_ms)).await;
                                                }
                                            }
                                        }
                                    }
                                    Err(e) => {
                                        if let Some(t) = tasks.write().await.get_mut(&task_id) {
                                            t.error_message = format!("Disk write failed: {}", e);
                                            if let Some(s) = t.segments.get_mut(seg.index) {
                                                s.status = "error".to_string();
                                            }
                                        }
                                        return;
                                    }
                                }
                            }
                            Err(e) => {
                                stream_err = Some(e.to_string());
                                break;
                            }
                        }
                    }

                    if let Some(err_msg) = stream_err {
                        retry_reason = err_msg;
                    } else {
                        if let Some(t) = tasks.write().await.get_mut(&task_id) {
                            if !use_range && t.file_size == 0 {
                                t.file_size = seg.current;
                                if let Some(s) = t.segments.get_mut(seg.index) {
                                    s.end = seg.current.saturating_sub(1);
                                }
                            }
                            if t.error_message.starts_with("Retrying segment") {
                                t.error_message.clear();
                            }
                            if let Some(s) = t.segments.get_mut(seg.index) {
                                s.current = seg.current;
                                s.status = "completed".to_string();
                            }
                        }
                        return;
                    }
                }
                Ok(resp) => {
                    let code = resp.status();
                    let code_u16 = code.as_u16();
                    let is_retryable = code_u16 == 408 || code_u16 == 429 || code.is_server_error();
                    if !is_retryable {
                        if let Some(t) = tasks.write().await.get_mut(&task_id) {
                            t.error_message = format!("HTTP {}", code);
                            if let Some(s) = t.segments.get_mut(seg.index) {
                                s.status = "error".to_string();
                            }
                        }
                        return;
                    }
                    retry_reason = format!("HTTP {}", code);
                }
                Err(e) => {
                    retry_reason = e.to_string();
                }
            }

            if attempt < MAX_SEGMENT_RETRIES {
                let backoff_secs = 1u64 << attempt;
                if let Some(t) = tasks.write().await.get_mut(&task_id) {
                    t.error_message = format!(
                        "Retrying segment #{} ({}/{}) in {}s: {}",
                        seg.index + 1,
                        attempt + 1,
                        MAX_SEGMENT_RETRIES,
                        backoff_secs,
                        retry_reason
                    );
                    if let Some(s) = t.segments.get_mut(seg.index) {
                        s.current = seg.current;
                        s.status = "retrying".to_string();
                    }
                }
                for _ in 0..(backoff_secs * 10) {
                    if stop_flag.load(Ordering::SeqCst) {
                        if let Some(t) = tasks.write().await.get_mut(&task_id) {
                            if let Some(s) = t.segments.get_mut(seg.index) {
                                s.status = "paused".to_string();
                            }
                        }
                        return;
                    }
                    tokio::time::sleep(Duration::from_millis(100)).await;
                }
            } else {
                if let Some(t) = tasks.write().await.get_mut(&task_id) {
                    t.error_message = retry_reason;
                    if let Some(s) = t.segments.get_mut(seg.index) {
                        s.current = seg.current;
                        s.status = "error".to_string();
                    }
                }
            }
        }
    }

    async fn run_media_task(&self, task_id: String, task: DownloadTask, stop_flag: Arc<AtomicBool>) {
        let out_dir = Path::new(&task.save_path)
            .parent()
            .unwrap_or_else(|| Path::new("."))
            .to_path_buf();
        let _ = fs::create_dir_all(&out_dir);

        let is_audio = task.format_id.contains("bestaudio") && !task.format_id.contains("video");
        let fmt = if task.format_id.is_empty() || task.format_id == "prompt" {
            "bestvideo[ext=mp4]+bestaudio[ext=m4a]/bestvideo+bestaudio/best[ext=mp4]/best".to_string()
        } else {
            task.format_id.clone()
        };

        let out_template = out_dir.join("%(title).100s.%(ext)s").to_string_lossy().to_string();
        let mut args = vec![
            "--newline".to_string(),
            "--no-playlist".to_string(),
            "--windows-filenames".to_string(),
            "-f".to_string(),
            fmt,
            "-o".to_string(),
            out_template,
        ];
        if is_audio {
            args.extend(["-x".to_string(), "--audio-format".to_string(), "mp3".to_string()]);
        } else {
            args.extend(["--merge-output-format".to_string(), "mp4".to_string()]);
        }
        let mut yt_dlp_bin = match self.ensure_yt_dlp(Some(&task_id)).await {
            Ok(p) => p,
            Err(_) => {
                if let Some(t) = self.tasks.write().await.get_mut(&task_id) {
                    t.status = TaskStatus::Error;
                    t.error_message = MEDIA_ENGINE_MISSING_MSG.to_string();
                }
                self.save_state().await;
                self.emit_tasks().await;
                self.promote_queued_tasks().await;
                return;
            }
        };
        if let Some(ffmpeg_exe) = self.ensure_ffmpeg(Some(&task_id)).await {
            if let Some(dir) = ffmpeg_exe.parent() {
                args.extend(["--ffmpeg-location".to_string(), dir.to_string_lossy().to_string()]);
            }
        }
        let proxy_url = self.settings.read().await.proxy_url.trim().to_string();
        if !proxy_url.is_empty() {
            args.extend(["--proxy".to_string(), proxy_url]);
        }
        args.push(task.original_url.clone());

        let mut run_args = Vec::new();
        if YT_DLP_NO_CHECK_CERT.load(Ordering::Relaxed) {
            run_args.push("--no-check-certificates".to_string());
        }
        run_args.extend(args.clone());

        let mut outcome = self.run_yt_dlp_stream(&task_id, &yt_dlp_bin, &run_args, &stop_flag).await;
        if outcome.is_err() {
            match self.force_reinstall_yt_dlp(Some(&task_id)).await {
                Ok(repaired_bin) => {
                    yt_dlp_bin = repaired_bin;
                    outcome = self.run_yt_dlp_stream(&task_id, &yt_dlp_bin, &run_args, &stop_flag).await;
                }
                Err(_) => {
                    outcome = Err(MEDIA_ENGINE_MISSING_MSG.to_string());
                }
            }
        }
        if !YT_DLP_NO_CHECK_CERT.load(Ordering::Relaxed) {
            if let Ok(Some(ref err_text)) = outcome {
                let lower = err_text.to_lowercase();
                if lower.contains("certificate_verify_failed")
                    || lower.contains("unable to get local issuer certificate")
                    || lower.contains("ssl:")
                {
                    YT_DLP_NO_CHECK_CERT.store(true, Ordering::Relaxed);
                    let mut retry_args = vec!["--no-check-certificates".to_string()];
                    retry_args.extend(args);
                    outcome = self.run_yt_dlp_stream(&task_id, &yt_dlp_bin, &retry_args, &stop_flag).await;
                }
            }
        }

        match outcome {
            Ok(None) => {
                if let Some(t) = self.tasks.write().await.get_mut(&task_id) {
                    t.status = TaskStatus::Completed;
                    t.progress_pct = 100.0;
                    t.speed_bps = 0.0;
                    t.error_message.clear();
                    if let Ok(meta) = fs::metadata(&t.save_path) {
                        t.file_size = meta.len();
                        t.downloaded_bytes = meta.len();
                    }
                }
                self.handle_task_finished(&task_id).await;
            }
            Ok(Some(err_text)) => {
                if let Some(t) = self.tasks.write().await.get_mut(&task_id) {
                    if t.status != TaskStatus::Paused {
                        t.status = TaskStatus::Error;
                        let detail = err_text
                            .lines()
                            .rev()
                            .find(|l| l.trim_start().starts_with("ERROR:"))
                            .map(|l| l.trim().to_string())
                            .filter(|s| !s.is_empty())
                            .unwrap_or_else(|| "yt-dlp failed to download media stream.".to_string());
                        t.error_message = detail;
                    }
                }
            }
            Err(_) => {
                if let Some(t) = self.tasks.write().await.get_mut(&task_id) {
                    t.status = TaskStatus::Error;
                    t.error_message = MEDIA_ENGINE_MISSING_MSG.to_string();
                }
            }
        }

        self.save_state().await;
        self.emit_tasks().await;
    }

    async fn run_yt_dlp_stream(
        &self,
        task_id: &str,
        yt_dlp_bin: &Path,
        args: &[String],
        stop_flag: &Arc<AtomicBool>,
    ) -> Result<Option<String>, String> {
        let mut cmd = Command::new(yt_dlp_bin);
        cmd.args(args)
            .env("PYTHONUNBUFFERED", "1")
            .env("PYTHONUTF8", "1")
            .env("PYTHONIOENCODING", "utf-8")
            .stdout(std::process::Stdio::piped())
            .stderr(std::process::Stdio::piped());
        #[cfg(windows)]
        {
            const CREATE_NO_WINDOW: u32 = 0x08000000;
            cmd.creation_flags(CREATE_NO_WINDOW);
        }

        let mut child = cmd.spawn().map_err(|e| e.to_string())?;
        let full_re = regex::Regex::new(
            r"\[download\]\s+(\d+(?:\.\d+)?)%\s+of\s+~?\s*([\d.]+)\s*([KMGTP]?i?B)\s+at\s+([\d.]+)\s*([KMGTP]?i?B)/s(?:\s+ETA\s+(\d+:\d+(?::\d+)?))?",
        )
        .unwrap();
        let pct_re = regex::Regex::new(r"\[download\]\s+(\d+(?:\.\d+)?)%").unwrap();
        let dest_re = regex::Regex::new(
            r"\[(?:download|Merger|ExtractAudio)\]\s+(?:Destination:\s+|Merging formats into\s+\x22?)(.+?)\x22?$",
        )
        .unwrap();

        let stderr_handle = child.stderr.take().map(|stderr| {
            tokio::spawn(async move {
                let mut reader = AsyncBufReader::new(stderr).lines();
                let mut lines = Vec::new();
                while let Ok(Some(line)) = reader.next_line().await {
                    lines.push(line);
                }
                lines.join("\n")
            })
        });

        if let Some(stdout) = child.stdout.take() {
            let mut reader = AsyncBufReader::new(stdout).lines();
            while let Ok(Some(line)) = reader.next_line().await {
                if stop_flag.load(Ordering::SeqCst) {
                    let _ = child.kill().await;
                    return Ok(Some("Paused".to_string()));
                }
                if let Some(caps) = dest_re.captures(&line) {
                    let dest = caps
                        .get(1)
                        .unwrap()
                        .as_str()
                        .trim()
                        .trim_matches('"')
                        .to_string();
                    if let Some(t) = self.tasks.write().await.get_mut(task_id) {
                        t.save_path = dest.clone();
                        t.filename = Path::new(&dest)
                            .file_name()
                            .map(|n| n.to_string_lossy().to_string())
                            .unwrap_or_else(|| t.filename.clone());
                        t.category = detect_category(&t.filename, &t.original_url);
                    }
                    self.emit_tasks().await;
                }
                if let Some(caps) = full_re.captures(&line) {
                    if let Ok(pct) = caps.get(1).unwrap().as_str().parse::<f64>() {
                        let tot_val = caps.get(2).unwrap().as_str().parse::<f64>().unwrap_or(0.0);
                        let tot_unit = caps.get(3).unwrap().as_str();
                        let spd_val = caps.get(4).unwrap().as_str().parse::<f64>().unwrap_or(0.0);
                        let spd_unit = caps.get(5).unwrap().as_str();
                        let total_bytes = Self::parse_yt_size(tot_val, tot_unit);
                        let speed_bps = Self::parse_yt_size(spd_val, spd_unit) as f64;
                        let eta_secs = caps
                            .get(6)
                            .map(|m| Self::parse_yt_eta(m.as_str()))
                            .unwrap_or(0);

                        if let Some(t) = self.tasks.write().await.get_mut(task_id) {
                            t.progress_pct = pct.min(100.0);
                            if total_bytes > 0 {
                                t.file_size = total_bytes;
                                t.downloaded_bytes = ((pct.min(100.0) / 100.0) * total_bytes as f64) as u64;
                            }
                            t.speed_bps = speed_bps;
                            t.eta_seconds = eta_secs;
                        }
                        self.emit_tasks().await;
                    }
                } else if let Some(caps) = pct_re.captures(&line) {
                    if let Ok(pct) = caps.get(1).unwrap().as_str().parse::<f64>() {
                        if let Some(t) = self.tasks.write().await.get_mut(task_id) {
                            t.progress_pct = pct.min(100.0);
                        }
                        self.emit_tasks().await;
                    }
                }
            }
        }

        let stderr_text = match stderr_handle {
            Some(h) => h.await.unwrap_or_default(),
            None => String::new(),
        };

        match child.wait().await {
            Ok(status) if status.success() => Ok(None),
            _ => Ok(Some(stderr_text)),
        }
    }

    pub async fn probe_url_with_client(
        &self,
        client: &reqwest::Client,
        url: &str,
        req_headers: &HashMap<String, String>,
    ) -> Result<(u64, bool, Option<String>, u64), String> {
        let t0 = Instant::now();
        let mut size = 0u64;
        let mut resumable = false;
        let mut fname: Option<String> = None;
        let mut head_ok = false;

        let lower_url = url.to_lowercase();
        let has_cookie = req_headers.keys().any(|k| k.eq_ignore_ascii_case("cookie"));
        let skip_head = has_cookie
            || lower_url.contains("x-amz-signature=")
            || lower_url.contains("signature=")
            || lower_url.contains("googleusercontent.com")
            || lower_url.contains("docs.google.com")
            || lower_url.contains("myaccount.google.com");

        if !skip_head {
            let mut hreq = client.head(url).timeout(Duration::from_secs(4));
            for (k, v) in req_headers {
                let kl = k.to_lowercase();
                if !v.trim().is_empty()
                    && !kl.starts_with("sec-")
                    && kl != "origin"
                    && kl != "host"
                    && kl != "content-length"
                    && kl != "range"
                {
                    hreq = hreq.header(k.as_str(), v.as_str());
                }
            }
            if let Ok(resp) = hreq.send().await {
                if resp.status().is_success() {
                    head_ok = true;
                    size = resp
                        .headers()
                        .get(CONTENT_LENGTH)
                        .and_then(|v| v.to_str().ok())
                        .and_then(|s| s.parse::<u64>().ok())
                        .unwrap_or(0);

                    resumable = resp
                        .headers()
                        .get("accept-ranges")
                        .and_then(|v| v.to_str().ok())
                        .map(|s| s.to_lowercase().contains("bytes"))
                        .unwrap_or(false);

                    fname = resp
                        .headers()
                        .get(CONTENT_DISPOSITION)
                        .and_then(|v| v.to_str().ok())
                        .and_then(Self::parse_content_disposition);
                }
            }
        }

        if !head_ok || size == 0 || !resumable {
            let mut greq = client.get(url).timeout(Duration::from_secs(10)).header(RANGE, "bytes=0-0");
            for (k, v) in req_headers {
                let kl = k.to_lowercase();
                if !v.trim().is_empty()
                    && !kl.starts_with("sec-")
                    && kl != "origin"
                    && kl != "host"
                    && kl != "content-length"
                    && kl != "range"
                {
                    greq = greq.header(k.as_str(), v.as_str());
                }
            }
            match greq.send().await {
                Ok(r2) if r2.status().is_success() => {
                    if fname.is_none() {
                        fname = r2
                            .headers()
                            .get(CONTENT_DISPOSITION)
                            .and_then(|v| v.to_str().ok())
                            .and_then(Self::parse_content_disposition);
                    }
                    if r2.status().as_u16() == 206 {
                        resumable = true;
                        if let Some(cr) = r2.headers().get(CONTENT_RANGE).and_then(|v| v.to_str().ok()) {
                            if let Some((_, tot)) = cr.split_once('/') {
                                if let Ok(n) = tot.trim().parse::<u64>() {
                                    size = n;
                                }
                            }
                        }
                    } else if size == 0 {
                        size = r2
                            .headers()
                            .get(CONTENT_LENGTH)
                            .and_then(|v| v.to_str().ok())
                            .and_then(|s| s.parse::<u64>().ok())
                            .unwrap_or(0);
                    }
                }
                Ok(r2) if !head_ok => {
                    return Err(format!("HTTP {}", r2.status()));
                }
                Err(e) if !head_ok => {
                    return Err(e.to_string());
                }
                _ => {}
            }
        }

        let latency = t0.elapsed().as_millis() as u64;
        Ok((size, resumable, fname, latency))
    }

    pub async fn probe_media(&self, url: &str) -> MediaProbeResult {
        let proxy_url = self.settings.read().await.proxy_url.trim().to_string();
        let yt_dlp_bin = match self.ensure_yt_dlp(None).await {
            Ok(p) => p,
            Err(_) => PathBuf::from("yt-dlp"),
        };
        let mut cmd = Command::new(&yt_dlp_bin);
        let mut probe_args: Vec<String> = Vec::new();
        if YT_DLP_NO_CHECK_CERT.load(Ordering::Relaxed) {
            probe_args.push("--no-check-certificates".to_string());
        }
        if !proxy_url.is_empty() {
            probe_args.extend(["--proxy".to_string(), proxy_url.clone()]);
        }
        probe_args.extend([
            "--dump-single-json".to_string(),
            "--no-playlist".to_string(),
            url.to_string(),
        ]);
        cmd.args(&probe_args)
            .env("PYTHONUNBUFFERED", "1")
            .env("PYTHONUTF8", "1")
            .env("PYTHONIOENCODING", "utf-8");
        #[cfg(windows)]
        {
            const CREATE_NO_WINDOW: u32 = 0x08000000;
            cmd.creation_flags(CREATE_NO_WINDOW);
        }
        let formats = vec![
            MediaFormat {
                format_id: "bestvideo[ext=mp4]+bestaudio[ext=m4a]/bestvideo+bestaudio/best[ext=mp4]/best".to_string(),
                label: "Best Available Quality (Auto MP4)".to_string(),
                ext: "mp4".to_string(),
            },
            MediaFormat {
                format_id: "bestvideo[height<=1080]+bestaudio/best[height<=1080]".to_string(),
                label: "1080p Full HD (MP4)".to_string(),
                ext: "mp4".to_string(),
            },
            MediaFormat {
                format_id: "bestvideo[height<=720]+bestaudio/best[height<=720]".to_string(),
                label: "720p HD (MP4)".to_string(),
                ext: "mp4".to_string(),
            },
            MediaFormat {
                format_id: "bestaudio/best".to_string(),
                label: "Audio Only (320kbps MP3)".to_string(),
                ext: "mp3".to_string(),
            },
        ];

        let mut output = cmd.output().await;
        if let Ok(ref out) = output {
            if !out.status.success() {
                let err_str = String::from_utf8_lossy(&out.stderr).to_lowercase();
                if err_str.contains("certificate_verify_failed")
                    || err_str.contains("unable to get local issuer certificate")
                    || err_str.contains("ssl:")
                {
                    YT_DLP_NO_CHECK_CERT.store(true, Ordering::Relaxed);
                    let mut retry = Command::new(&yt_dlp_bin);
                    let mut rargs = vec!["--no-check-certificates".to_string()];
                    if !proxy_url.is_empty() {
                        rargs.extend(["--proxy".to_string(), proxy_url.clone()]);
                    }
                    rargs.extend(["--dump-single-json".to_string(), "--no-playlist".to_string(), url.to_string()]);
                    retry.args(&rargs)
                        .env("PYTHONUNBUFFERED", "1")
                        .env("PYTHONUTF8", "1")
                        .env("PYTHONIOENCODING", "utf-8");
                    #[cfg(windows)]
                    {
                        const CREATE_NO_WINDOW: u32 = 0x08000000;
                        retry.creation_flags(CREATE_NO_WINDOW);
                    }
                    output = retry.output().await;
                }
            }
        }

        match output {
            Ok(out) if out.status.success() => {
                if let Ok(val) = serde_json::from_slice::<serde_json::Value>(&out.stdout) {
                    let title = val["title"].as_str().unwrap_or("Media Video").to_string();
                    let uploader = val["uploader"].as_str().unwrap_or("Unknown").to_string();
                    let dur_sec = val["duration"].as_u64().unwrap_or(0);
                    let duration = if dur_sec > 0 {
                        format!("{}:{:02}", dur_sec / 60, dur_sec % 60)
                    } else {
                        "Unknown".to_string()
                    };
                    let thumbnail = val["thumbnail"].as_str().unwrap_or("").to_string();
                    return MediaProbeResult {
                        title,
                        uploader,
                        duration,
                        thumbnail,
                        formats,
                        error: String::new(),
                    };
                }
            }
            _ => {}
        }

        MediaProbeResult {
            title: "Video / Media Stream".to_string(),
            uploader: String::new(),
            duration: String::new(),
            thumbnail: String::new(),
            formats,
            error: "Could not probe metadata; you can still download directly.".to_string(),
        }
    }

    pub async fn compute_hashes(&self, task_id: &str) -> Result<(String, String), String> {
        let path = {
            let map = self.tasks.read().await;
            map.get(task_id)
                .map(|t| t.save_path.clone())
                .ok_or_else(|| "Task not found".to_string())?
        };

        let (sha_hex, md5_hex) = tokio::task::spawn_blocking(move || -> Result<(String, String), String> {
            let f = File::open(&path).map_err(|e| e.to_string())?;
            let mut reader = BufReader::new(f);
            let mut sha = Sha256::new();
            let mut md5 = Md5::new();
            let mut buf = [0u8; 65536];
            loop {
                let n = reader.read(&mut buf).map_err(|e| e.to_string())?;
                if n == 0 {
                    break;
                }
                sha.update(&buf[..n]);
                md5.update(&buf[..n]);
            }
            Ok((hex::encode(sha.finalize()), hex::encode(md5.finalize())))
        })
        .await
        .map_err(|e| e.to_string())??;

        if let Some(t) = self.tasks.write().await.get_mut(task_id) {
            t.sha256 = sha_hex.clone();
            t.md5 = md5_hex.clone();
        }
        self.save_state().await;
        self.emit_tasks().await;
        Ok((sha_hex, md5_hex))
    }

    fn unique_save_path(dir: &Path, filename: &str) -> (String, PathBuf) {
        let candidate = dir.join(filename);
        if !candidate.exists() {
            return (filename.to_string(), candidate);
        }
        let path_obj = Path::new(filename);
        let stem = path_obj
            .file_stem()
            .and_then(|s| s.to_str())
            .filter(|s| !s.is_empty())
            .unwrap_or("download");
        let ext = path_obj.extension().and_then(|e| e.to_str()).unwrap_or("");
        for idx in 1..1000 {
            let next_name = if ext.is_empty() {
                format!("{} ({})", stem, idx)
            } else {
                format!("{} ({}).{}", stem, idx, ext)
            };
            let next_path = dir.join(&next_name);
            if !next_path.exists() {
                return (next_name, next_path);
            }
        }
        (filename.to_string(), candidate)
    }

    fn extract_filename_from_url(url: &str) -> String {
        if let Ok(parsed) = url::Url::parse(url) {
            for (k, v) in parsed.query_pairs() {
                let kl = k.to_lowercase();
                if kl == "response-content-disposition" || kl == "content-disposition" {
                    if let Some(name) = Self::parse_content_disposition(&v) {
                        if !name.is_empty() {
                            return name;
                        }
                    }
                } else if (kl == "filename" || kl == "file") && !v.trim().is_empty() {
                    return v.trim().to_string();
                }
            }
            if let Some(segs) = parsed.path_segments() {
                if let Some(last) = segs.last() {
                    if let Some((_, ext)) = last.rsplit_once('.') {
                        if ext.len() >= 2 && ext.len() <= 8 && ext.chars().all(|c| c.is_ascii_alphanumeric()) && last.len() <= 160 {
                            return last.to_string();
                        }
                    }
                }
            }
        }
        "download.bin".to_string()
    }

    fn parse_yt_size(val: f64, unit: &str) -> u64 {
        let u = unit.to_lowercase();
        let mult: f64 = match u.as_str() {
            "kib" => 1024.0,
            "mib" => 1024.0 * 1024.0,
            "gib" => 1024.0 * 1024.0 * 1024.0,
            "tib" => 1024.0 * 1024.0 * 1024.0 * 1024.0,
            "kb" => 1000.0,
            "mb" => 1000.0 * 1000.0,
            "gb" => 1000.0 * 1000.0 * 1000.0,
            "tb" => 1000.0 * 1000.0 * 1000.0 * 1000.0,
            _ => 1.0,
        };
        (val * mult) as u64
    }

    fn parse_yt_eta(s: &str) -> u64 {
        let parts: Vec<u64> = s.split(':').filter_map(|p| p.parse::<u64>().ok()).collect();
        match parts.as_slice() {
            [m, sec] => m * 60 + sec,
            [h, m, sec] => h * 3600 + m * 60 + sec,
            _ => 0,
        }
    }

    fn parse_content_disposition(header: &str) -> Option<String> {
        let re = regex::Regex::new(r#"filename\*?=(?:UTF-8'')?["']?([^"';]+)["']?"#).ok()?;
        re.captures(header)
            .and_then(|c| c.get(1))
            .map(|m| {
                let raw = m.as_str().trim();
                url::form_urlencoded::parse(format!("f={}", raw).as_bytes())
                    .next()
                    .map(|(_, v)| v.into_owned())
                    .unwrap_or_else(|| raw.to_string())
            })
    }

    pub fn available_disk_space(dir: &Path) -> Option<u64> {
        #[cfg(target_os = "windows")]
        {
            use std::os::windows::ffi::OsStrExt;
            #[link(name = "kernel32")]
            extern "system" {
                fn GetDiskFreeSpaceExW(
                    lp_directory_name: *const u16,
                    lp_free_bytes_available_to_caller: *mut u64,
                    lp_total_number_of_bytes: *mut u64,
                    lp_total_number_of_free_bytes: *mut u64,
                ) -> i32;
            }
            let target = if dir.as_os_str().is_empty() { Path::new(".") } else { dir };
            let wide: Vec<u16> = target
                .as_os_str()
                .encode_wide()
                .chain(std::iter::once(0))
                .collect();
            let mut free_avail: u64 = 0;
            let mut total: u64 = 0;
            let mut total_free: u64 = 0;
            let ok = unsafe {
                GetDiskFreeSpaceExW(wide.as_ptr(), &mut free_avail, &mut total, &mut total_free)
            };
            if ok != 0 {
                return Some(free_avail);
            }
        }
        let _ = dir;
        None
    }

    pub async fn update_task_url(&self, task_id: &str, new_url: String) -> Result<(), String> {
        let trimmed = new_url.trim().to_string();
        if !trimmed.starts_with("http://") && !trimmed.starts_with("https://") {
            return Err("URL must start with http:// or https://".to_string());
        }
        {
            let mut map = self.tasks.write().await;
            let t = map.get_mut(task_id).ok_or_else(|| "Task not found".to_string())?;
            t.url = trimmed.clone();
            t.original_url = trimmed;
            t.error_message.clear();
        }
        self.save_state().await;
        self.emit_tasks().await;
        Ok(())
    }

    pub async fn handle_task_finished(&self, task_id: &str) {
        let (save_path, auto_extract) = {
            let sp = self.tasks.read().await.get(task_id).map(|t| t.save_path.clone());
            let extract = self.settings.read().await.auto_extract_archives;
            (sp, extract)
        };

        if auto_extract {
            if let Some(sp) = save_path {
                let lower = sp.to_lowercase();
                if lower.ends_with(".zip")
                    || lower.ends_with(".tar")
                    || lower.ends_with(".tar.gz")
                    || lower.ends_with(".tgz")
                {
                    let sp_clone = sp.clone();
                    tokio::spawn(async move {
                        let p = PathBuf::from(&sp_clone);
                        let parent = p.parent().unwrap_or_else(|| Path::new("."));
                        let stem = p
                            .file_stem()
                            .and_then(|s| s.to_str())
                            .unwrap_or("extracted");
                        let dest = parent.join(stem);
                        let _ = fs::create_dir_all(&dest);
                        #[cfg(target_os = "windows")]
                        {
                            const CREATE_NO_WINDOW: u32 = 0x08000000;
                            if sp_clone.to_lowercase().ends_with(".zip") {
                                let ps = format!(
                                    "Expand-Archive -LiteralPath '{}' -DestinationPath '{}' -Force",
                                    sp_clone.replace('\'', "''"),
                                    dest.to_string_lossy().replace('\'', "''")
                                );
                                let mut c = Command::new("powershell");
                                c.args(["-NoProfile", "-Command", &ps]);
                                c.creation_flags(CREATE_NO_WINDOW);
                                let _ = c.output().await;
                            } else {
                                let mut c = Command::new("tar");
                                c.args(["-xf", &sp_clone, "-C", &dest.to_string_lossy()]);
                                c.creation_flags(CREATE_NO_WINDOW);
                                let _ = c.output().await;
                            }
                        }
                    });
                }
            }
        }

        let mgr_promote = self.clone();
        tokio::spawn(async move {
            mgr_promote.promote_queued_tasks().await;
        });

        let any_running = self
            .tasks
            .read()
            .await
            .values()
            .any(|t| t.status == TaskStatus::Downloading || t.status == TaskStatus::Queued);
        if !any_running {
            let action = self.settings.read().await.post_download_action.clone();
            if matches!(action.as_str(), "shutdown" | "sleep" | "hibernate") {
                let mut updated = self.settings.read().await.clone();
                updated.post_download_action = "none".to_string();
                self.save_settings(updated).await;

                #[cfg(target_os = "windows")]
                {
                    const CREATE_NO_WINDOW: u32 = 0x08000000;
                    match action.as_str() {
                        "shutdown" => {
                            let mut c = Command::new("shutdown");
                            c.args(["/s", "/t", "15", "/c", "FalconDM: All downloads completed."]);
                            c.creation_flags(CREATE_NO_WINDOW);
                            let _ = c.spawn();
                        }
                        "sleep" => {
                            let mut c = Command::new("rundll32.exe");
                            c.args(["powrprof.dll,SetSuspendState", "0,1,0"]);
                            c.creation_flags(CREATE_NO_WINDOW);
                            let _ = c.spawn();
                        }
                        "hibernate" => {
                            let mut c = Command::new("shutdown");
                            c.args(["/h"]);
                            c.creation_flags(CREATE_NO_WINDOW);
                            let _ = c.spawn();
                        }
                        _ => {}
                    }
                }
            }
        }
    }

    #[cfg(target_os = "windows")]
    fn read_clipboard_text() -> Option<String> {
        #[link(name = "user32")]
        extern "system" {
            fn OpenClipboard(h_wnd_new_owner: *mut core::ffi::c_void) -> i32;
            fn GetClipboardData(u_format: u32) -> *mut core::ffi::c_void;
            fn CloseClipboard() -> i32;
        }
        #[link(name = "kernel32")]
        extern "system" {
            fn GlobalLock(h_mem: *mut core::ffi::c_void) -> *const u16;
            fn GlobalUnlock(h_mem: *mut core::ffi::c_void) -> i32;
        }
        const CF_UNICODETEXT: u32 = 13;
        unsafe {
            if OpenClipboard(std::ptr::null_mut()) == 0 {
                return None;
            }
            let handle = GetClipboardData(CF_UNICODETEXT);
            if handle.is_null() {
                CloseClipboard();
                return None;
            }
            let ptr = GlobalLock(handle);
            if ptr.is_null() {
                CloseClipboard();
                return None;
            }
            let mut len = 0usize;
            while *ptr.add(len) != 0 && len < 4096 {
                len += 1;
            }
            let slice = std::slice::from_raw_parts(ptr, len);
            let s = String::from_utf16_lossy(slice);
            GlobalUnlock(handle);
            CloseClipboard();
            Some(s)
        }
    }

    #[cfg(not(target_os = "windows"))]
    fn read_clipboard_text() -> Option<String> {
        None
    }

    fn local_minutes_since_midnight() -> u16 {
        #[cfg(target_os = "windows")]
        {
            #[repr(C)]
            struct SystemTimeWin {
                year: u16,
                month: u16,
                day_of_week: u16,
                day: u16,
                hour: u16,
                minute: u16,
                second: u16,
                milliseconds: u16,
            }
            #[link(name = "kernel32")]
            extern "system" {
                fn GetLocalTime(lp_system_time: *mut SystemTimeWin);
            }
            let mut st = SystemTimeWin {
                year: 0, month: 0, day_of_week: 0, day: 0,
                hour: 0, minute: 0, second: 0, milliseconds: 0,
            };
            unsafe { GetLocalTime(&mut st); }
            return st.hour * 60 + st.minute;
        }
        #[cfg(not(target_os = "windows"))]
        {
            0
        }
    }

    fn parse_hhmm(s: &str) -> Option<u16> {
        let (h, m) = s.trim().split_once(':')?;
        let hh: u16 = h.parse().ok()?;
        let mm: u16 = m.parse().ok()?;
        if hh < 24 && mm < 60 {
            Some(hh * 60 + mm)
        } else {
            None
        }
    }

    pub async fn start_background_services(self) {
        let mut last_clip = Self::read_clipboard_text().unwrap_or_default();
        let mut tick: u64 = 0;

        loop {
            tokio::time::sleep(Duration::from_millis(2500)).await;
            tick = tick.wrapping_add(1);

            let settings = self.settings.read().await.clone();

            // 1. Clipboard URL Monitor
            if settings.clipboard_monitor {
                if let Some(clip) = Self::read_clipboard_text() {
                    let trimmed = clip.trim().to_string();
                    if trimmed != last_clip {
                        last_clip = trimmed.clone();
                        let lower = trimmed.to_lowercase();
                        if (lower.starts_with("http://") || lower.starts_with("https://"))
                            && !lower.contains('\n')
                            && trimmed.len() < 1024
                        {
                            let path_part = lower.split('?').next().unwrap_or("");
                            let dl_exts = [
                                ".zip", ".rar", ".7z", ".tar", ".gz", ".exe", ".msi", ".iso",
                                ".mp4", ".mkv", ".mp3", ".flac", ".pdf", ".apk", ".dmg", ".bin",
                            ];
                            let matches_ext = dl_exts.iter().any(|e| path_part.ends_with(e));
                            let already_tracked = self
                                .tasks
                                .read()
                                .await
                                .values()
                                .any(|t| t.original_url == trimmed || t.url == trimmed);
                            if (matches_ext || is_media_site(&trimmed)) && !already_tracked {
                                let _ = self
                                    .prompt_incoming_download(
                                        trimmed,
                                        None,
                                        None,
                                        None,
                                        HashMap::new(),
                                    )
                                    .await;
                            }
                        }
                    }
                }
            }

            // 2. Download Scheduler (every ~30s)
            if settings.schedule_enabled && tick % 12 == 0 {
                if let (Some(start), Some(stop)) = (
                    Self::parse_hhmm(&settings.schedule_start_time),
                    Self::parse_hhmm(&settings.schedule_stop_time),
                ) {
                    let now = Self::local_minutes_since_midnight();
                    let in_window = if start <= stop {
                        now >= start && now < stop
                    } else {
                        now >= start || now < stop
                    };
                    if in_window {
                        let has_paused = self
                            .tasks
                            .read()
                            .await
                            .values()
                            .any(|t| t.status == TaskStatus::Paused);
                        if has_paused {
                            self.resume_all().await;
                        }
                    } else {
                        let has_dl = self
                            .tasks
                            .read()
                            .await
                            .values()
                            .any(|t| t.status == TaskStatus::Downloading);
                        if has_dl {
                            self.pause_all().await;
                        }
                    }
                }
            }
        }
    }

    pub async fn build_http_client(&self, insecure: bool) -> reqwest::Client {
        let proxy_url = self.settings.read().await.proxy_url.trim().to_string();
        if !proxy_url.is_empty() {
            if let Ok(proxy) = reqwest::Proxy::all(&proxy_url) {
                if let Ok(c) = reqwest::Client::builder()
                    .user_agent("Mozilla/5.0 (Windows NT 10.0; Win64; x64) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/131.0.0.0 Safari/537.36 FalconDM/3.0")
                    .connect_timeout(Duration::from_secs(15))
                    .danger_accept_invalid_certs(insecure)
                    .proxy(proxy)
                    .build()
                {
                    return c;
                }
            }
        }
        if insecure {
            self.insecure_client.clone()
        } else {
            self.client.clone()
        }
    }

    pub async fn convert_media(&self, task_id: &str, target_ext: &str) -> Result<String, String> {
        let ext = target_ext.trim().trim_start_matches('.').to_lowercase();
        if !matches!(ext.as_str(), "mp4" | "mkv" | "mp3" | "wav" | "gif") {
            return Err("Unsupported target format".to_string());
        }
        let save_path = self
            .tasks
            .read()
            .await
            .get(task_id)
            .map(|t| t.save_path.clone())
            .ok_or_else(|| "Task not found".to_string())?;
        let src = PathBuf::from(&save_path);
        if !src.exists() {
            return Err("Source file does not exist".to_string());
        }
        let stem = src.file_stem().and_then(|s| s.to_str()).unwrap_or("converted");
        let out_path = src.parent().unwrap_or_else(|| Path::new(".")).join(format!("{}_converted.{}", stem, ext));
        let out_str = out_path.to_string_lossy().to_string();

        let ffmpeg_bin = self
            .ensure_ffmpeg(Some(task_id))
            .await
            .ok_or_else(|| "Could not find or install ffmpeg.exe".to_string())?;
        let mut cmd = Command::new(&ffmpeg_bin);
        cmd.args(["-y", "-i", &save_path]);
        if ext == "mp3" {
            cmd.args(["-vn", "-b:a", "320k"]);
        } else if ext == "gif" {
            cmd.args(["-vf", "fps=12,scale=640:-1:flags=lanczos"]);
        }
        cmd.arg(&out_str);
        #[cfg(target_os = "windows")]
        {
            const CREATE_NO_WINDOW: u32 = 0x08000000;
            cmd.creation_flags(CREATE_NO_WINDOW);
        }
        let output = cmd
            .output()
            .await
            .map_err(|e| format!("ffmpeg failed to launch (ensure ffmpeg is installed): {}", e))?;
        if !output.status.success() {
            let err = String::from_utf8_lossy(&output.stderr);
            return Err(format!("ffmpeg conversion failed: {}", err.lines().last().unwrap_or("unknown error")));
        }
        Ok(out_str)
    }

    fn is_valid_binary(path: &Path) -> bool {
        fs::metadata(path)
            .map(|m| m.is_file() && m.len() > 100_000)
            .unwrap_or(false)
    }

    fn find_existing_binary(name: &str) -> Option<PathBuf> {
        if let Some(local) = dirs::data_local_dir() {
            let bin_path = local.join("FalconDM").join("bin").join(name);
            if Self::is_valid_binary(&bin_path) {
                return Some(bin_path);
            }
        }
        if let Ok(exe) = std::env::current_exe() {
            if let Some(dir) = exe.parent() {
                let direct = dir.join(name);
                if Self::is_valid_binary(&direct) {
                    return Some(direct);
                }
                let sub = dir.join("bin").join(name);
                if Self::is_valid_binary(&sub) {
                    return Some(sub);
                }
            }
        }
        if let Some(local) = dirs::data_local_dir() {
            if name.eq_ignore_ascii_case("ffmpeg.exe") {
                let winget_dir = local.join("Microsoft").join("WinGet").join("Packages");
                if let Ok(pkgs) = fs::read_dir(&winget_dir) {
                    for entry in pkgs.flatten() {
                        if entry.file_name().to_string_lossy().contains("FFmpeg") {
                            if let Ok(sub) = fs::read_dir(entry.path()) {
                                for inner in sub.flatten() {
                                    let cand = inner.path().join("bin").join("ffmpeg.exe");
                                    if Self::is_valid_binary(&cand) {
                                        return Some(cand);
                                    }
                                }
                            }
                        }
                    }
                }
            }
            if name.eq_ignore_ascii_case("yt-dlp.exe") {
                let py_dir = local.join("Programs").join("Python");
                if let Ok(pys) = fs::read_dir(&py_dir) {
                    for entry in pys.flatten() {
                        let cand = entry.path().join("Scripts").join("yt-dlp.exe");
                        if Self::is_valid_binary(&cand) {
                            return Some(cand);
                        }
                    }
                }
            }
        }
        if let Some(path_env) = std::env::var_os("PATH") {
            for dir in std::env::split_paths(&path_env) {
                let cand = dir.join(name);
                if Self::is_valid_binary(&cand) {
                    return Some(cand);
                }
            }
        }
        None
    }

    pub async fn force_reinstall_yt_dlp(&self, task_id: Option<&str>) -> Result<PathBuf, String> {
        let _guard = TOOL_INSTALL_LOCK.lock().await;
        self.download_yt_dlp_to_bin(task_id, "Repairing media engine (yt-dlp.exe)...").await
    }

    async fn download_yt_dlp_to_bin(&self, task_id: Option<&str>, status_msg: &str) -> Result<PathBuf, String> {
        let bin_dir = dirs::data_local_dir()
            .unwrap_or_else(|| PathBuf::from("."))
            .join("FalconDM")
            .join("bin");
        let _ = fs::create_dir_all(&bin_dir);
        let dest = bin_dir.join("yt-dlp.exe");
        let tmp = bin_dir.join("yt-dlp.exe.part");

        if let Some(tid) = task_id {
            if let Some(t) = self.tasks.write().await.get_mut(tid) {
                t.error_message = status_msg.to_string();
            }
            self.emit_tasks().await;
        }

        let client = self.build_http_client(false).await;
        let url = "https://github.com/yt-dlp/yt-dlp/releases/latest/download/yt-dlp.exe";
        let resp = client
            .get(url)
            .timeout(Duration::from_secs(120))
            .send()
            .await
            .map_err(|e| format!("Failed to download yt-dlp.exe: {}", e))?;
        if !resp.status().is_success() {
            return Err(format!("yt-dlp.exe download failed with HTTP {}", resp.status()));
        }
        let bytes = resp
            .bytes()
            .await
            .map_err(|e| format!("Failed reading yt-dlp.exe payload: {}", e))?;
        if bytes.len() <= 100_000 {
            return Err("Downloaded yt-dlp.exe binary was incomplete.".to_string());
        }
        fs::write(&tmp, &bytes).map_err(|e| format!("Failed writing yt-dlp.exe: {}", e))?;
        fs::rename(&tmp, &dest).map_err(|e| format!("Failed saving yt-dlp.exe: {}", e))?;

        if let Some(tid) = task_id {
            if let Some(t) = self.tasks.write().await.get_mut(tid) {
                t.error_message.clear();
            }
            self.emit_tasks().await;
        }
        Ok(dest)
    }

    pub async fn ensure_yt_dlp(&self, task_id: Option<&str>) -> Result<PathBuf, String> {
        if let Some(p) = Self::find_existing_binary("yt-dlp.exe") {
            return Ok(p);
        }
        let _guard = TOOL_INSTALL_LOCK.lock().await;
        if let Some(p) = Self::find_existing_binary("yt-dlp.exe") {
            return Ok(p);
        }
        self.download_yt_dlp_to_bin(task_id, "Installing media engine (yt-dlp.exe)...").await
    }

    pub async fn force_reinstall_ffmpeg(&self, task_id: Option<&str>) -> Result<PathBuf, String> {
        let _guard = TOOL_INSTALL_LOCK.lock().await;
        self.download_ffmpeg_to_bin(task_id).await
    }

    async fn download_ffmpeg_to_bin(&self, task_id: Option<&str>) -> Result<PathBuf, String> {
        let bin_dir = dirs::data_local_dir()
            .unwrap_or_else(|| PathBuf::from("."))
            .join("FalconDM")
            .join("bin");
        let _ = fs::create_dir_all(&bin_dir);
        let dest_ffmpeg = bin_dir.join("ffmpeg.exe");

        if let Some(tid) = task_id {
            if let Some(t) = self.tasks.write().await.get_mut(tid) {
                t.error_message = "Installing FFmpeg media muxer (one-time setup)...".to_string();
            }
            self.emit_tasks().await;
        }

        let zip_path = std::env::temp_dir().join("falcondm_ffmpeg.zip");
        let client = self.build_http_client(false).await;
        let urls = [
            "https://www.gyan.dev/ffmpeg/builds/ffmpeg-release-essentials.zip",
            "https://github.com/yt-dlp/FFmpeg-Builds/releases/download/latest/ffmpeg-master-latest-win64-gpl.zip",
        ];
        let mut ok = false;
        for url in urls {
            if let Ok(resp) = client.get(url).timeout(Duration::from_secs(180)).send().await {
                if resp.status().is_success() {
                    if let Ok(bytes) = resp.bytes().await {
                        if fs::write(&zip_path, &bytes).is_ok() {
                            ok = true;
                            break;
                        }
                    }
                }
            }
        }
        if !ok {
            return Err("Failed to download FFmpeg runtime.".to_string());
        }

        #[cfg(target_os = "windows")]
        {
            const CREATE_NO_WINDOW: u32 = 0x08000000;
            let ps = format!(
                "Add-Type -AssemblyName System.IO.Compression.FileSystem; \
                 $z = [System.IO.Compression.ZipFile]::OpenRead('{}'); \
                 foreach ($e in $z.Entries) {{ \
                   if ($e.Name -in @('ffmpeg.exe','ffprobe.exe')) {{ \
                     [System.IO.Compression.ZipFileExtensions]::ExtractToFile($e, (Join-Path '{}' $e.Name), $true) \
                   }} \
                 }}; \
                 $z.Dispose()",
                zip_path.to_string_lossy().replace('\'', "''"),
                bin_dir.to_string_lossy().replace('\'', "''")
            );
            let mut cmd = Command::new("powershell");
            cmd.args(["-NoProfile", "-Command", &ps]);
            cmd.creation_flags(CREATE_NO_WINDOW);
            let _ = cmd.output().await;
        }
        let _ = fs::remove_file(&zip_path);

        if let Some(tid) = task_id {
            if let Some(t) = self.tasks.write().await.get_mut(tid) {
                t.error_message.clear();
            }
            self.emit_tasks().await;
        }
        if Self::is_valid_binary(&dest_ffmpeg) {
            Ok(dest_ffmpeg)
        } else {
            Err("FFmpeg binary missing after extraction.".to_string())
        }
    }

    pub async fn ensure_ffmpeg(&self, task_id: Option<&str>) -> Option<PathBuf> {
        if let Some(p) = Self::find_existing_binary("ffmpeg.exe") {
            return Some(p);
        }
        let _guard = TOOL_INSTALL_LOCK.lock().await;
        if let Some(p) = Self::find_existing_binary("ffmpeg.exe") {
            return Some(p);
        }
        self.download_ffmpeg_to_bin(task_id).await.ok()
    }

    pub async fn repair_media_engine(&self, task_id: Option<&str>) -> Result<String, String> {
        self.force_reinstall_yt_dlp(task_id).await?;
        self.force_reinstall_ffmpeg(task_id).await?;
        Ok("Media engine repaired (yt-dlp & FFmpeg ready).".to_string())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_sanitize_folder_component() {
        assert_eq!(
            DownloadManager::sanitize_folder_component("  My: Cool/Video <2026>?  "),
            "My_ Cool_Video _2026"
        );
        assert_eq!(DownloadManager::sanitize_folder_component("New Tab"), "");
        assert_eq!(DownloadManager::sanitize_folder_component("Untitled"), "");
        assert_eq!(DownloadManager::sanitize_folder_component("a"), "");
    }

    #[test]
    fn test_extract_filename_from_url() {
        assert_eq!(
            DownloadManager::extract_filename_from_url("https://example.com/files/app-v3.0.4.zip?token=123"),
            "app-v3.0.4.zip"
        );
        // Long opaque CDN token without valid file extension should fall back to download.bin
        let long_token = format!("https://cdn.example.com/{}", "a".repeat(180));
        assert_eq!(DownloadManager::extract_filename_from_url(&long_token), "download.bin");
    }

    #[test]
    fn test_parse_content_disposition() {
        assert_eq!(
            DownloadManager::parse_content_disposition("attachment; filename=\"Ubuntu%20ISO.iso\""),
            Some("Ubuntu ISO.iso".to_string())
        );
        assert_eq!(
            DownloadManager::parse_content_disposition("attachment; filename*=UTF-8''Kaho%20Na%20Kaho.mp3"),
            Some("Kaho Na Kaho.mp3".to_string())
        );
    }

    #[test]
    fn test_parse_hhmm() {
        assert_eq!(DownloadManager::parse_hhmm("01:30"), Some(90));
        assert_eq!(DownloadManager::parse_hhmm("23:59"), Some(23 * 60 + 59));
        assert_eq!(DownloadManager::parse_hhmm("25:00"), None);
    }

    #[test]
    fn test_available_disk_space() {
        let space = DownloadManager::available_disk_space(Path::new("."));
        assert!(space.is_some());
        assert!(space.unwrap() > 0);
    }

    #[test]
    fn test_page_title_similarity_deduplication() {
        assert!(DownloadManager::is_page_title_similar_to_filename(
            "Kaho Na Kaho - 8K_4K Music Video _ Emraan Hashmi, Mallika Sheraw",
            "Kaho Na Kaho - 8K_4K Music Video _ Emraan Hashmi, Mallika Sherawat _ Amir Jamal _ Anu Malik _ Murder.mp3"
        ));
        assert!(DownloadManager::is_page_title_similar_to_filename(
            "Me at the zoo - YouTube",
            "Me at the zoo.mp4"
        ));
        assert!(!DownloadManager::is_page_title_similar_to_filename(
            "Ubuntu 24.04 Release Archive",
            "sha256sums.txt"
        ));
    }

    #[test]
    fn test_media_engine_error_message() {
        assert_eq!(
            MEDIA_ENGINE_MISSING_MSG,
            "Media engine is missing or blocked by antivirus. Click Repair."
        );
    }
}
