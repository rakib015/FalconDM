use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::path::PathBuf;

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub enum TaskStatus {
    Queued,
    Downloading,
    Paused,
    Completed,
    Error,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Segment {
    pub index: usize,
    pub start: u64,
    pub end: u64,
    pub current: u64,
    pub status: String, // "pending" | "downloading" | "completed" | "error" | "paused"
}

impl Segment {
    pub fn downloaded_bytes(&self) -> u64 {
        let dl = self.current.saturating_sub(self.start);
        if self.end == 0 {
            dl
        } else {
            dl.min(self.total_bytes())
        }
    }

    pub fn total_bytes(&self) -> u64 {
        if self.end >= self.start {
            self.end - self.start + 1
        } else {
            0
        }
    }

    pub fn progress_pct(&self) -> f64 {
        let tot = self.total_bytes();
        if tot == 0 {
            if self.status == "completed" { 100.0 } else { 0.0 }
        } else {
            ((self.downloaded_bytes() as f64 / tot as f64) * 100.0).min(100.0)
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct SiteRule {
    pub domain_pattern: String,
    #[serde(default)]
    pub connections: Option<usize>,
    #[serde(default)]
    pub user_agent: Option<String>,
    #[serde(default)]
    pub proxy_url: Option<String>,
    #[serde(default)]
    pub referer: Option<String>,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq)]
pub struct MediaOptions {
    #[serde(default)]
    pub download_playlist: bool,
    #[serde(default)]
    pub playlist_items: String,
    #[serde(default)]
    pub playlist_title: String,
    #[serde(default)]
    pub subtitles_enabled: bool,
    #[serde(default)]
    pub subtitle_langs: String,
    #[serde(default)]
    pub include_auto_subs: bool,
    #[serde(default)]
    pub embed_subtitles: bool,
    #[serde(default)]
    pub embed_thumbnail: bool,
    #[serde(default)]
    pub embed_metadata: bool,
    #[serde(default)]
    pub container: String,
    #[serde(default)]
    pub audio_lang: String,
    #[serde(default)]
    pub clip_start: String,
    #[serde(default)]
    pub clip_end: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PlaylistEntry {
    pub index: usize,
    pub id: String,
    pub title: String,
    pub duration: String,
    pub url: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SubtitleTrack {
    pub lang: String,
    pub label: String,
    pub auto: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AudioTrack {
    pub format_id: String,
    pub lang: String,
    pub label: String,
    pub abr: u32,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TorrentFileEntry {
    pub index: usize,
    pub path: String,
    pub size: u64,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct TorrentProbeResult {
    pub name: String,
    pub info_hash: String,
    pub total_size: u64,
    pub files: Vec<TorrentFileEntry>,
    pub trackers: Vec<String>,
    pub is_multi_file: bool,
    pub torrent_path: Option<String>,
    pub error: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct EngineStatus {
    pub yt_dlp: bool,
    pub ffmpeg: bool,
    pub aria2c: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DownloadTask {
    pub task_id: String,
    pub url: String,
    pub original_url: String,
    pub mirrors: Vec<String>,
    pub filename: String,
    pub save_path: String,
    pub category: String,
    pub file_size: u64,
    pub downloaded_bytes: u64,
    pub progress_pct: f64,
    pub speed_bps: f64,
    pub eta_seconds: u64,
    pub status: TaskStatus,
    pub error_message: String,
    pub num_connections: usize,
    pub latency_ms: u64,
    pub resumable: bool,
    pub format_id: String,
    pub sha256: String,
    pub md5: String,
    pub segments: Vec<Segment>,
    #[serde(default)]
    pub headers: HashMap<String, String>,
    #[serde(default)]
    pub speed_limit_kbps: u64,
    #[serde(default)]
    pub media_options: Option<MediaOptions>,
    #[serde(default)]
    pub is_torrent: bool,
    #[serde(default)]
    pub peers: u32,
    #[serde(default)]
    pub seeders: u32,
    #[serde(default)]
    pub upload_speed_bps: f64,
    #[serde(default)]
    pub selected_files: Vec<usize>,
    pub created_at: u64,
}

fn default_true() -> bool {
    true
}

fn default_sched_start() -> String {
    "01:00".to_string()
}

fn default_sched_stop() -> String {
    "07:00".to_string()
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AppSettings {
    pub default_download_dir: String,
    pub default_threads: usize,
    pub max_concurrent_tasks: usize,
    pub theme_mode: String, // "dark" | "light"
    pub github_acceleration_enabled: bool,
    pub huggingface_acceleration_enabled: bool,
    pub auto_speed_optimizer: bool,
    pub auto_check_updates: bool,
    pub minimize_to_tray: bool,
    pub skipped_update_version: String,
    #[serde(default = "default_true")]
    pub auto_folder_by_page_title: bool,
    #[serde(default)]
    pub speed_limit_kbps: u64,
    #[serde(default = "default_true")]
    pub auto_extract_archives: bool,
    #[serde(default)]
    pub post_download_action: String,
    #[serde(default = "default_true")]
    pub clipboard_monitor: bool,
    #[serde(default)]
    pub schedule_enabled: bool,
    #[serde(default = "default_sched_start")]
    pub schedule_start_time: String,
    #[serde(default = "default_sched_stop")]
    pub schedule_stop_time: String,
    #[serde(default)]
    pub proxy_url: String,
    #[serde(default)]
    pub speed_in_bits: bool,
    #[serde(default)]
    pub lan_remote_enabled: bool,
    #[serde(default)]
    pub site_rules: Vec<SiteRule>,
    #[serde(default)]
    pub torrent_seed_ratio: f64,
}

impl Default for AppSettings {
    fn default() -> Self {
        let dl_dir = dirs::download_dir()
            .unwrap_or_else(|| PathBuf::from("C:\\Downloads"))
            .join("FalconDM");
        Self {
            default_download_dir: dl_dir.to_string_lossy().to_string(),
            default_threads: 16,
            max_concurrent_tasks: 3,
            theme_mode: "dark".to_string(),
            github_acceleration_enabled: true,
            huggingface_acceleration_enabled: true,
            auto_speed_optimizer: true,
            auto_check_updates: true,
            minimize_to_tray: true,
            skipped_update_version: String::new(),
            auto_folder_by_page_title: true,
            speed_limit_kbps: 0,
            auto_extract_archives: true,
            post_download_action: "none".to_string(),
            clipboard_monitor: true,
            schedule_enabled: false,
            schedule_start_time: "01:00".to_string(),
            schedule_stop_time: "07:00".to_string(),
            proxy_url: String::new(),
            speed_in_bits: false,
            lan_remote_enabled: false,
            site_rules: Vec::new(),
            torrent_seed_ratio: 0.0,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct UpdateInfo {
    pub has_update: bool,
    pub current_version: String,
    pub latest_version: String,
    pub release_name: String,
    pub release_notes: String,
    pub html_url: String,
    pub installer_url: String,
    pub installer_name: String,
    pub installer_size: u64,
    pub error: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct MediaFormat {
    pub format_id: String,
    pub label: String,
    pub ext: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct MediaProbeResult {
    pub title: String,
    pub uploader: String,
    pub duration: String,
    pub thumbnail: String,
    pub formats: Vec<MediaFormat>,
    pub error: String,
    #[serde(default)]
    pub is_playlist: bool,
    #[serde(default)]
    pub playlist_title: String,
    #[serde(default)]
    pub playlist_count: usize,
    #[serde(default)]
    pub entries: Vec<PlaylistEntry>,
    #[serde(default)]
    pub subtitles: Vec<SubtitleTrack>,
    #[serde(default)]
    pub audio_tracks: Vec<AudioTrack>,
}

pub fn is_torrent_source(url_or_path: &str) -> bool {
    let trimmed = url_or_path.trim();
    let lower = trimmed.to_lowercase();
    if lower.starts_with("magnet:?") {
        return true;
    }
    let no_query = lower.split('?').next().unwrap_or(&lower);
    let no_frag = no_query.split('#').next().unwrap_or(no_query);
    no_frag.ends_with(".torrent")
}

pub fn detect_category(filename: &str, url: &str) -> String {
    if is_torrent_source(url) {
        return "Torrent".to_string();
    }
    let lower = filename.to_lowercase();
    let ext = lower.rsplit('.').next().unwrap_or("");
    match ext {
        "torrent" => "Torrent".to_string(),
        "mp4" | "mkv" | "webm" | "avi" | "mov" | "flv" | "m4v" => "Video".to_string(),
        "mp3" | "flac" | "wav" | "aac" | "ogg" | "m4a" | "opus" => "Audio".to_string(),
        "jpg" | "jpeg" | "png" | "webp" | "gif" | "svg" | "bmp" | "avif" => "Image".to_string(),
        "zip" | "rar" | "7z" | "tar" | "gz" | "bz2" | "xz" | "iso" | "zst" => "Compressed".to_string(),
        "pdf" | "epub" | "docx" | "doc" | "xlsx" | "pptx" | "txt" | "md" => "Document".to_string(),
        "exe" | "msi" | "apk" | "dmg" | "deb" | "rpm" | "bin" | "safetensors" => "Program".to_string(),
        _ => {
            let u = url.to_lowercase();
            if is_media_site(&u) {
                "Video".to_string()
            } else {
                "General".to_string()
            }
        }
    }
}

pub fn is_media_site(url: &str) -> bool {
    let u = url.to_lowercase();
    const MEDIA_HOSTS: &[&str] = &[
        "youtube.com", "youtu.be", "facebook.com", "fb.watch", "tiktok.com",
        "instagram.com", "twitter.com", "x.com", "reddit.com", "vimeo.com",
        "twitch.tv", "soundcloud.com", "dailymotion.com", "bilibili.com",
    ];
    MEDIA_HOSTS.iter().any(|h| u.contains(h))
}

pub fn sanitize_filename(name: &str) -> String {
    let cleaned: String = name
        .chars()
        .map(|c| match c {
            '\\' | '/' | ':' | '*' | '?' | '"' | '<' | '>' | '|' | '\r' | '\n' | '\t' => '_',
            _ => c,
        })
        .collect();
    let trimmed = cleaned.trim().trim_matches('.');
    if trimmed.is_empty() {
        "download.bin".to_string()
    } else {
        trimmed.chars().take(140).collect()
    }
}
