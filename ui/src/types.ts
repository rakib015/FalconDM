export type TaskStatus = "Queued" | "Downloading" | "Paused" | "Completed" | "Error";

export interface Segment {
  index: number;
  start: number;
  end: number;
  current: number;
  status: string;
}

export interface MediaOptions {
  download_playlist: boolean;
  playlist_items: string;
  playlist_title: string;
  subtitles_enabled: boolean;
  subtitle_langs: string;
  include_auto_subs: boolean;
  embed_subtitles: boolean;
  embed_thumbnail: boolean;
  embed_metadata: boolean;
  container: string;
  audio_lang: string;
  clip_start: string;
  clip_end: string;
}

export interface PlaylistEntry {
  index: number;
  id: string;
  title: string;
  duration: string;
  url: string;
}

export interface SubtitleTrack {
  lang: string;
  label: string;
  auto: boolean;
}

export interface AudioTrack {
  format_id: string;
  lang: string;
  label: string;
  abr: number;
}

export interface TorrentFileEntry {
  index: number;
  path: string;
  size: number;
}

export interface TorrentProbeResult {
  name: string;
  info_hash: string;
  total_size: number;
  files: TorrentFileEntry[];
  trackers: string[];
  is_multi_file: boolean;
  torrent_path?: string | null;
  error: string;
}

export interface EngineStatus {
  yt_dlp: boolean;
  ffmpeg: boolean;
  aria2c: boolean;
}

export interface DownloadTask {
  task_id: string;
  url: string;
  original_url: string;
  mirrors: string[];
  filename: string;
  save_path: string;
  category: string;
  file_size: number;
  downloaded_bytes: number;
  progress_pct: number;
  speed_bps: number;
  eta_seconds: number;
  status: TaskStatus;
  error_message: string;
  num_connections: number;
  latency_ms: number;
  resumable: boolean;
  format_id: string;
  sha256: string;
  md5: string;
  segments: Segment[];
  speed_limit_kbps?: number;
  media_options?: MediaOptions | null;
  is_torrent?: boolean;
  peers?: number;
  seeders?: number;
  upload_speed_bps?: number;
  selected_files?: number[];
  created_at: number;
}

export interface SiteRule {
  domain_pattern: string;
  connections?: number | null;
  user_agent?: string | null;
  proxy_url?: string | null;
  referer?: string | null;
}

export interface AppSettings {
  default_download_dir: string;
  default_threads: number;
  max_concurrent_tasks: number;
  theme_mode: "dark" | "light";
  github_acceleration_enabled: boolean;
  huggingface_acceleration_enabled: boolean;
  auto_speed_optimizer: boolean;
  auto_check_updates: boolean;
  minimize_to_tray: boolean;
  skipped_update_version: string;
  auto_folder_by_page_title: boolean;
  speed_limit_kbps: number;
  auto_extract_archives: boolean;
  post_download_action: string;
  clipboard_monitor: boolean;
  schedule_enabled: boolean;
  schedule_start_time: string;
  schedule_stop_time: string;
  proxy_url: string;
  speed_in_bits?: boolean;
  lan_remote_enabled?: boolean;
  site_rules?: SiteRule[];
  torrent_seed_ratio?: number;
}

export interface UpdateInfo {
  has_update: boolean;
  current_version: string;
  latest_version: string;
  release_name: string;
  release_notes: string;
  html_url: string;
  installer_url: string;
  installer_name: string;
  installer_size: number;
  error: string;
}

export interface MediaFormat {
  format_id: string;
  label: string;
  ext: string;
}

export interface MediaProbeResult {
  title: string;
  uploader: string;
  duration: string;
  thumbnail: string;
  formats: MediaFormat[];
  error: string;
  is_playlist?: boolean;
  playlist_title?: string;
  playlist_count?: number;
  entries?: PlaylistEntry[];
  subtitles?: SubtitleTrack[];
  audio_tracks?: AudioTrack[];
}
