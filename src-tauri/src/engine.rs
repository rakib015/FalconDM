use crate::models::{
    detect_category, is_media_site, is_torrent_source, sanitize_filename, AppSettings, AudioTrack,
    DownloadTask, EngineStatus, MediaFormat, MediaOptions, MediaProbeResult, PlaylistEntry, Segment,
    SiteRule, SubtitleTrack, TaskStatus, TorrentProbeResult,
};
use crate::resolvers::resolve_url;
use crate::torrent::{format_select_file_arg, parse_magnet_uri, parse_torrent_bytes, Aria2Daemon};
use base64::{engine::general_purpose, Engine as _};
use futures_util::StreamExt;
use md5::{Digest as Md5Digest, Md5};
use reqwest::header::{CONTENT_DISPOSITION, CONTENT_LENGTH, CONTENT_RANGE, RANGE};
use sha2::Sha256;
use std::collections::HashMap;
use std::fs::{self, File, OpenOptions};
use std::io::{BufReader, Read, Write};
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
    pub task_speed_limits: Arc<RwLock<HashMap<String, Arc<AtomicU64>>>>,
    pub aria2_daemon: Arc<tokio::sync::Mutex<Option<Aria2Daemon>>>,
    pub active_torrents: Arc<AtomicU64>,
    pub local_rpc_client: reqwest::Client,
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

        let local_rpc_client = reqwest::Client::builder()
            .no_proxy()
            .connect_timeout(Duration::from_secs(3))
            .build()
            .unwrap_or_else(|_| reqwest::Client::new());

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
            task_speed_limits: Arc::new(RwLock::new(HashMap::new())),
            aria2_daemon: Arc::new(tokio::sync::Mutex::new(None)),
            active_torrents: Arc::new(AtomicU64::new(0)),
            local_rpc_client,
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
        let is_tor = is_torrent_source(&url);
        let is_media = !is_tor
            && (is_media_site(&url)
                || format_id.as_ref().map(|f| !f.trim().is_empty()).unwrap_or(false));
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
            "is_torrent": is_tor,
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
        media_options: Option<MediaOptions>,
        selected_files: Option<Vec<usize>>,
    ) -> Result<DownloadTask, String> {
        let settings = self.settings.read().await.clone();
        let is_tor = is_torrent_source(&raw_url);
        let resolved = if is_tor {
            crate::resolvers::ResolvedLink {
                resolved_url: raw_url.trim().to_string(),
                mirrors: vec![],
            }
        } else {
            resolve_url(
                &raw_url,
                settings.github_acceleration_enabled,
                settings.huggingface_acceleration_enabled,
            )
        };

        let url_name = if is_tor {
            let trimmed = raw_url.trim();
            if trimmed.to_lowercase().starts_with("magnet:?") {
                parse_magnet_uri(trimmed).name
            } else if Path::new(trimmed).is_file() {
                if let Ok(bytes) = fs::read(trimmed) {
                    parse_torrent_bytes(&bytes)
                        .map(|p| p.name)
                        .unwrap_or_else(|_| {
                            Path::new(trimmed)
                                .file_stem()
                                .and_then(|s| s.to_str())
                                .unwrap_or("Torrent Download")
                                .to_string()
                        })
                } else {
                    "Torrent Download".to_string()
                }
            } else {
                Self::extract_filename_from_url(&resolved.resolved_url)
            }
        } else {
            Self::extract_filename_from_url(&resolved.resolved_url)
        };
        let initial_name = custom_filename
            .map(|s| s.trim().to_string())
            .filter(|s| !s.is_empty())
            .map(|s| {
                let has_ext = Path::new(&s).extension().is_some();
                if !is_tor && !has_ext && Path::new(&url_name).extension().is_some() && url_name != "download.bin" {
                    url_name.clone()
                } else {
                    s
                }
            })
            .unwrap_or(url_name);
        let clean_name = sanitize_filename(&initial_name);
        let category = if is_tor {
            "Torrent".to_string()
        } else {
            detect_category(&clean_name, &resolved.resolved_url)
        };

        let target_dir = custom_dir
            .filter(|s| !s.trim().is_empty())
            .unwrap_or_else(|| settings.default_download_dir.clone());
        let _ = fs::create_dir_all(&target_dir);

        let (clean_name, save_path_buf) = if is_tor {
            (clean_name.clone(), Path::new(&target_dir).join(&clean_name))
        } else {
            Self::unique_save_path(Path::new(&target_dir), &clean_name)
        };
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
            speed_limit_kbps: 0,
            media_options,
            is_torrent: is_tor,
            peers: 0,
            seeders: 0,
            upload_speed_bps: 0.0,
            selected_files: selected_files.unwrap_or_default(),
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

    pub fn effective_speed_limit_kbps(global_kbps: u64, task_kbps: u64) -> u64 {
        match (global_kbps, task_kbps) {
            (0, t) => t,
            (g, 0) => g,
            (g, t) => g.min(t),
        }
    }

    pub fn match_site_rule<'a>(rules: &'a [SiteRule], raw_url: &str) -> Option<&'a SiteRule> {
        let parsed = url::Url::parse(raw_url).ok()?;
        let host = parsed.host_str()?.to_lowercase();
        for rule in rules {
            let mut pat = rule.domain_pattern.trim().to_lowercase();
            if pat.is_empty() {
                continue;
            }
            pat = pat
                .trim_start_matches("https://")
                .trim_start_matches("http://")
                .split('/')
                .next()
                .unwrap_or("")
                .trim()
                .to_string();
            if pat.is_empty() {
                continue;
            }
            if let Some(suffix) = pat.strip_prefix("*.") {
                if host == suffix || host.ends_with(&format!(".{}", suffix)) {
                    return Some(rule);
                }
            } else if host == pat || host.ends_with(&format!(".{}", pat)) {
                return Some(rule);
            }
        }
        None
    }

    pub async fn set_task_speed_limit(&self, task_id: &str, limit_kbps: u64) {
        if let Some(t) = self.tasks.write().await.get_mut(task_id) {
            t.speed_limit_kbps = limit_kbps;
        }
        if let Some(atom) = self.task_speed_limits.read().await.get(task_id) {
            atom.store(limit_kbps, Ordering::Relaxed);
        }
        self.save_state().await;
        self.emit_tasks().await;
    }

    pub async fn remove_task(&self, task_id: &str, delete_file: bool) {
        if let Some(flag) = self.cancel_flags.read().await.get(task_id) {
            flag.store(true, Ordering::SeqCst);
        }
        let removed = self.tasks.write().await.remove(task_id);
        self.cancel_flags.write().await.remove(task_id);
        self.task_speed_limits.write().await.remove(task_id);
        if delete_file {
            if let Some(t) = removed {
                let p = PathBuf::from(&t.save_path);
                if p.is_file() {
                    #[cfg(windows)]
                    {
                        const CREATE_NO_WINDOW: u32 = 0x08000000;
                        let escaped = t.save_path.replace('\'', "''");
                        let ps = format!(
                            "Add-Type -AssemblyName Microsoft.VisualBasic; \
                             [Microsoft.VisualBasic.FileIO.FileSystem]::DeleteFile('{}', 'OnlyErrorDialogs', 'SendToRecycleBin')",
                            escaped
                        );
                        let mut cmd = Command::new("powershell");
                        cmd.args(["-NoProfile", "-Command", &ps]);
                        cmd.creation_flags(CREATE_NO_WINDOW);
                        let _ = cmd.output().await;
                    }
                    if p.is_file() {
                        let _ = fs::remove_file(&p);
                    }
                }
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

        let mut task_snapshot = match self.tasks.read().await.get(&task_id).cloned() {
            Some(t) => t,
            None => return,
        };

        // Check if BitTorrent / Magnet source
        if task_snapshot.is_torrent || is_torrent_source(&task_snapshot.original_url) {
            self.run_torrent_task(task_id, task_snapshot, stop_flag).await;
            return;
        }

        // Check if media site or explicit yt-dlp format
        if is_media_site(&task_snapshot.original_url) || !task_snapshot.format_id.is_empty() {
            self.run_media_task(task_id, task_snapshot, stop_flag).await;
            return;
        }

        let settings_pre = self.settings.read().await.clone();
        let matched_rule = Self::match_site_rule(&settings_pre.site_rules, &task_snapshot.url).cloned();
        if let Some(ref rule) = matched_rule {
            if let Some(ref ref_url) = rule.referer {
                if !ref_url.trim().is_empty() && !task_snapshot.headers.keys().any(|k| k.eq_ignore_ascii_case("referer")) {
                    task_snapshot.headers.insert("Referer".to_string(), ref_url.trim().to_string());
                }
            }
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

        let rule_proxy = matched_rule.as_ref().and_then(|r| r.proxy_url.as_deref()).map(str::trim).filter(|s| !s.is_empty());
        let rule_ua = matched_rule.as_ref().and_then(|r| r.user_agent.as_deref()).map(str::trim).filter(|s| !s.is_empty());
        let http_client = self.build_http_client_for(false, rule_proxy, rule_ua).await;
        let insecure_http_client = self.build_http_client_for(true, rule_proxy, rule_ua).await;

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
        if let Some(ref rule) = matched_rule {
            if let Some(rule_conns) = rule.connections {
                if rule_conns >= 1 {
                    final_conns = final_conns.min(rule_conns.clamp(1, 32));
                }
            }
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
            let task_limit_ref = {
                let mut map = self.task_speed_limits.write().await;
                map.entry(task_id.clone())
                    .or_insert_with(|| Arc::new(AtomicU64::new(task_snapshot.speed_limit_kbps)))
                    .clone()
            };
            task_limit_ref.store(task_snapshot.speed_limit_kbps, Ordering::Relaxed);
            let task_win_start_ref = Arc::new(AtomicU64::new(0));
            let task_win_bytes_ref = Arc::new(AtomicU64::new(0));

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
                let t_limit = task_limit_ref.clone();
                let t_win_start = task_win_start_ref.clone();
                let t_win_bytes = task_win_bytes_ref.clone();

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
                        t_limit,
                        t_win_start,
                        t_win_bytes,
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

    fn check_rate_window(
        limit_kbps: u64,
        written: u64,
        win_start_ms: &AtomicU64,
        win_bytes: &AtomicU64,
    ) -> Option<u64> {
        if limit_kbps == 0 {
            return None;
        }
        let budget = ((limit_kbps * 1024) / 4).max(4096);
        let now_ms = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map(|d| d.as_millis() as u64)
            .unwrap_or(0);
        let win_start = win_start_ms.load(Ordering::Relaxed);
        if now_ms.saturating_sub(win_start) >= 250 {
            win_start_ms.store(now_ms, Ordering::Relaxed);
            win_bytes.store(written, Ordering::Relaxed);
            None
        } else {
            let used = win_bytes.fetch_add(written, Ordering::Relaxed) + written;
            if used > budget {
                Some(250u64.saturating_sub(now_ms.saturating_sub(win_start)).clamp(15, 250))
            } else {
                None
            }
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
        task_limit_kbps: Arc<AtomicU64>,
        task_win_start_ms: Arc<AtomicU64>,
        task_win_bytes: Arc<AtomicU64>,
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
                                        let g_lim = speed_limit_kbps.load(Ordering::Relaxed);
                                        let t_lim = task_limit_kbps.load(Ordering::Relaxed);
                                        let sleep_g = Self::check_rate_window(g_lim, written as u64, &rate_window_start_ms, &rate_window_bytes);
                                        let sleep_t = Self::check_rate_window(t_lim, written as u64, &task_win_start_ms, &task_win_bytes);
                                        if let Some(rem_ms) = sleep_g.max(sleep_t) {
                                            if !stop_flag.load(Ordering::SeqCst) {
                                                tokio::time::sleep(Duration::from_millis(rem_ms)).await;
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

    pub fn is_playlist_url(raw_url: &str) -> bool {
        let lower = raw_url.trim().to_lowercase();
        if lower.contains("/playlist") || lower.contains("/sets/") || lower.contains("/album/") {
            return true;
        }
        if let Ok(parsed) = url::Url::parse(raw_url.trim()) {
            for (k, v) in parsed.query_pairs() {
                if k == "list" {
                    let lv = v.trim();
                    if !lv.is_empty() && !lv.to_ascii_uppercase().starts_with("RD") {
                        return true;
                    }
                }
            }
        }
        false
    }

    pub fn build_yt_dlp_args(
        url: &str,
        out_dir: &Path,
        format_id: &str,
        opts: Option<&MediaOptions>,
        ffmpeg_dir: Option<&Path>,
        proxy_url: &str,
        user_agent: Option<&str>,
    ) -> (Vec<String>, PathBuf) {
        let container = opts
            .map(|o| o.container.trim().to_lowercase())
            .unwrap_or_default();
        let audio_lang = opts
            .map(|o| o.audio_lang.trim().to_string())
            .filter(|s| !s.is_empty() && !s.eq_ignore_ascii_case("auto"))
            .unwrap_or_default();

        let is_audio = matches!(container.as_str(), "mp3" | "m4a")
            || (container.is_empty() && format_id.contains("bestaudio") && !format_id.contains("video"));

        let base_fmt = if format_id.is_empty() || format_id == "prompt" {
            if is_audio {
                "bestaudio/best".to_string()
            } else {
                "bestvideo[ext=mp4]+bestaudio[ext=m4a]/bestvideo+bestaudio/best[ext=mp4]/best".to_string()
            }
        } else if is_audio && format_id.contains("video") {
            "bestaudio/best".to_string()
        } else {
            format_id.to_string()
        };

        let fmt = if !audio_lang.is_empty() {
            if is_audio {
                format!("bestaudio[language={}]/bestaudio/best", audio_lang)
            } else if base_fmt.contains("+bestaudio[ext=m4a]") {
                format!(
                    "{}+bestaudio[language={}]/bestvideo+bestaudio[language={}]/bestvideo+bestaudio/best",
                    base_fmt.split("+bestaudio").next().unwrap_or("bestvideo"),
                    audio_lang,
                    audio_lang
                )
            } else if base_fmt.contains("+bestaudio") {
                format!(
                    "{}+bestaudio[language={}]/bestvideo+bestaudio/best",
                    base_fmt.split("+bestaudio").next().unwrap_or("bestvideo"),
                    audio_lang
                )
            } else {
                base_fmt
            }
        } else {
            base_fmt
        };

        let download_playlist = opts.map(|o| o.download_playlist).unwrap_or(false);
        let target_dir = if download_playlist {
            let folder_name = opts
                .map(|o| Self::sanitize_folder_component(&o.playlist_title))
                .filter(|s| !s.is_empty())
                .unwrap_or_else(|| "Playlist".to_string());
            out_dir.join(folder_name)
        } else {
            out_dir.to_path_buf()
        };

        let out_template = if download_playlist {
            target_dir
                .join("%(playlist_index)02d - %(title).90s.%(ext)s")
                .to_string_lossy()
                .to_string()
        } else {
            target_dir
                .join("%(title).100s.%(ext)s")
                .to_string_lossy()
                .to_string()
        };

        let mut args = vec![
            "--newline".to_string(),
            if download_playlist { "--yes-playlist".to_string() } else { "--no-playlist".to_string() },
            "--windows-filenames".to_string(),
            "-f".to_string(),
            fmt,
            "-o".to_string(),
            out_template,
        ];

        if download_playlist {
            if let Some(items) = opts.map(|o| o.playlist_items.trim()).filter(|s| !s.is_empty()) {
                args.extend(["--playlist-items".to_string(), items.to_string()]);
            }
        }

        if is_audio {
            let audio_ext = if container == "m4a" { "m4a" } else { "mp3" };
            args.extend([
                "-x".to_string(),
                "--audio-format".to_string(),
                audio_ext.to_string(),
            ]);
        } else {
            let merge_ext = if container == "mkv" { "mkv" } else { "mp4" };
            args.extend([
                "--merge-output-format".to_string(),
                merge_ext.to_string(),
            ]);
        }

        if let Some(o) = opts {
            if o.subtitles_enabled {
                args.push("--write-subs".to_string());
                if o.include_auto_subs {
                    args.push("--write-auto-subs".to_string());
                }
                let langs = if o.subtitle_langs.trim().is_empty() {
                    "en"
                } else {
                    o.subtitle_langs.trim()
                };
                args.extend(["--sub-langs".to_string(), langs.to_string()]);
                if o.embed_subtitles && !is_audio {
                    args.push("--embed-subs".to_string());
                } else {
                    args.extend(["--convert-subs".to_string(), "srt".to_string()]);
                }
            }
            if o.embed_thumbnail {
                args.push("--embed-thumbnail".to_string());
            }
            if o.embed_metadata {
                args.push("--embed-metadata".to_string());
                args.push("--embed-chapters".to_string());
            }
            let c_start = o.clip_start.trim();
            let c_end = o.clip_end.trim();
            if !c_start.is_empty() || !c_end.is_empty() {
                let s_val = if c_start.is_empty() { "0" } else { c_start };
                let e_val = if c_end.is_empty() { "inf" } else { c_end };
                args.extend([
                    "--download-sections".to_string(),
                    format!("*{}-{}", s_val, e_val),
                    "--force-keyframes-at-cuts".to_string(),
                ]);
            }
        }

        if let Some(ff_dir) = ffmpeg_dir {
            args.extend([
                "--ffmpeg-location".to_string(),
                ff_dir.to_string_lossy().to_string(),
            ]);
        }
        if !proxy_url.trim().is_empty() {
            args.extend(["--proxy".to_string(), proxy_url.trim().to_string()]);
        }
        if let Some(ua) = user_agent.map(str::trim).filter(|s| !s.is_empty()) {
            args.extend(["--user-agent".to_string(), ua.to_string()]);
        }
        args.push(url.to_string());
        (args, target_dir)
    }

    async fn run_media_task(&self, task_id: String, task: DownloadTask, stop_flag: Arc<AtomicBool>) {
        let out_dir = Path::new(&task.save_path)
            .parent()
            .unwrap_or_else(|| Path::new("."))
            .to_path_buf();
        let _ = fs::create_dir_all(&out_dir);

        let mut yt_dlp_bin = match self.ensure_yt_dlp(Some(&task_id), Some(&stop_flag)).await {
            Ok(p) => p,
            Err(_) => {
                let paused = stop_flag.load(Ordering::SeqCst);
                if let Some(t) = self.tasks.write().await.get_mut(&task_id) {
                    if paused {
                        t.status = TaskStatus::Paused;
                        t.error_message.clear();
                    } else {
                        t.status = TaskStatus::Error;
                        t.error_message = MEDIA_ENGINE_MISSING_MSG.to_string();
                    }
                    t.speed_bps = 0.0;
                }
                self.save_state().await;
                self.emit_tasks().await;
                self.promote_queued_tasks().await;
                return;
            }
        };
        let ffmpeg_dir = self
            .ensure_ffmpeg(Some(&task_id), Some(&stop_flag))
            .await
            .and_then(|p| p.parent().map(|d| d.to_path_buf()));

        if stop_flag.load(Ordering::SeqCst) {
            if let Some(t) = self.tasks.write().await.get_mut(&task_id) {
                t.status = TaskStatus::Paused;
                t.error_message.clear();
                t.speed_bps = 0.0;
            }
            self.save_state().await;
            self.emit_tasks().await;
            self.promote_queued_tasks().await;
            return;
        }
        let settings_now = self.settings.read().await.clone();
        let media_rule = Self::match_site_rule(&settings_now.site_rules, &task.original_url);
        let proxy_url = media_rule
            .and_then(|r| r.proxy_url.as_deref())
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .unwrap_or_else(|| settings_now.proxy_url.trim())
            .to_string();
        let user_agent = media_rule.and_then(|r| r.user_agent.as_deref());

        let (args, target_dir) = Self::build_yt_dlp_args(
            &task.original_url,
            &out_dir,
            &task.format_id,
            task.media_options.as_ref(),
            ffmpeg_dir.as_deref(),
            &proxy_url,
            user_agent,
        );
        let _ = fs::create_dir_all(&target_dir);
        let is_playlist = task.media_options.as_ref().map(|o| o.download_playlist).unwrap_or(false);

        let path_report_file = std::env::temp_dir().join(format!("falcondm_ytpath_{}.txt", task_id));
        let _ = fs::remove_file(&path_report_file);
        let path_report_arg = path_report_file.to_string_lossy().to_string();

        let mut run_args = Vec::new();
        if YT_DLP_NO_CHECK_CERT.load(Ordering::Relaxed) {
            run_args.push("--no-check-certificates".to_string());
        }
        run_args.extend([
            "--print-to-file".to_string(),
            "after_move:filepath".to_string(),
            path_report_arg.clone(),
        ]);
        run_args.extend(args.clone());

        let mut outcome = self.run_yt_dlp_stream(&task_id, &yt_dlp_bin, &run_args, &stop_flag).await;
        if outcome.is_err() {
            match self.force_reinstall_yt_dlp(Some(&task_id)).await {
                Ok(repaired_bin) => {
                    yt_dlp_bin = repaired_bin;
                    let _ = fs::remove_file(&path_report_file);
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
                    let _ = fs::remove_file(&path_report_file);
                    let mut retry_args = vec![
                        "--no-check-certificates".to_string(),
                        "--print-to-file".to_string(),
                        "after_move:filepath".to_string(),
                        path_report_arg.clone(),
                    ];
                    retry_args.extend(args.iter().cloned());
                    outcome = self.run_yt_dlp_stream(&task_id, &yt_dlp_bin, &retry_args, &stop_flag).await;
                }
            }
        }

        // Login-required media: retry once using the browser session cookies captured by the extension.
        let needs_login = matches!(outcome, Ok(Some(ref e)) if Self::needs_login_retry(e));
        if needs_login && !stop_flag.load(Ordering::SeqCst) {
            let cookie_header = task
                .headers
                .iter()
                .find(|(k, _)| k.eq_ignore_ascii_case("cookie"))
                .map(|(_, v)| v.trim().to_string())
                .filter(|v| !v.is_empty());
            let host = url::Url::parse(&task.original_url)
                .ok()
                .and_then(|u| u.host_str().map(|h| h.to_string()));
            if let (Some(cookie_header), Some(host)) = (cookie_header, host) {
                let cookie_file = std::env::temp_dir().join(format!("falcondm_cookies_{}.txt", task_id));
                let domain = Self::cookie_domain_for_host(&host);
                if fs::write(&cookie_file, Self::build_netscape_cookie_file(&domain, &cookie_header)).is_ok() {
                    if let Some(t) = self.tasks.write().await.get_mut(&task_id) {
                        t.error_message = "Retrying with your browser login...".to_string();
                    }
                    self.emit_tasks().await;
                    let _ = fs::remove_file(&path_report_file);
                    let mut login_args = Vec::new();
                    if YT_DLP_NO_CHECK_CERT.load(Ordering::Relaxed) {
                        login_args.push("--no-check-certificates".to_string());
                    }
                    login_args.extend([
                        "--print-to-file".to_string(),
                        "after_move:filepath".to_string(),
                        path_report_arg.clone(),
                        "--cookies".to_string(),
                        cookie_file.to_string_lossy().to_string(),
                    ]);
                    login_args.extend(args.iter().cloned());
                    outcome = self.run_yt_dlp_stream(&task_id, &yt_dlp_bin, &login_args, &stop_flag).await;
                }
                let _ = fs::remove_file(&cookie_file);
            }
        }

        let reported_final_path = if !is_playlist {
            fs::read_to_string(&path_report_file)
                .ok()
                .and_then(|content| {
                    content
                        .lines()
                        .map(str::trim)
                        .filter(|l| !l.is_empty())
                        .last()
                        .map(|s| s.to_string())
                })
                .filter(|p| Path::new(p).exists())
        } else {
            None
        };
        let _ = fs::remove_file(&path_report_file);

        match outcome {
            Ok(None) => {
                if let Some(t) = self.tasks.write().await.get_mut(&task_id) {
                    t.status = TaskStatus::Completed;
                    t.progress_pct = 100.0;
                    t.speed_bps = 0.0;
                    t.error_message.clear();
                    if is_playlist {
                        t.save_path = target_dir.to_string_lossy().to_string();
                        if let Some(title) = t.media_options.as_ref().map(|o| o.playlist_title.trim()).filter(|s| !s.is_empty()) {
                            t.filename = title.to_string();
                        }
                    } else {
                        if let Some(ref reported) = reported_final_path {
                            t.save_path = reported.clone();
                            t.filename = Path::new(reported)
                                .file_name()
                                .map(|n| n.to_string_lossy().to_string())
                                .unwrap_or_else(|| t.filename.clone());
                            t.category = detect_category(&t.filename, &t.original_url);
                        }
                        if let Ok(meta) = fs::metadata(&t.save_path) {
                            t.file_size = meta.len();
                            t.downloaded_bytes = meta.len();
                        }
                    }
                }
                self.handle_task_finished(&task_id).await;
            }
            Ok(Some(err_text)) => {
                if let Some(t) = self.tasks.write().await.get_mut(&task_id) {
                    if t.status != TaskStatus::Paused {
                        t.status = TaskStatus::Error;
                        t.error_message = Self::friendly_media_error(&err_text);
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

    /// True when yt-dlp failed because the media needs a logged-in session.
    pub fn needs_login_retry(err_text: &str) -> bool {
        let l = err_text.to_lowercase();
        [
            "login required",
            "log in",
            "login",
            "sign in",
            "cookies",
            "private video",
            "registered users",
            "this video is only available for",
            "you must be logged",
            "authentication",
        ]
        .iter()
        .any(|p| l.contains(p))
    }

    /// Cookie domain for a host, e.g. `www.facebook.com` -> `.facebook.com`, `www.bbc.co.uk` -> `.bbc.co.uk`.
    pub fn cookie_domain_for_host(host: &str) -> String {
        let host = host.trim().trim_end_matches('.').to_lowercase();
        let labels: Vec<&str> = host.split('.').filter(|s| !s.is_empty()).collect();
        let keep = if labels.len() >= 3
            && labels[labels.len() - 1].len() == 2
            && labels[labels.len() - 2].len() <= 3
        {
            3
        } else {
            2
        };
        let start = labels.len().saturating_sub(keep);
        format!(".{}", labels[start..].join("."))
    }

    /// Converts a browser `Cookie:` header into a Netscape cookies.txt file for yt-dlp.
    pub fn build_netscape_cookie_file(domain: &str, cookie_header: &str) -> String {
        let mut out = String::from("# Netscape HTTP Cookie File\n");
        let expiry = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map(|d| d.as_secs() + 86_400)
            .unwrap_or(0);
        for pair in cookie_header.split(';') {
            let Some((name, value)) = pair.split_once('=') else { continue };
            let (name, value) = (name.trim(), value.trim());
            if name.is_empty() || name.contains(['\t', '\n', '\r']) || value.contains(['\t', '\n', '\r']) {
                continue;
            }
            out.push_str(&format!("{}\tTRUE\t/\tTRUE\t{}\t{}\t{}\n", domain, expiry, name, value));
        }
        out
    }

    /// Turns raw yt-dlp error output into a short message a normal user can act on.
    pub fn friendly_media_error(err_text: &str) -> String {
        let raw_line = err_text
            .lines()
            .rev()
            .find(|l| l.trim_start().starts_with("ERROR:"))
            .map(|l| l.trim().to_string())
            .filter(|s| !s.is_empty());
        let l = raw_line.as_deref().unwrap_or(err_text).to_lowercase();
        let msg = if Self::needs_login_retry(&l) {
            "This video needs you to be logged in. Open it in your browser while signed in, then send it to FalconDM again."
        } else if l.contains("not available in your country") || l.contains("geo restrict") || l.contains("geo-restrict") {
            "This video is blocked in your region. Try setting a proxy in Settings."
        } else if l.contains("unsupported url") {
            "This website isn't supported for video downloads. Try the direct file link instead."
        } else if l.contains("requested format is not available") {
            "The selected quality isn't available. Retry and choose Best quality."
        } else if l.contains("http error 403") || l.contains("forbidden") {
            "The site refused the download (403). Open the page again in your browser and retry."
        } else if l.contains("http error 404")
            || l.contains("video unavailable")
            || l.contains("video is unavailable")
            || l.contains("has been removed")
            || l.contains("does not exist")
        {
            "This video is unavailable or was removed."
        } else if l.contains("no space left") || l.contains("disk full") {
            "Not enough disk space. Free some space and retry."
        } else if l.contains("unable to download webpage") || l.contains("timed out") || l.contains("getaddrinfo") || l.contains("connection") {
            "Couldn't connect to the site. Check your internet connection and retry."
        } else {
            return raw_line.unwrap_or_else(|| "Video download failed. Please retry.".to_string());
        };
        msg.to_string()
    }

    /// Extracts the release tag from a GitHub `/releases/tag/<tag>` URL.
    pub fn parse_release_tag(url: &str) -> Option<String> {
        let idx = url.find("/releases/tag/")?;
        let tag = url[idx + "/releases/tag/".len()..]
            .split(['?', '#', '/'])
            .next()?
            .trim();
        if tag.is_empty() { None } else { Some(tag.to_string()) }
    }

    /// Keeps yt-dlp current so sites like YouTube/Facebook keep working. Checks at most every 3 days.
    pub async fn auto_update_yt_dlp(&self) {
        let bin_dir = dirs::data_local_dir()
            .unwrap_or_else(|| PathBuf::from("."))
            .join("FalconDM")
            .join("bin");
        let _ = fs::create_dir_all(&bin_dir);
        let stamp = bin_dir.join(".ytdlp_update_check");
        let recently_checked = fs::metadata(&stamp)
            .and_then(|m| m.modified())
            .ok()
            .and_then(|t| SystemTime::now().duration_since(t).ok())
            .map(|age| age.as_secs() < 3 * 86_400)
            .unwrap_or(false);
        if recently_checked {
            return;
        }
        if self.tasks.read().await.values().any(|t| t.status == TaskStatus::Downloading) {
            return;
        }
        let Some(current_bin) = Self::find_existing_binary("yt-dlp.exe") else { return };

        let mut cmd = Command::new(&current_bin);
        cmd.arg("--version")
            .stdin(std::process::Stdio::null())
            .stdout(std::process::Stdio::piped())
            .stderr(std::process::Stdio::null());
        #[cfg(windows)]
        {
            const CREATE_NO_WINDOW: u32 = 0x08000000;
            cmd.creation_flags(CREATE_NO_WINDOW);
        }
        let current = match tokio::time::timeout(Duration::from_secs(30), cmd.output()).await {
            Ok(Ok(out)) => String::from_utf8_lossy(&out.stdout).trim().to_string(),
            _ => return,
        };

        let client = self.build_http_client(false).await;
        let latest = match client
            .get("https://github.com/yt-dlp/yt-dlp/releases/latest")
            .timeout(Duration::from_secs(20))
            .send()
            .await
        {
            Ok(resp) => Self::parse_release_tag(resp.url().as_str()),
            Err(_) => None,
        };
        let Some(latest) = latest else { return };
        let _ = fs::write(&stamp, &latest);

        let log = |line: String| {
            if let Some(dir) = self.state_path.parent() {
                if let Ok(mut f) = OpenOptions::new().create(true).append(true).open(dir.join("bridge.log")) {
                    let ts = SystemTime::now().duration_since(UNIX_EPOCH).map(|d| d.as_secs()).unwrap_or(0);
                    let _ = writeln!(f, "[{}] {}", ts, line);
                }
            }
        };
        if current.is_empty() || current == latest {
            log(format!("yt-dlp auto-update: up to date ({})", current));
            return;
        }
        let _guard = TOOL_INSTALL_LOCK.lock().await;
        match self.download_yt_dlp_to_bin(None, "Updating yt-dlp.exe", None).await {
            Ok(_) => log(format!("yt-dlp auto-update: {} -> {}", current, latest)),
            Err(e) => log(format!("yt-dlp auto-update failed: {}", e)),
        }
    }

    pub fn decode_process_line(bytes: &[u8]) -> String {
        let mut end = bytes.len();
        while end > 0 && (bytes[end - 1] == b'\n' || bytes[end - 1] == b'\r') {
            end -= 1;
        }
        let trimmed = &bytes[..end];
        if let Ok(s) = std::str::from_utf8(trimmed) {
            return s.to_string();
        }
        const CP1252_80_9F: [char; 32] = [
            '\u{20AC}', '\u{0081}', '\u{201A}', '\u{0192}', '\u{201E}', '\u{2026}', '\u{2020}',
            '\u{2021}', '\u{02C6}', '\u{2030}', '\u{0160}', '\u{2039}', '\u{0152}', '\u{008D}',
            '\u{017D}', '\u{008F}', '\u{0090}', '\u{2018}', '\u{2019}', '\u{201C}', '\u{201D}',
            '\u{2022}', '\u{2013}', '\u{2014}', '\u{02DC}', '\u{2122}', '\u{0161}', '\u{203A}',
            '\u{0153}', '\u{009D}', '\u{017E}', '\u{0178}',
        ];
        let mut out = String::with_capacity(trimmed.len());
        for &b in trimmed {
            if (0x80..=0x9F).contains(&b) {
                out.push(CP1252_80_9F[(b - 0x80) as usize]);
            } else {
                out.push(b as char);
            }
        }
        out
    }

    pub fn is_usable_dest_filename(name: &str) -> bool {
        let trimmed = name.trim();
        let stem = match trimmed.rsplit_once('.') {
            Some((s, _)) => s,
            None => trimmed,
        };
        stem.chars()
            .any(|c| !c.is_whitespace() && c != '?' && c != '\u{FFFD}')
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
            .stdin(std::process::Stdio::null())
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
        let item_re = regex::Regex::new(r"\[download\]\s+Downloading item\s+(\d+)\s+of\s+(\d+)").unwrap();

        let stderr_handle = child.stderr.take().map(|stderr| {
            tokio::spawn(async move {
                let mut reader = AsyncBufReader::new(stderr);
                let mut buf = Vec::new();
                let mut lines = Vec::new();
                loop {
                    buf.clear();
                    match reader.read_until(b'\n', &mut buf).await {
                        Ok(0) | Err(_) => break,
                        Ok(_) => lines.push(DownloadManager::decode_process_line(&buf)),
                    }
                }
                lines.join("\n")
            })
        });

        if let Some(stdout) = child.stdout.take() {
            let mut reader = AsyncBufReader::new(stdout);
            let mut buf = Vec::new();
            loop {
                buf.clear();
                match reader.read_until(b'\n', &mut buf).await {
                    Ok(0) | Err(_) => break,
                    Ok(_) => {}
                }
                let line = Self::decode_process_line(&buf);
                if stop_flag.load(Ordering::SeqCst) {
                    let _ = child.kill().await;
                    return Ok(Some("Paused".to_string()));
                }
                if let Some(caps) = item_re.captures(&line) {
                    let cur = caps.get(1).map(|m| m.as_str()).unwrap_or("1");
                    let tot = caps.get(2).map(|m| m.as_str()).unwrap_or("?");
                    if let Some(t) = self.tasks.write().await.get_mut(task_id) {
                        t.error_message = format!("Downloading item {} of {}", cur, tot);
                    }
                    self.emit_tasks().await;
                }
                if let Some(caps) = dest_re.captures(&line) {
                    let dest = caps
                        .get(1)
                        .unwrap()
                        .as_str()
                        .trim()
                        .trim_matches('"')
                        .to_string();
                    let candidate_name = Path::new(&dest)
                        .file_name()
                        .map(|n| n.to_string_lossy().to_string())
                        .unwrap_or_default();
                    if Self::is_usable_dest_filename(&candidate_name) {
                        if let Some(t) = self.tasks.write().await.get_mut(task_id) {
                            t.save_path = dest.clone();
                            t.filename = candidate_name;
                            t.category = detect_category(&t.filename, &t.original_url);
                        }
                        self.emit_tasks().await;
                    }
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
        let yt_dlp_bin = match self.ensure_yt_dlp(None, None).await {
            Ok(p) => p,
            Err(_) => PathBuf::from("yt-dlp"),
        };
        let looks_like_playlist = Self::is_playlist_url(url);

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

        let build_probe_args = |no_cert: bool, flat: bool| {
            let mut a = Vec::new();
            if no_cert {
                a.push("--no-check-certificates".to_string());
            }
            if !proxy_url.is_empty() {
                a.extend(["--proxy".to_string(), proxy_url.clone()]);
            }
            a.push("--dump-single-json".to_string());
            if flat {
                a.push("--flat-playlist".to_string());
            } else {
                a.push("--no-playlist".to_string());
            }
            a.push(url.to_string());
            a
        };

        let run_probe = |args: Vec<String>| {
            let bin = yt_dlp_bin.clone();
            async move {
                let mut cmd = Command::new(&bin);
                cmd.args(&args)
                    .env("PYTHONUNBUFFERED", "1")
                    .env("PYTHONUTF8", "1")
                    .env("PYTHONIOENCODING", "utf-8")
                    .stdin(std::process::Stdio::null());
                #[cfg(windows)]
                {
                    const CREATE_NO_WINDOW: u32 = 0x08000000;
                    cmd.creation_flags(CREATE_NO_WINDOW);
                }
                cmd.output().await
            }
        };

        let mut output = run_probe(build_probe_args(YT_DLP_NO_CHECK_CERT.load(Ordering::Relaxed), looks_like_playlist)).await;
        if let Ok(ref out) = output {
            if !out.status.success() {
                let err_str = String::from_utf8_lossy(&out.stderr).to_lowercase();
                if err_str.contains("certificate_verify_failed")
                    || err_str.contains("unable to get local issuer certificate")
                    || err_str.contains("ssl:")
                {
                    YT_DLP_NO_CHECK_CERT.store(true, Ordering::Relaxed);
                    output = run_probe(build_probe_args(true, looks_like_playlist)).await;
                }
            }
        }

        match output {
            Ok(out) if out.status.success() => {
                if let Ok(val) = serde_json::from_slice::<serde_json::Value>(&out.stdout) {
                    let is_pl = looks_like_playlist
                        && (val["_type"].as_str() == Some("playlist")
                            || val["entries"].as_array().map(|a| a.len() > 1).unwrap_or(false));

                    let title = val["title"].as_str().unwrap_or("Media Video").to_string();
                    let uploader = val["uploader"]
                        .as_str()
                        .or_else(|| val["channel"].as_str())
                        .unwrap_or("Unknown")
                        .to_string();
                    let dur_sec = val["duration"].as_u64().unwrap_or(0);
                    let duration = if dur_sec > 0 {
                        format!("{}:{:02}", dur_sec / 60, dur_sec % 60)
                    } else if is_pl {
                        "Playlist".to_string()
                    } else {
                        "Unknown".to_string()
                    };
                    let thumbnail = val["thumbnail"].as_str().unwrap_or("").to_string();

                    let mut entries = Vec::new();
                    if is_pl {
                        if let Some(arr) = val["entries"].as_array() {
                            for (i, item) in arr.iter().take(200).enumerate() {
                                let d = item["duration"].as_f64().unwrap_or(0.0) as u64;
                                let d_str = if d > 0 { format!("{}:{:02}", d / 60, d % 60) } else { String::new() };
                                let e_title = item["title"]
                                    .as_str()
                                    .unwrap_or("Playlist Video")
                                    .to_string();
                                let e_id = item["id"].as_str().unwrap_or("").to_string();
                                let e_url = item["url"]
                                    .as_str()
                                    .or_else(|| item["webpage_url"].as_str())
                                    .unwrap_or("")
                                    .to_string();
                                entries.push(PlaylistEntry {
                                    index: i + 1,
                                    id: e_id,
                                    title: e_title,
                                    duration: d_str,
                                    url: e_url,
                                });
                            }
                        }
                    }

                    let mut subtitles = Vec::new();
                    let mut seen_subs = std::collections::HashSet::new();
                    if let Some(obj) = val["subtitles"].as_object() {
                        for (lang, tracks) in obj.iter().take(24) {
                            if lang == "live_chat" || !seen_subs.insert(lang.clone()) {
                                continue;
                            }
                            let label = tracks
                                .as_array()
                                .and_then(|a| a.first())
                                .and_then(|t| t["name"].as_str())
                                .unwrap_or(lang)
                                .to_string();
                            subtitles.push(SubtitleTrack {
                                lang: lang.clone(),
                                label,
                                auto: false,
                            });
                        }
                    }
                    if let Some(obj) = val["automatic_captions"].as_object() {
                        for lang in ["en", "bn", "hi", "es", "fr", "de", "ar", "ja"] {
                            if let Some(tracks) = obj.get(lang) {
                                if seen_subs.insert(lang.to_string()) {
                                    let label = tracks
                                        .as_array()
                                        .and_then(|a| a.first())
                                        .and_then(|t| t["name"].as_str())
                                        .unwrap_or(lang)
                                        .to_string();
                                    subtitles.push(SubtitleTrack {
                                        lang: lang.to_string(),
                                        label: format!("{} (Auto)", label),
                                        auto: true,
                                    });
                                }
                            }
                        }
                    }

                    let mut audio_tracks = Vec::new();
                    let mut seen_audio = std::collections::HashSet::new();
                    let mut detected_heights = std::collections::BTreeSet::new();
                    if let Some(fmts) = val["formats"].as_array() {
                        for f in fmts {
                            let vcodec = f["vcodec"].as_str().unwrap_or("none");
                            let acodec = f["acodec"].as_str().unwrap_or("none");
                            if vcodec != "none" {
                                if let Some(h) = f["height"].as_u64() {
                                    if matches!(h, 2160 | 1440 | 1080 | 720 | 480 | 360) {
                                        detected_heights.insert(h);
                                    }
                                }
                            } else if acodec != "none" {
                                if let Some(lang) = f["language"].as_str().filter(|l| !l.trim().is_empty()) {
                                    if seen_audio.insert(lang.to_string()) {
                                        let abr = f["abr"].as_f64().unwrap_or(0.0) as u32;
                                        let fid = f["format_id"].as_str().unwrap_or("").to_string();
                                        let note = f["format_note"].as_str().unwrap_or("");
                                        audio_tracks.push(AudioTrack {
                                            format_id: fid,
                                            lang: lang.to_string(),
                                            label: if note.is_empty() {
                                                lang.to_uppercase()
                                            } else {
                                                format!("{} ({})", lang.to_uppercase(), note)
                                            },
                                            abr,
                                        });
                                    }
                                }
                            }
                        }
                    }

                    let mut rich_formats = vec![MediaFormat {
                        format_id: "bestvideo[ext=mp4]+bestaudio[ext=m4a]/bestvideo+bestaudio/best[ext=mp4]/best".to_string(),
                        label: "Best Available Quality (Auto MP4)".to_string(),
                        ext: "mp4".to_string(),
                    }];
                    if detected_heights.is_empty() {
                        rich_formats.extend(formats.iter().skip(1).cloned());
                    } else {
                        for h in detected_heights.iter().rev() {
                            rich_formats.push(MediaFormat {
                                format_id: format!("bestvideo[height<={}]+bestaudio/best[height<={}]", h, h),
                                label: format!("{}p{} (MP4)", h, if *h >= 2160 { " 4K" } else if *h == 1080 { " Full HD" } else if *h == 720 { " HD" } else { "" }),
                                ext: "mp4".to_string(),
                            });
                        }
                        rich_formats.push(MediaFormat {
                            format_id: "bestaudio/best".to_string(),
                            label: "Audio Only (320kbps MP3)".to_string(),
                            ext: "mp3".to_string(),
                        });
                    }

                    let playlist_count = if is_pl {
                        val["playlist_count"]
                            .as_u64()
                            .map(|n| n as usize)
                            .unwrap_or(entries.len())
                    } else {
                        0
                    };
                    let playlist_title = if is_pl { title.clone() } else { String::new() };

                    return MediaProbeResult {
                        title,
                        uploader,
                        duration,
                        thumbnail,
                        formats: rich_formats,
                        error: String::new(),
                        is_playlist: is_pl,
                        playlist_title,
                        playlist_count,
                        entries,
                        subtitles,
                        audio_tracks,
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
            is_playlist: false,
            playlist_title: String::new(),
            playlist_count: 0,
            entries: Vec::new(),
            subtitles: Vec::new(),
            audio_tracks: Vec::new(),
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
        if self.settings.read().await.auto_check_updates {
            let updater = self.clone();
            tokio::spawn(async move {
                tokio::time::sleep(Duration::from_secs(45)).await;
                updater.auto_update_yt_dlp().await;
            });
        }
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
                        let is_magnet_clip = lower.starts_with("magnet:?") && !lower.contains('\n') && trimmed.len() < 4096;
                        let is_http_clip = (lower.starts_with("http://") || lower.starts_with("https://"))
                            && !lower.contains('\n')
                            && trimmed.len() < 1024;
                        if is_magnet_clip || is_http_clip {
                            let path_part = lower.split('?').next().unwrap_or("");
                            let dl_exts = [
                                ".zip", ".rar", ".7z", ".tar", ".gz", ".exe", ".msi", ".iso",
                                ".mp4", ".mkv", ".mp3", ".flac", ".pdf", ".apk", ".dmg", ".bin",
                                ".torrent",
                            ];
                            let matches_ext = dl_exts.iter().any(|e| path_part.ends_with(e));
                            let already_tracked = self
                                .tasks
                                .read()
                                .await
                                .values()
                                .any(|t| t.original_url == trimmed || t.url == trimmed);
                            if (is_magnet_clip || matches_ext || is_media_site(&trimmed)) && !already_tracked {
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

    pub async fn build_http_client_for(
        &self,
        insecure: bool,
        proxy_override: Option<&str>,
        ua_override: Option<&str>,
    ) -> reqwest::Client {
        let global_proxy = self.settings.read().await.proxy_url.trim().to_string();
        let proxy_url = proxy_override
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .unwrap_or(global_proxy.as_str());
        let ua = ua_override
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .unwrap_or("Mozilla/5.0 (Windows NT 10.0; Win64; x64) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/131.0.0.0 Safari/537.36 FalconDM/3.2");

        if !proxy_url.is_empty() || ua_override.is_some() {
            let mut builder = reqwest::Client::builder()
                .user_agent(ua)
                .connect_timeout(Duration::from_secs(15))
                .danger_accept_invalid_certs(insecure);
            if !proxy_url.is_empty() {
                if let Ok(proxy) = reqwest::Proxy::all(proxy_url) {
                    builder = builder.proxy(proxy);
                }
            }
            if let Ok(c) = builder.build() {
                return c;
            }
        }
        if insecure {
            self.insecure_client.clone()
        } else {
            self.client.clone()
        }
    }

    pub async fn build_http_client(&self, insecure: bool) -> reqwest::Client {
        self.build_http_client_for(insecure, None, None).await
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
            .ensure_ffmpeg(Some(task_id), None)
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

    fn is_recently_installed(path: &Path, max_age_secs: u64) -> bool {
        if !Self::is_valid_binary(path) {
            return false;
        }
        fs::metadata(path)
            .and_then(|m| m.modified())
            .ok()
            .and_then(|t| SystemTime::now().duration_since(t).ok())
            .map(|age| age.as_secs() < max_age_secs)
            .unwrap_or(false)
    }

    async fn emit_media_engine_progress(&self, task_id: Option<&str>, msg: &str) {
        if let Some(tid) = task_id {
            if let Some(t) = self.tasks.write().await.get_mut(tid) {
                t.error_message = msg.to_string();
            }
            self.emit_tasks().await;
        }
        if let Some(handle) = self.app_handle.read().await.as_ref() {
            if !handle.webview_windows().is_empty() {
                let _ = handle.emit("media-repair-progress", serde_json::json!({ "message": msg }));
            }
        }
    }

    async fn download_to_part_with_progress(
        &self,
        url: &str,
        tmp_path: &Path,
        label: &str,
        task_id: Option<&str>,
        stop_flag: Option<&Arc<AtomicBool>>,
    ) -> Result<u64, String> {
        let client = self.build_http_client(false).await;
        let resp = client
            .get(url)
            .timeout(Duration::from_secs(300))
            .send()
            .await
            .map_err(|e| format!("Failed to reach {}: {}", label, e))?;
        if !resp.status().is_success() {
            return Err(format!("{} download failed with HTTP {}", label, resp.status()));
        }
        let total_bytes = resp.content_length().unwrap_or(0);
        let mut file = File::create(tmp_path)
            .map_err(|e| format!("Failed creating {}: {}", tmp_path.display(), e))?;
        let mut stream = resp.bytes_stream();
        let mut downloaded: u64 = 0;
        let started = Instant::now();
        let mut last_emit = Instant::now() - Duration::from_secs(1);

        self.emit_media_engine_progress(task_id, &format!("Downloading {}...", label)).await;

        let mut transfer_err: Option<String> = None;
        loop {
            if stop_flag.map(|f| f.load(Ordering::SeqCst)).unwrap_or(false) {
                transfer_err = Some("Cancelled".to_string());
                break;
            }
            let next = match tokio::time::timeout(Duration::from_secs(30), stream.next()).await {
                Ok(n) => n,
                Err(_) => {
                    transfer_err = Some(format!("{} download timed out (stalled >30s).", label));
                    break;
                }
            };
            let Some(chunk_res) = next else {
                break;
            };
            let chunk = match chunk_res {
                Ok(c) => c,
                Err(e) => {
                    transfer_err = Some(format!("Failed reading {} stream: {}", label, e));
                    break;
                }
            };
            if let Err(e) = file.write_all(&chunk) {
                transfer_err = Some(format!("Failed writing {}: {}", label, e));
                break;
            }
            downloaded += chunk.len() as u64;

            if last_emit.elapsed() >= Duration::from_millis(250) {
                last_emit = Instant::now();
                let secs = started.elapsed().as_secs_f64().max(0.1);
                let mb_s = (downloaded as f64 / (1024.0 * 1024.0)) / secs;
                let msg = if total_bytes > 0 {
                    let pct = (downloaded as f64 * 100.0 / total_bytes as f64).min(99.9);
                    format!(
                        "{}: {:.0}% ({:.1} / {:.1} MB) • {:.1} MB/s",
                        label,
                        pct,
                        downloaded as f64 / (1024.0 * 1024.0),
                        total_bytes as f64 / (1024.0 * 1024.0),
                        mb_s
                    )
                } else {
                    format!(
                        "{}: {:.1} MB • {:.1} MB/s",
                        label,
                        downloaded as f64 / (1024.0 * 1024.0),
                        mb_s
                    )
                };
                self.emit_media_engine_progress(task_id, &msg).await;
            }
        }

        if let Some(err) = transfer_err {
            drop(file);
            let _ = fs::remove_file(tmp_path);
            self.emit_media_engine_progress(task_id, "").await;
            return Err(err);
        }
        if let Err(e) = file.flush() {
            drop(file);
            let _ = fs::remove_file(tmp_path);
            self.emit_media_engine_progress(task_id, "").await;
            return Err(format!("Failed flushing {}: {}", label, e));
        }
        Ok(downloaded)
    }

    pub async fn force_reinstall_yt_dlp(&self, task_id: Option<&str>) -> Result<PathBuf, String> {
        let _guard = TOOL_INSTALL_LOCK.lock().await;
        self.download_yt_dlp_to_bin(task_id, "Repairing yt-dlp.exe", None).await
    }

    async fn download_yt_dlp_to_bin(
        &self,
        task_id: Option<&str>,
        label: &str,
        stop_flag: Option<&Arc<AtomicBool>>,
    ) -> Result<PathBuf, String> {
        let bin_dir = dirs::data_local_dir()
            .unwrap_or_else(|| PathBuf::from("."))
            .join("FalconDM")
            .join("bin");
        let _ = fs::create_dir_all(&bin_dir);
        let dest = bin_dir.join("yt-dlp.exe");
        let tmp = bin_dir.join("yt-dlp.exe.part");

        let url = "https://github.com/yt-dlp/yt-dlp/releases/latest/download/yt-dlp.exe";
        let size = self
            .download_to_part_with_progress(url, &tmp, label, task_id, stop_flag)
            .await?;
        if size <= 100_000 {
            let _ = fs::remove_file(&tmp);
            self.emit_media_engine_progress(task_id, "").await;
            return Err("Downloaded yt-dlp.exe binary was incomplete.".to_string());
        }
        if fs::rename(&tmp, &dest).is_err() {
            let _ = fs::remove_file(&tmp);
            self.emit_media_engine_progress(task_id, "").await;
            return Err("Media engine is busy in an active download. Pause active videos and click Repair again.".to_string());
        }

        self.emit_media_engine_progress(task_id, "").await;
        Ok(dest)
    }

    pub async fn ensure_yt_dlp(
        &self,
        task_id: Option<&str>,
        stop_flag: Option<&Arc<AtomicBool>>,
    ) -> Result<PathBuf, String> {
        if let Some(p) = Self::find_existing_binary("yt-dlp.exe") {
            return Ok(p);
        }
        let _guard = TOOL_INSTALL_LOCK.lock().await;
        if let Some(p) = Self::find_existing_binary("yt-dlp.exe") {
            return Ok(p);
        }
        self.download_yt_dlp_to_bin(task_id, "Installing yt-dlp.exe", stop_flag).await
    }

    pub async fn force_reinstall_ffmpeg(&self, task_id: Option<&str>) -> Result<PathBuf, String> {
        let _guard = TOOL_INSTALL_LOCK.lock().await;
        self.download_ffmpeg_to_bin(task_id, "Repairing FFmpeg", None).await
    }

    async fn download_ffmpeg_to_bin(
        &self,
        task_id: Option<&str>,
        label: &str,
        stop_flag: Option<&Arc<AtomicBool>>,
    ) -> Result<PathBuf, String> {
        let bin_dir = dirs::data_local_dir()
            .unwrap_or_else(|| PathBuf::from("."))
            .join("FalconDM")
            .join("bin");
        let _ = fs::create_dir_all(&bin_dir);
        let dest_ffmpeg = bin_dir.join("ffmpeg.exe");
        let dest_part = bin_dir.join("ffmpeg.exe.part");

        let sources = [
            ("https://github.com/eugeneware/ffmpeg-static/releases/latest/download/ffmpeg-win32-x64.gz", "gz"),
            ("https://github.com/ffbinaries/ffbinaries-prebuilt/releases/download/v6.1/ffmpeg-6.1-win-64.zip", "zip"),
            ("https://www.gyan.dev/ffmpeg/builds/ffmpeg-release-essentials.zip", "zip"),
        ];

        let mut downloaded_pkg: Option<(PathBuf, &str)> = None;
        let mut last_err = "Failed to download FFmpeg runtime.".to_string();
        for (url, kind) in sources {
            if stop_flag.map(|f| f.load(Ordering::SeqCst)).unwrap_or(false) {
                self.emit_media_engine_progress(task_id, "").await;
                return Err("Cancelled".to_string());
            }
            let pkg_path = std::env::temp_dir().join(if kind == "gz" {
                "falcondm_ffmpeg.gz.part"
            } else {
                "falcondm_ffmpeg.zip.part"
            });
            match self
                .download_to_part_with_progress(url, &pkg_path, label, task_id, stop_flag)
                .await
            {
                Ok(n) if n > 1_000_000 => {
                    downloaded_pkg = Some((pkg_path, kind));
                    break;
                }
                Ok(_) => {
                    let _ = fs::remove_file(&pkg_path);
                    last_err = "Downloaded FFmpeg package was incomplete.".to_string();
                }
                Err(e) => {
                    let _ = fs::remove_file(&pkg_path);
                    last_err = e;
                    if stop_flag.map(|f| f.load(Ordering::SeqCst)).unwrap_or(false) {
                        self.emit_media_engine_progress(task_id, "").await;
                        return Err("Cancelled".to_string());
                    }
                }
            }
        }

        let Some((pkg_path, kind)) = downloaded_pkg else {
            self.emit_media_engine_progress(task_id, "").await;
            return Err(last_err);
        };

        self.emit_media_engine_progress(task_id, "Extracting FFmpeg...").await;

        #[cfg(target_os = "windows")]
        {
            const CREATE_NO_WINDOW: u32 = 0x08000000;
            let ps = if kind == "gz" {
                format!(
                    "$in = [System.IO.File]::OpenRead('{}'); \
                     $gz = New-Object System.IO.Compression.GZipStream($in, [System.IO.Compression.CompressionMode]::Decompress); \
                     $out = [System.IO.File]::Create('{}'); \
                     $gz.CopyTo($out); \
                     $out.Dispose(); $gz.Dispose(); $in.Dispose()",
                    pkg_path.to_string_lossy().replace('\'', "''"),
                    dest_part.to_string_lossy().replace('\'', "''")
                )
            } else {
                format!(
                    "Add-Type -AssemblyName System.IO.Compression.FileSystem; \
                     $z = [System.IO.Compression.ZipFile]::OpenRead('{}'); \
                     foreach ($e in $z.Entries) {{ \
                       if ($e.Name -in @('ffmpeg.exe','ffprobe.exe')) {{ \
                         [System.IO.Compression.ZipFileExtensions]::ExtractToFile($e, (Join-Path '{}' $e.Name), $true) \
                       }} \
                     }}; \
                     $z.Dispose()",
                    pkg_path.to_string_lossy().replace('\'', "''"),
                    bin_dir.to_string_lossy().replace('\'', "''")
                )
            };
            let mut cmd = Command::new("powershell");
            cmd.args(["-NoProfile", "-Command", &ps]);
            cmd.creation_flags(CREATE_NO_WINDOW);
            let _ = cmd.output().await;
        }
        let _ = fs::remove_file(&pkg_path);

        if kind == "gz" {
            if Self::is_valid_binary(&dest_part) {
                if fs::rename(&dest_part, &dest_ffmpeg).is_err() {
                    let _ = fs::remove_file(&dest_part);
                    self.emit_media_engine_progress(task_id, "").await;
                    return Err("Media engine is busy in an active download. Pause active videos and click Repair again.".to_string());
                }
            } else {
                let _ = fs::remove_file(&dest_part);
            }
        }

        self.emit_media_engine_progress(task_id, "").await;
        if Self::is_valid_binary(&dest_ffmpeg) {
            Ok(dest_ffmpeg)
        } else {
            Err("FFmpeg binary missing after extraction.".to_string())
        }
    }

    pub async fn ensure_ffmpeg(
        &self,
        task_id: Option<&str>,
        stop_flag: Option<&Arc<AtomicBool>>,
    ) -> Option<PathBuf> {
        if let Some(p) = Self::find_existing_binary("ffmpeg.exe") {
            return Some(p);
        }
        let _guard = TOOL_INSTALL_LOCK.lock().await;
        if let Some(p) = Self::find_existing_binary("ffmpeg.exe") {
            return Some(p);
        }
        self.download_ffmpeg_to_bin(task_id, "Installing FFmpeg", stop_flag)
            .await
            .ok()
    }

    pub async fn repair_media_engine(&self, task_id: Option<&str>) -> Result<String, String> {
        if TOOL_INSTALL_LOCK.try_lock().is_err() {
            self.emit_media_engine_progress(task_id, "Waiting for active media engine setup to finish...").await;
        }
        let _guard = TOOL_INSTALL_LOCK.lock().await;
        let bin_dir = dirs::data_local_dir()
            .unwrap_or_else(|| PathBuf::from("."))
            .join("FalconDM")
            .join("bin");
        let yt_dest = bin_dir.join("yt-dlp.exe");
        let ff_dest = bin_dir.join("ffmpeg.exe");

        if !Self::is_recently_installed(&yt_dest, 60) {
            self.download_yt_dlp_to_bin(task_id, "Repairing yt-dlp.exe", None).await?;
        }
        if !Self::is_recently_installed(&ff_dest, 60) {
            self.download_ffmpeg_to_bin(task_id, "Repairing FFmpeg", None).await?;
        }
        self.emit_media_engine_progress(task_id, "").await;
        Ok("Media engine repaired (yt-dlp & FFmpeg ready).".to_string())
    }

    async fn download_aria2c_to_bin(
        &self,
        task_id: Option<&str>,
        label: &str,
        stop_flag: Option<&Arc<AtomicBool>>,
    ) -> Result<PathBuf, String> {
        let bin_dir = dirs::data_local_dir()
            .unwrap_or_else(|| PathBuf::from("."))
            .join("FalconDM")
            .join("bin");
        let _ = fs::create_dir_all(&bin_dir);
        let dest = bin_dir.join("aria2c.exe");
        let zip_part = std::env::temp_dir().join("falcondm_aria2.zip.part");

        let url = "https://github.com/aria2/aria2/releases/download/release-1.37.0/aria2-1.37.0-win-64bit-build1.zip";
        let size = self
            .download_to_part_with_progress(url, &zip_part, label, task_id, stop_flag)
            .await?;
        if size <= 100_000 {
            let _ = fs::remove_file(&zip_part);
            self.emit_media_engine_progress(task_id, "").await;
            return Err("Downloaded aria2 package was incomplete.".to_string());
        }

        self.emit_media_engine_progress(task_id, "Extracting aria2c.exe...").await;
        #[cfg(target_os = "windows")]
        {
            const CREATE_NO_WINDOW: u32 = 0x08000000;
            let ps = format!(
                "Add-Type -AssemblyName System.IO.Compression.FileSystem; \
                 $z = [System.IO.Compression.ZipFile]::OpenRead('{}'); \
                 foreach ($e in $z.Entries) {{ \
                   if ($e.Name -eq 'aria2c.exe') {{ \
                     [System.IO.Compression.ZipFileExtensions]::ExtractToFile($e, '{}', $true) \
                   }} \
                 }}; \
                 $z.Dispose()",
                zip_part.to_string_lossy().replace('\'', "''"),
                dest.to_string_lossy().replace('\'', "''")
            );
            let mut cmd = Command::new("powershell");
            cmd.args(["-NoProfile", "-Command", &ps]);
            cmd.creation_flags(CREATE_NO_WINDOW);
            let _ = cmd.output().await;
        }
        let _ = fs::remove_file(&zip_part);
        self.emit_media_engine_progress(task_id, "").await;

        if Self::is_valid_binary(&dest) {
            Ok(dest)
        } else {
            Err("aria2c.exe missing after extraction.".to_string())
        }
    }

    pub async fn ensure_aria2c(
        &self,
        task_id: Option<&str>,
        stop_flag: Option<&Arc<AtomicBool>>,
    ) -> Result<PathBuf, String> {
        if let Some(p) = Self::find_existing_binary("aria2c.exe") {
            return Ok(p);
        }
        let _guard = TOOL_INSTALL_LOCK.lock().await;
        if let Some(p) = Self::find_existing_binary("aria2c.exe") {
            return Ok(p);
        }
        self.download_aria2c_to_bin(task_id, "Installing aria2c.exe", stop_flag).await
    }

    pub async fn repair_torrent_engine(&self, task_id: Option<&str>) -> Result<String, String> {
        let _guard = TOOL_INSTALL_LOCK.lock().await;
        self.shutdown_all_sidecars().await;
        let bin_dir = dirs::data_local_dir()
            .unwrap_or_else(|| PathBuf::from("."))
            .join("FalconDM")
            .join("bin");
        let dest = bin_dir.join("aria2c.exe");
        if !Self::is_recently_installed(&dest, 60) {
            self.download_aria2c_to_bin(task_id, "Repairing aria2c.exe", None).await?;
        }
        self.emit_media_engine_progress(task_id, "").await;
        Ok("BitTorrent engine repaired (aria2c ready).".to_string())
    }

    pub async fn get_engine_status(&self) -> EngineStatus {
        EngineStatus {
            yt_dlp: Self::find_existing_binary("yt-dlp.exe").is_some(),
            ffmpeg: Self::find_existing_binary("ffmpeg.exe").is_some(),
            aria2c: Self::find_existing_binary("aria2c.exe").is_some(),
        }
    }

    pub async fn shutdown_aria2_if_idle(&self) {
        if self.active_torrents.load(Ordering::SeqCst) > 0 {
            return;
        }
        let daemon_opt = self.aria2_daemon.lock().await.take();
        if let Some(mut d) = daemon_opt {
            d.shutdown(&self.local_rpc_client).await;
        }
    }

    pub async fn shutdown_all_sidecars(&self) {
        let daemon_opt = self.aria2_daemon.lock().await.take();
        if let Some(mut d) = daemon_opt {
            d.shutdown(&self.local_rpc_client).await;
        }
    }

    pub async fn probe_torrent(&self, source: &str, base64_data: Option<&str>) -> TorrentProbeResult {
        let torrents_dir = dirs::data_local_dir()
            .unwrap_or_else(|| PathBuf::from("."))
            .join("FalconDM")
            .join("torrents");
        let _ = fs::create_dir_all(&torrents_dir);

        if let Some(b64) = base64_data.map(str::trim).filter(|s| !s.is_empty()) {
            let clean_b64 = b64.split(',').last().unwrap_or(b64);
            match general_purpose::STANDARD.decode(clean_b64) {
                Ok(bytes) => match parse_torrent_bytes(&bytes) {
                    Ok(mut parsed) => {
                        let out_path = torrents_dir.join(format!("{}.torrent", Uuid::new_v4()));
                        if fs::write(&out_path, &bytes).is_ok() {
                            parsed.torrent_path = Some(out_path.to_string_lossy().to_string());
                        }
                        return parsed;
                    }
                    Err(e) => {
                        return TorrentProbeResult {
                            name: "Invalid .torrent".to_string(),
                            error: e,
                            ..Default::default()
                        };
                    }
                },
                Err(e) => {
                    return TorrentProbeResult {
                        name: "Invalid .torrent data".to_string(),
                        error: format!("Base64 decode failed: {}", e),
                        ..Default::default()
                    };
                }
            }
        }

        let trimmed = source.trim();
        let src_path = Path::new(trimmed);
        if src_path.is_file() {
            match fs::read(src_path) {
                Ok(bytes) => match parse_torrent_bytes(&bytes) {
                    Ok(mut parsed) => {
                        parsed.torrent_path = Some(trimmed.to_string());
                        return parsed;
                    }
                    Err(e) => {
                        return TorrentProbeResult {
                            name: src_path
                                .file_stem()
                                .and_then(|s| s.to_str())
                                .unwrap_or("Torrent")
                                .to_string(),
                            error: e,
                            ..Default::default()
                        };
                    }
                },
                Err(e) => {
                    return TorrentProbeResult {
                        name: "Torrent".to_string(),
                        error: format!("Failed reading .torrent file: {}", e),
                        ..Default::default()
                    };
                }
            }
        }

        if trimmed.to_lowercase().starts_with("magnet:?") {
            let parsed = parse_magnet_uri(trimmed);
            // Best-effort quick metadata peek if aria2c is already installed locally
            if !parsed.info_hash.is_empty() {
                if let Some(aria2c_bin) = Self::find_existing_binary("aria2c.exe") {
                    let meta_dir = torrents_dir.join(format!("meta_{}", Uuid::new_v4().simple()));
                    let _ = fs::create_dir_all(&meta_dir);
                    let mut cmd = Command::new(&aria2c_bin);
                    cmd.args([
                        "--bt-metadata-only=true",
                        "--bt-save-metadata=true",
                        "--enable-dht=true",
                        "--enable-peer-exchange=true",
                        "--bt-enable-lpd=true",
                        "--console-log-level=warn",
                        "--summary-interval=0",
                        "--dir",
                        &meta_dir.to_string_lossy(),
                        trimmed,
                    ])
                    .stdout(std::process::Stdio::null())
                    .stderr(std::process::Stdio::null());
                    #[cfg(windows)]
                    {
                        const CREATE_NO_WINDOW: u32 = 0x08000000;
                        cmd.creation_flags(CREATE_NO_WINDOW);
                    }
                    if let Ok(mut child) = cmd.spawn() {
                        let ok = tokio::time::timeout(Duration::from_secs(7), child.wait()).await;
                        if ok.is_err() {
                            let _ = child.kill().await;
                        }
                        if let Ok(entries) = fs::read_dir(&meta_dir) {
                            for entry in entries.flatten() {
                                let p = entry.path();
                                if p.extension().and_then(|e| e.to_str()).map(|e| e.eq_ignore_ascii_case("torrent")).unwrap_or(false) {
                                    if let Ok(bytes) = fs::read(&p) {
                                        if let Ok(mut meta_parsed) = parse_torrent_bytes(&bytes) {
                                            let saved = torrents_dir.join(format!("{}.torrent", Uuid::new_v4()));
                                            if fs::rename(&p, &saved).is_ok() {
                                                meta_parsed.torrent_path = Some(saved.to_string_lossy().to_string());
                                            }
                                            if meta_parsed.info_hash.is_empty() {
                                                meta_parsed.info_hash = parsed.info_hash.clone();
                                            }
                                            let _ = fs::remove_dir_all(&meta_dir);
                                            return meta_parsed;
                                        }
                                    }
                                }
                            }
                        }
                    }
                    let _ = fs::remove_dir_all(&meta_dir);
                }
            }
            return parsed;
        }

        TorrentProbeResult {
            name: Self::extract_filename_from_url(trimmed),
            error: String::new(),
            ..Default::default()
        }
    }

    async fn aria2_rpc(&self, method: &str, params: serde_json::Value) -> Result<serde_json::Value, String> {
        let mut guard = self.aria2_daemon.lock().await;
        if guard.is_none() {
            let aria2_bin = Self::find_existing_binary("aria2c.exe")
                .ok_or_else(|| "BitTorrent engine (aria2c.exe) not found. Click Repair.".to_string())?;
            let data_dir = self
                .state_path
                .parent()
                .unwrap_or_else(|| Path::new("."))
                .to_path_buf();
            let d = Aria2Daemon::spawn_on_demand(&aria2_bin, &data_dir, &self.local_rpc_client).await?;
            *guard = Some(d);
        }
        let res = guard
            .as_ref()
            .unwrap()
            .rpc_call(&self.local_rpc_client, method, params.clone())
            .await;
        if res.is_err() {
            let need_respawn = guard
                .as_mut()
                .map(|d| matches!(d.child.try_wait(), Ok(Some(_))))
                .unwrap_or(false);
            if need_respawn {
                let aria2_bin = Self::find_existing_binary("aria2c.exe")
                    .ok_or_else(|| "BitTorrent engine (aria2c.exe) missing.".to_string())?;
                let data_dir = self
                    .state_path
                    .parent()
                    .unwrap_or_else(|| Path::new("."))
                    .to_path_buf();
                let d = Aria2Daemon::spawn_on_demand(&aria2_bin, &data_dir, &self.local_rpc_client).await?;
                *guard = Some(d);
                return guard
                    .as_ref()
                    .unwrap()
                    .rpc_call(&self.local_rpc_client, method, params)
                    .await;
            }
        }
        res
    }

    async fn run_torrent_task(&self, task_id: String, task: DownloadTask, stop_flag: Arc<AtomicBool>) {
        self.active_torrents.fetch_add(1, Ordering::SeqCst);

        let aria2c_bin = match self.ensure_aria2c(Some(&task_id), Some(&stop_flag)).await {
            Ok(p) => p,
            Err(e) => {
                let paused = stop_flag.load(Ordering::SeqCst);
                if let Some(t) = self.tasks.write().await.get_mut(&task_id) {
                    t.status = if paused { TaskStatus::Paused } else { TaskStatus::Error };
                    t.error_message = if paused { String::new() } else { e };
                    t.speed_bps = 0.0;
                    t.upload_speed_bps = 0.0;
                }
                self.active_torrents.fetch_sub(1, Ordering::SeqCst);
                self.save_state().await;
                self.emit_tasks().await;
                self.promote_queued_tasks().await;
                self.shutdown_aria2_if_idle().await;
                return;
            }
        };

        {
            let mut guard = self.aria2_daemon.lock().await;
            let dead = guard
                .as_mut()
                .map(|d| matches!(d.child.try_wait(), Ok(Some(_))))
                .unwrap_or(true);
            if dead {
                let data_dir = self
                    .state_path
                    .parent()
                    .unwrap_or_else(|| Path::new("."))
                    .to_path_buf();
                match Aria2Daemon::spawn_on_demand(&aria2c_bin, &data_dir, &self.local_rpc_client).await {
                    Ok(d) => *guard = Some(d),
                    Err(e) => {
                        if let Some(t) = self.tasks.write().await.get_mut(&task_id) {
                            t.status = TaskStatus::Error;
                            t.error_message = e;
                            t.speed_bps = 0.0;
                        }
                        self.active_torrents.fetch_sub(1, Ordering::SeqCst);
                        self.save_state().await;
                        self.emit_tasks().await;
                        self.promote_queued_tasks().await;
                        return;
                    }
                }
            }
        }

        let dir_path = Path::new(&task.save_path)
            .parent()
            .unwrap_or_else(|| Path::new("."))
            .to_path_buf();
        let _ = fs::create_dir_all(&dir_path);
        let dir_str = dir_path.to_string_lossy().to_string();

        let settings_now = self.settings.read().await.clone();
        let eff_lim = Self::effective_speed_limit_kbps(self.speed_limit_kbps.load(Ordering::Relaxed), task.speed_limit_kbps);
        let proxy_url = settings_now.proxy_url.trim().to_string();
        let seed_ratio = settings_now.torrent_seed_ratio;

        let mut opts = serde_json::Map::new();
        opts.insert("dir".to_string(), serde_json::json!(dir_str));
        if let Some(sel) = format_select_file_arg(&task.selected_files) {
            opts.insert("select-file".to_string(), serde_json::json!(sel));
        }
        if eff_lim > 0 {
            opts.insert("max-download-limit".to_string(), serde_json::json!(format!("{}K", eff_lim)));
        }
        if !proxy_url.is_empty() {
            opts.insert("all-proxy".to_string(), serde_json::json!(proxy_url));
        }
        if seed_ratio == 0.0 {
            opts.insert("seed-time".to_string(), serde_json::json!("0"));
        } else if seed_ratio > 0.0 {
            opts.insert("seed-ratio".to_string(), serde_json::json!(format!("{:.2}", seed_ratio)));
        }

        let orig = task.original_url.trim();
        let local_torrent = Path::new(orig);
        let add_res = if local_torrent.is_file() {
            match fs::read(local_torrent) {
                Ok(bytes) => {
                    let b64 = general_purpose::STANDARD.encode(bytes);
                    self.aria2_rpc("aria2.addTorrent", serde_json::json!([b64, [], opts])).await
                }
                Err(e) => Err(format!("Failed reading .torrent file: {}", e)),
            }
        } else {
            self.aria2_rpc("aria2.addUri", serde_json::json!([[orig], opts])).await
        };

        let mut gid = match add_res {
            Ok(val) => val.as_str().unwrap_or("").to_string(),
            Err(e) => {
                if let Some(t) = self.tasks.write().await.get_mut(&task_id) {
                    t.status = TaskStatus::Error;
                    t.error_message = e;
                    t.speed_bps = 0.0;
                }
                self.active_torrents.fetch_sub(1, Ordering::SeqCst);
                self.save_state().await;
                self.emit_tasks().await;
                self.promote_queued_tasks().await;
                self.shutdown_aria2_if_idle().await;
                return;
            }
        };

        let mut last_limit = eff_lim;
        loop {
            if stop_flag.load(Ordering::SeqCst) {
                let _ = self.aria2_rpc("aria2.forceRemove", serde_json::json!([gid])).await;
                if let Some(t) = self.tasks.write().await.get_mut(&task_id) {
                    if t.status != TaskStatus::Error {
                        t.status = TaskStatus::Paused;
                        t.error_message.clear();
                    }
                    t.speed_bps = 0.0;
                    t.upload_speed_bps = 0.0;
                }
                break;
            }

            let cur_task_lim = self
                .task_speed_limits
                .read()
                .await
                .get(&task_id)
                .map(|a| a.load(Ordering::Relaxed))
                .unwrap_or(0);
            let cur_eff = Self::effective_speed_limit_kbps(self.speed_limit_kbps.load(Ordering::Relaxed), cur_task_lim);
            if cur_eff != last_limit {
                last_limit = cur_eff;
                let lim_str = if cur_eff > 0 { format!("{}K", cur_eff) } else { "0".to_string() };
                let _ = self
                    .aria2_rpc("aria2.changeOption", serde_json::json!([gid, { "max-download-limit": lim_str }]))
                    .await;
            }

            match self.aria2_rpc("aria2.tellStatus", serde_json::json!([gid])).await {
                Ok(st) => {
                    if let Some(next_gid) = st["followedBy"].as_array().and_then(|a| a.first()).and_then(|v| v.as_str()) {
                        if !next_gid.is_empty() && next_gid != gid {
                            gid = next_gid.to_string();
                            continue;
                        }
                    }

                    let status_str = st["status"].as_str().unwrap_or("");
                    let total_len = st["totalLength"].as_str().and_then(|s| s.parse::<u64>().ok()).unwrap_or(0);
                    let comp_len = st["completedLength"].as_str().and_then(|s| s.parse::<u64>().ok()).unwrap_or(0);
                    let dl_spd = st["downloadSpeed"].as_str().and_then(|s| s.parse::<f64>().ok()).unwrap_or(0.0);
                    let ul_spd = st["uploadSpeed"].as_str().and_then(|s| s.parse::<f64>().ok()).unwrap_or(0.0);
                    let peers = st["connections"].as_str().and_then(|s| s.parse::<u32>().ok()).unwrap_or(0);
                    let seeders = st["numSeeders"].as_str().and_then(|s| s.parse::<u32>().ok()).unwrap_or(0);
                    let is_seeder = st["seeder"].as_str() == Some("true");
                    let bt_name = st["bittorrent"]["info"]["name"].as_str().map(str::trim).filter(|s| !s.is_empty());

                    let pct = if total_len > 0 {
                        ((comp_len as f64 / total_len as f64) * 100.0).min(100.0)
                    } else {
                        0.0
                    };
                    let eta = if dl_spd > 0.0 && total_len > comp_len {
                        ((total_len - comp_len) as f64 / dl_spd) as u64
                    } else {
                        0
                    };

                    if let Some(t) = self.tasks.write().await.get_mut(&task_id) {
                        t.file_size = total_len;
                        t.downloaded_bytes = comp_len;
                        t.progress_pct = pct;
                        t.speed_bps = dl_spd;
                        t.upload_speed_bps = ul_spd;
                        t.peers = peers;
                        t.seeders = seeders;
                        t.eta_seconds = eta;
                        if let Some(name) = bt_name {
                            t.filename = sanitize_filename(name);
                            if let Some(files) = st["files"].as_array() {
                                if files.len() == 1 {
                                    if let Some(fp) = files[0]["path"].as_str().filter(|s| !s.is_empty()) {
                                        t.save_path = fp.to_string();
                                    }
                                } else if !files.is_empty() {
                                    t.save_path = dir_path.join(name).to_string_lossy().to_string();
                                }
                            }
                            if t.error_message == "Waiting for magnet metadata..." {
                                t.error_message.clear();
                            }
                        } else if total_len == 0 && dl_spd == 0.0 {
                            t.error_message = "Waiting for magnet metadata...".to_string();
                        }
                    }
                    self.emit_tasks().await;

                    if status_str == "complete" || (seed_ratio == 0.0 && is_seeder && total_len > 0 && comp_len >= total_len) {
                        if status_str != "complete" {
                            let _ = self.aria2_rpc("aria2.remove", serde_json::json!([gid])).await;
                        }
                        if let Some(t) = self.tasks.write().await.get_mut(&task_id) {
                            t.status = TaskStatus::Completed;
                            t.progress_pct = 100.0;
                            t.speed_bps = 0.0;
                            t.upload_speed_bps = 0.0;
                            t.error_message.clear();
                            if t.file_size > 0 {
                                t.downloaded_bytes = t.file_size;
                            }
                        }
                        self.handle_task_finished(&task_id).await;
                        break;
                    } else if status_str == "error" {
                        let msg = st["errorMessage"]
                            .as_str()
                            .filter(|s| !s.is_empty())
                            .unwrap_or("BitTorrent transfer error")
                            .to_string();
                        if let Some(t) = self.tasks.write().await.get_mut(&task_id) {
                            t.status = TaskStatus::Error;
                            t.error_message = msg;
                            t.speed_bps = 0.0;
                            t.upload_speed_bps = 0.0;
                        }
                        break;
                    }
                }
                Err(e) => {
                    if let Some(t) = self.tasks.write().await.get_mut(&task_id) {
                        t.status = TaskStatus::Error;
                        t.error_message = e;
                        t.speed_bps = 0.0;
                        t.upload_speed_bps = 0.0;
                    }
                    break;
                }
            }

            tokio::time::sleep(Duration::from_millis(500)).await;
        }

        self.active_torrents.fetch_sub(1, Ordering::SeqCst);
        self.save_state().await;
        self.emit_tasks().await;
        let mgr_idle = self.clone();
        tokio::spawn(async move {
            tokio::time::sleep(Duration::from_secs(5)).await;
            mgr_idle.shutdown_aria2_if_idle().await;
        });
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

    #[test]
    fn test_is_recently_installed() {
        let missing = Path::new("nonexistent_falcondm_bin_12345.exe");
        assert!(!DownloadManager::is_recently_installed(missing, 60));

        let tmp = std::env::temp_dir().join("falcondm_test_recent_bin.exe");
        let data = vec![0u8; 120_000];
        fs::write(&tmp, &data).unwrap();
        assert!(DownloadManager::is_recently_installed(&tmp, 60));
        let _ = fs::remove_file(&tmp);
    }

    #[test]
    fn test_match_site_rule_and_speed_limit() {
        let rules = vec![
            SiteRule {
                domain_pattern: "*.github.com".to_string(),
                connections: Some(4),
                user_agent: None,
                proxy_url: None,
                referer: None,
            },
            SiteRule {
                domain_pattern: "cdn.example.org".to_string(),
                connections: Some(2),
                user_agent: Some("CustomUA/1.0".to_string()),
                proxy_url: None,
                referer: None,
            },
        ];
        assert_eq!(
            DownloadManager::match_site_rule(&rules, "https://objects.github.com/file.zip")
                .and_then(|r| r.connections),
            Some(4)
        );
        assert_eq!(
            DownloadManager::match_site_rule(&rules, "https://cdn.example.org/a.bin")
                .and_then(|r| r.user_agent.as_deref()),
            Some("CustomUA/1.0")
        );
        assert!(DownloadManager::match_site_rule(&rules, "https://other.net/x.zip").is_none());

        assert_eq!(DownloadManager::effective_speed_limit_kbps(0, 0), 0);
        assert_eq!(DownloadManager::effective_speed_limit_kbps(2048, 0), 2048);
        assert_eq!(DownloadManager::effective_speed_limit_kbps(0, 500), 500);
        assert_eq!(DownloadManager::effective_speed_limit_kbps(2048, 500), 500);
        assert_eq!(DownloadManager::effective_speed_limit_kbps(500, 2048), 500);
    }

    #[test]
    fn test_is_playlist_url() {
        assert!(DownloadManager::is_playlist_url("https://www.youtube.com/playlist?list=PL123456"));
        assert!(DownloadManager::is_playlist_url("https://www.youtube.com/watch?v=abc&list=PLxyz"));
        assert!(DownloadManager::is_playlist_url("https://soundcloud.com/user/sets/chill"));
        // YouTube auto-Mix RD lists should NOT trigger playlist mode
        assert!(!DownloadManager::is_playlist_url("https://www.youtube.com/watch?v=abc&list=RDabc123"));
        assert!(!DownloadManager::is_playlist_url("https://www.youtube.com/watch?v=dQw4w9WgXcQ"));
    }

    #[test]
    fn test_build_yt_dlp_args_pro_features() {
        let base = Path::new("C:\\Downloads\\FalconDM");
        let opts = MediaOptions {
            download_playlist: true,
            playlist_items: "1-3,5".to_string(),
            playlist_title: "Rust Tutorial Series".to_string(),
            subtitles_enabled: true,
            subtitle_langs: "en,bn".to_string(),
            include_auto_subs: true,
            embed_subtitles: true,
            embed_thumbnail: true,
            embed_metadata: true,
            container: "mkv".to_string(),
            audio_lang: "en".to_string(),
            clip_start: "0:15".to_string(),
            clip_end: "1:30".to_string(),
        };
        let (args, dir) = DownloadManager::build_yt_dlp_args(
            "https://www.youtube.com/playlist?list=PL123",
            base,
            "bestvideo[height<=1080]+bestaudio/best",
            Some(&opts),
            Some(Path::new("C:\\bin")),
            "",
            None,
        );
        assert!(dir.to_string_lossy().contains("Rust Tutorial Series"));
        assert!(args.contains(&"--yes-playlist".to_string()));
        assert!(args.contains(&"--playlist-items".to_string()));
        assert!(args.contains(&"1-3,5".to_string()));
        assert!(args.contains(&"--write-subs".to_string()));
        assert!(args.contains(&"--write-auto-subs".to_string()));
        assert!(args.contains(&"en,bn".to_string()));
        assert!(args.contains(&"--embed-subs".to_string()));
        assert!(args.contains(&"--embed-thumbnail".to_string()));
        assert!(args.contains(&"--embed-metadata".to_string()));
        assert!(args.contains(&"--embed-chapters".to_string()));
        assert!(args.contains(&"mkv".to_string()));
        assert!(args.contains(&"*0:15-1:30".to_string()));
        assert!(args.contains(&"--force-keyframes-at-cuts".to_string()));
    }

    #[test]
    fn test_decode_process_line_utf8_and_cp1252() {
        let utf8_bangla = "১০০ টাকায় গরুর নলি｜Reel.mp4\r\n".as_bytes();
        assert_eq!(
            DownloadManager::decode_process_line(utf8_bangla),
            "১০০ টাকায় গরুর নলি｜Reel.mp4"
        );

        let mut cp1252 = b"3M views ".to_vec();
        cp1252.push(0xB7); // middle dot ·
        cp1252.extend_from_slice(b" 43K ");
        cp1252.push(0x96); // en-dash –
        cp1252.extend_from_slice(b" it");
        cp1252.push(0x92); // right single quote ’
        cp1252.extend_from_slice(b"s live\r\n");
        assert_eq!(
            DownloadManager::decode_process_line(&cp1252),
            "3M views · 43K – it’s live"
        );
    }

    #[test]
    fn test_is_usable_dest_filename() {
        assert!(!DownloadManager::is_usable_dest_filename("   .mp4"));
        assert!(!DownloadManager::is_usable_dest_filename("???.mp4"));
        assert!(!DownloadManager::is_usable_dest_filename(".mp4"));
        assert!(DownloadManager::is_usable_dest_filename("3M views · 43K reactions.mp4"));
        assert!(DownloadManager::is_usable_dest_filename("১০০ টাকায় গরুর নলি.mp4"));
    }

    #[test]
    fn test_cookie_domain_and_netscape_file() {
        assert_eq!(DownloadManager::cookie_domain_for_host("www.facebook.com"), ".facebook.com");
        assert_eq!(DownloadManager::cookie_domain_for_host("m.facebook.com"), ".facebook.com");
        assert_eq!(DownloadManager::cookie_domain_for_host("youtube.com"), ".youtube.com");
        assert_eq!(DownloadManager::cookie_domain_for_host("www.bbc.co.uk"), ".bbc.co.uk");

        let file = DownloadManager::build_netscape_cookie_file(".facebook.com", "c_user=123; xs=ab%3Acd; bad\tname=1; =x");
        let lines: Vec<&str> = file.lines().collect();
        assert_eq!(lines[0], "# Netscape HTTP Cookie File");
        assert_eq!(lines.len(), 3);
        assert!(lines[1].starts_with(".facebook.com\tTRUE\t/\tTRUE\t"));
        assert!(lines[1].ends_with("\tc_user\t123"));
        assert!(lines[2].ends_with("\txs\tab%3Acd"));
    }

    #[test]
    fn test_friendly_media_error_and_login_detection() {
        let login = "ERROR: [facebook] 123: This video is only available for registered users. Use --cookies";
        assert!(DownloadManager::needs_login_retry(login));
        assert!(DownloadManager::friendly_media_error(login).contains("logged in"));
        assert!(!DownloadManager::needs_login_retry("ERROR: Unsupported URL: https://example.com"));
        assert!(DownloadManager::friendly_media_error("ERROR: Unsupported URL: https://example.com").contains("isn't supported"));
        assert!(DownloadManager::friendly_media_error("WARNING: x\nERROR: unable to download video data: HTTP Error 403: Forbidden").contains("403"));
        assert!(DownloadManager::friendly_media_error("ERROR: [youtube] abc: Video unavailable").contains("unavailable"));
        assert_eq!(
            DownloadManager::friendly_media_error("ERROR: [youtube] 00000000000: This video is unavailable"),
            "This video is unavailable or was removed."
        );
        assert_eq!(DownloadManager::friendly_media_error("ERROR: something odd"), "ERROR: something odd");
        assert_eq!(DownloadManager::friendly_media_error(""), "Video download failed. Please retry.");
    }

    #[test]
    fn test_parse_release_tag() {
        assert_eq!(
            DownloadManager::parse_release_tag("https://github.com/yt-dlp/yt-dlp/releases/tag/2026.12.12"),
            Some("2026.12.12".to_string())
        );
        assert_eq!(DownloadManager::parse_release_tag("https://github.com/yt-dlp/yt-dlp/releases/latest"), None);
    }
}
