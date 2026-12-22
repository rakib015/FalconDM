pub mod bridge;
pub mod engine;
pub mod models;
pub mod resolvers;
pub mod torrent;
pub mod updater;

use engine::DownloadManager;
use models::{AppSettings, DownloadTask, EngineStatus, MediaOptions, MediaProbeResult, TorrentProbeResult, UpdateInfo};
use std::path::Path;
use std::sync::atomic::{AtomicBool, Ordering};
use tauri::{
    menu::{Menu, MenuItem},
    tray::{MouseButton, TrayIconBuilder, TrayIconEvent},
    AppHandle, Emitter, Manager, State, WindowEvent,
};

static ALLOW_EXIT: AtomicBool = AtomicBool::new(false);

pub(crate) fn open_main_window(handle: &AppHandle) {
    if let Some(win) = handle.get_webview_window("main") {
        let _ = win.unminimize();
        let _ = win.show();
        let _ = win.set_always_on_top(true);
        let _ = win.set_focus();
        let _ = win.set_always_on_top(false);
        return;
    }
    let is_dark = handle
        .try_state::<DownloadManager>()
        .and_then(|mgr| mgr.settings.try_read().ok().map(|s| s.theme_mode != "light"))
        .unwrap_or(true);
    if let Ok(win) = tauri::WebviewWindowBuilder::new(
        handle,
        "main",
        tauri::WebviewUrl::App("index.html".into()),
    )
    .title("FalconDM v3.3.0")
    .inner_size(1180.0, 740.0)
    .min_inner_size(960.0, 620.0)
    .decorations(false)
    .transparent(true)
    .center()
    .build()
    {
        apply_fluent_vibrancy(&win, is_dark);
        let _ = win.set_always_on_top(true);
        let _ = win.set_focus();
        let _ = win.set_always_on_top(false);
    }
}

#[tauri::command]
async fn get_tasks(mgr: State<'_, DownloadManager>) -> Result<Vec<DownloadTask>, String> {
    Ok(mgr.list_tasks().await)
}

#[tauri::command]
async fn take_pending_prompts(mgr: State<'_, DownloadManager>) -> Result<Vec<serde_json::Value>, String> {
    Ok(mgr.take_pending_prompts().await)
}

#[tauri::command]
async fn add_download(
    mgr: State<'_, DownloadManager>,
    url: String,
    filename: Option<String>,
    save_dir: Option<String>,
    connections: Option<usize>,
    format_id: Option<String>,
    headers: Option<std::collections::HashMap<String, String>>,
    media_options: Option<MediaOptions>,
    selected_files: Option<Vec<usize>>,
) -> Result<DownloadTask, String> {
    mgr.add_download(
        url,
        filename,
        save_dir,
        connections,
        format_id,
        headers,
        media_options,
        selected_files,
    )
    .await
}

#[tauri::command]
async fn pause_task(mgr: State<'_, DownloadManager>, task_id: String) -> Result<(), String> {
    mgr.pause_task(&task_id).await;
    Ok(())
}

#[tauri::command]
async fn resume_task(mgr: State<'_, DownloadManager>, task_id: String) -> Result<(), String> {
    mgr.resume_task(&task_id).await;
    Ok(())
}

#[tauri::command]
async fn remove_task(
    mgr: State<'_, DownloadManager>,
    task_id: String,
    delete_file: bool,
) -> Result<(), String> {
    mgr.remove_task(&task_id, delete_file).await;
    Ok(())
}

#[tauri::command]
async fn update_task_url(
    mgr: State<'_, DownloadManager>,
    task_id: String,
    new_url: String,
) -> Result<(), String> {
    mgr.update_task_url(&task_id, new_url).await
}

#[tauri::command]
async fn convert_media(
    mgr: State<'_, DownloadManager>,
    task_id: String,
    target_ext: String,
) -> Result<String, String> {
    mgr.convert_media(&task_id, &target_ext).await
}

#[tauri::command]
async fn pause_all(mgr: State<'_, DownloadManager>) -> Result<(), String> {
    mgr.pause_all().await;
    Ok(())
}

#[tauri::command]
async fn resume_all(mgr: State<'_, DownloadManager>) -> Result<(), String> {
    mgr.resume_all().await;
    Ok(())
}

#[tauri::command]
async fn clear_failed(mgr: State<'_, DownloadManager>) -> Result<usize, String> {
    Ok(mgr.clear_by_status(models::TaskStatus::Error).await)
}

#[tauri::command]
async fn clear_completed(mgr: State<'_, DownloadManager>) -> Result<usize, String> {
    Ok(mgr.clear_by_status(models::TaskStatus::Completed).await)
}

#[tauri::command]
async fn compute_hashes(
    mgr: State<'_, DownloadManager>,
    task_id: String,
) -> Result<(String, String), String> {
    mgr.compute_hashes(&task_id).await
}

#[tauri::command]
async fn probe_media(
    mgr: State<'_, DownloadManager>,
    url: String,
) -> Result<MediaProbeResult, String> {
    Ok(mgr.probe_media(&url).await)
}

#[tauri::command]
async fn probe_torrent(
    mgr: State<'_, DownloadManager>,
    source: String,
    base64_data: Option<String>,
) -> Result<TorrentProbeResult, String> {
    Ok(mgr.probe_torrent(&source, base64_data.as_deref()).await)
}

#[tauri::command]
async fn repair_media_engine(
    mgr: State<'_, DownloadManager>,
    task_id: Option<String>,
) -> Result<String, String> {
    mgr.repair_media_engine(task_id.as_deref()).await
}

#[tauri::command]
async fn repair_torrent_engine(
    mgr: State<'_, DownloadManager>,
    task_id: Option<String>,
) -> Result<String, String> {
    mgr.repair_torrent_engine(task_id.as_deref()).await
}

#[tauri::command]
async fn get_engine_status(mgr: State<'_, DownloadManager>) -> Result<EngineStatus, String> {
    Ok(mgr.get_engine_status().await)
}

#[tauri::command]
async fn pick_torrent_file() -> Result<Option<String>, String> {
    #[cfg(target_os = "windows")]
    {
        let ps = "Add-Type -AssemblyName System.Windows.Forms; \
                  $d = New-Object System.Windows.Forms.OpenFileDialog; \
                  $d.Filter = 'Torrent Files (*.torrent)|*.torrent|All Files (*.*)|*.*'; \
                  $d.Title = 'Select .torrent File'; \
                  if ($d.ShowDialog() -eq [System.Windows.Forms.DialogResult]::OK) { Write-Output $d.FileName }";
        let mut cmd = tokio::process::Command::new("powershell");
        cmd.args(["-NoProfile", "-STA", "-Command", ps]);
        const CREATE_NO_WINDOW: u32 = 0x08000000;
        cmd.creation_flags(CREATE_NO_WINDOW);
        let out = cmd.output().await.map_err(|e| e.to_string())?;
        let path = String::from_utf8_lossy(&out.stdout).trim().to_string();
        if path.is_empty() {
            Ok(None)
        } else {
            Ok(Some(path))
        }
    }
    #[cfg(not(target_os = "windows"))]
    {
        Ok(None)
    }
}

#[tauri::command]
async fn set_task_speed_limit(
    mgr: State<'_, DownloadManager>,
    task_id: String,
    limit_kbps: u64,
) -> Result<(), String> {
    mgr.set_task_speed_limit(&task_id, limit_kbps).await;
    Ok(())
}

#[tauri::command]
fn get_local_ip() -> String {
    if let Ok(sock) = std::net::UdpSocket::bind("0.0.0.0:0") {
        if sock.connect("8.8.8.8:80").is_ok() {
            if let Ok(addr) = sock.local_addr() {
                return addr.ip().to_string();
            }
        }
    }
    "127.0.0.1".to_string()
}

#[tauri::command]
fn extract_batch_urls(input: String, ext_filter: Option<String>) -> Vec<String> {
    let mut results = Vec::new();
    for line in input.lines() {
        let trimmed = line.trim();
        if trimmed.contains('[') && trimmed.contains(']') && trimmed.contains('-') {
            results.extend(resolvers::expand_pattern(trimmed));
        }
    }
    if results.is_empty() {
        results = resolvers::extract_urls_from_text(&input, ext_filter.as_deref());
    }
    results
}

#[tauri::command]
fn open_file(path: String) -> Result<(), String> {
    open::that(&path).map_err(|e| e.to_string())
}

#[tauri::command]
fn open_folder(path: String) -> Result<(), String> {
    let p = Path::new(&path);
    let target = if p.is_file() {
        p.parent().unwrap_or(p)
    } else {
        p
    };
    open::that(target).map_err(|e| e.to_string())
}

#[tauri::command]
async fn pick_folder(initial_dir: Option<String>) -> Result<Option<String>, String> {
    #[cfg(target_os = "windows")]
    {
        let init = initial_dir.unwrap_or_default().replace('\'', "''");
        let ps = format!(
            "Add-Type -AssemblyName System.Windows.Forms; \
             $d = New-Object System.Windows.Forms.FolderBrowserDialog; \
             $d.Description = 'Select Download Folder'; \
             if ('{init}' -and (Test-Path '{init}')) {{ $d.SelectedPath = '{init}' }}; \
             if ($d.ShowDialog() -eq [System.Windows.Forms.DialogResult]::OK) {{ Write-Output $d.SelectedPath }}"
        );
        let mut cmd = tokio::process::Command::new("powershell");
        cmd.args(["-NoProfile", "-STA", "-Command", &ps]);
        const CREATE_NO_WINDOW: u32 = 0x08000000;
        cmd.creation_flags(CREATE_NO_WINDOW);
        let out = cmd.output().await.map_err(|e| e.to_string())?;
        let path = String::from_utf8_lossy(&out.stdout).trim().to_string();
        if path.is_empty() {
            Ok(None)
        } else {
            Ok(Some(path))
        }
    }
    #[cfg(not(target_os = "windows"))]
    {
        let _ = initial_dir;
        Ok(None)
    }
}

#[tauri::command]
async fn get_settings(mgr: State<'_, DownloadManager>) -> Result<AppSettings, String> {
    Ok(mgr.settings.read().await.clone())
}

#[tauri::command]
async fn save_settings(
    app: AppHandle,
    mgr: State<'_, DownloadManager>,
    settings: AppSettings,
) -> Result<(), String> {
    let dark = settings.theme_mode != "light";
    mgr.save_settings(settings).await;
    if let Some(win) = app.get_webview_window("main") {
        apply_fluent_vibrancy(&win, dark);
    }
    Ok(())
}

#[tauri::command]
async fn check_updates() -> Result<UpdateInfo, String> {
    Ok(updater::check_for_updates().await)
}

#[tauri::command]
async fn install_update(
    app: AppHandle,
    installer_url: String,
    installer_name: String,
) -> Result<(), String> {
    updater::download_and_install(installer_url, installer_name).await?;
    ALLOW_EXIT.store(true, Ordering::SeqCst);
    app.exit(0);
    Ok(())
}

#[tauri::command]
fn window_minimize(win: tauri::WebviewWindow) {
    let _ = win.minimize();
}

#[tauri::command]
fn window_maximize(win: tauri::WebviewWindow) {
    if win.is_maximized().unwrap_or(false) {
        let _ = win.unmaximize();
    } else {
        let _ = win.maximize();
    }
}

#[tauri::command]
fn window_close(app: AppHandle, win: tauri::WebviewWindow, mgr: State<'_, DownloadManager>) {
    if win.label() == "popup" {
        let _ = win.close();
        return;
    }
    let minimize = tauri::async_runtime::block_on(async {
        mgr.settings.read().await.minimize_to_tray
    });
    if minimize {
        let _ = win.close();
    } else {
        tauri::async_runtime::block_on(async {
            mgr.shutdown_all_sidecars().await;
        });
        ALLOW_EXIT.store(true, Ordering::SeqCst);
        app.exit(0);
    }
}

fn apply_fluent_vibrancy(win: &tauri::WebviewWindow, dark: bool) {
    #[cfg(target_os = "windows")]
    {
        if window_vibrancy::apply_mica(win, Some(dark)).is_err() {
            let _ = window_vibrancy::apply_acrylic(
                win,
                Some(if dark { (18, 22, 34, 200) } else { (245, 247, 252, 210) }),
            );
        }
    }
    let _ = (win, dark);
}

fn handle_native_messaging_if_invoked() -> bool {
    let is_native = std::env::args().any(|a| {
        a.starts_with("chrome-extension://") || a.ends_with("com.falcondm.downloader_firefox.json")
    });
    if !is_native {
        return false;
    }

    use std::io::{Read, Write};
    let mut len_buf = [0u8; 4];
    if std::io::stdin().read_exact(&mut len_buf).is_ok() {
        let len = u32::from_le_bytes(len_buf) as usize;
        if len > 0 && len < 1_048_576 {
            let mut msg_buf = vec![0u8; len];
            let _ = std::io::stdin().read_exact(&mut msg_buf);
        }
    }

    if std::net::TcpStream::connect("127.0.0.1:9666").is_err() {
        if let Ok(exe) = std::env::current_exe() {
            let mut cmd = std::process::Command::new(exe);
            cmd.arg("--tray");
            #[cfg(target_os = "windows")]
            {
                use std::os::windows::process::CommandExt;
                const DETACHED_PROCESS: u32 = 0x00000008;
                const CREATE_NO_WINDOW: u32 = 0x08000000;
                cmd.creation_flags(DETACHED_PROCESS | CREATE_NO_WINDOW);
            }
            let _ = cmd.spawn();
        }
    }

    let reply = br#"{"status":"ok","launched":true}"#;
    let out_len = (reply.len() as u32).to_le_bytes();
    let mut out = std::io::stdout();
    let _ = out.write_all(&out_len);
    let _ = out.write_all(reply);
    let _ = out.flush();
    true
}

fn find_cli_torrent_arg() -> Option<String> {
    std::env::args().skip(1).find(|a| {
        let lower = a.trim().to_lowercase();
        lower.starts_with("magnet:?")
            || (lower.ends_with(".torrent") && Path::new(a.trim()).is_file())
    })
}

fn forward_cli_torrent_to_running_instance(target: &str) -> bool {
    use std::io::Write;
    let Ok(mut stream) = std::net::TcpStream::connect("127.0.0.1:9666") else {
        return false;
    };
    let payload = serde_json::json!({ "url": target }).to_string();
    let req = format!(
        "POST /download HTTP/1.1\r\nHost: 127.0.0.1:9666\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{}",
        payload.len(),
        payload
    );
    let _ = stream.write_all(req.as_bytes());
    let _ = stream.flush();
    true
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    if handle_native_messaging_if_invoked() {
        return;
    }
    let cli_torrent = find_cli_torrent_arg();
    if let Some(ref target) = cli_torrent {
        if forward_cli_torrent_to_running_instance(target) {
            return;
        }
    }
    let mgr = DownloadManager::new();
    let mgr_setup = mgr.clone();

    tauri::Builder::default()
        .manage(mgr.clone())
        .setup(move |app| {
            let handle = app.handle().clone();
            let mgr_async = mgr_setup.clone();
            let mgr_bg = mgr_setup.clone();
            let cli_pending = cli_torrent.clone();
            tauri::async_runtime::spawn(async move {
                mgr_async.set_app_handle(handle).await;
                let mgr_srv = mgr_async.clone();
                tokio::spawn(async move {
                    bridge::start_bridge_servers(mgr_srv).await;
                });
                if let Some(target) = cli_pending {
                    tokio::time::sleep(std::time::Duration::from_millis(450)).await;
                    let _ = mgr_async
                        .prompt_incoming_download(
                            target,
                            None,
                            None,
                            None,
                            std::collections::HashMap::new(),
                        )
                        .await;
                }
            });
            tauri::async_runtime::spawn(async move {
                mgr_bg.start_background_services().await;
            });

            let start_in_tray = std::env::args().any(|a| a == "--tray" || a == "--minimized");
            if !start_in_tray {
                open_main_window(app.handle());
            }

            // System Tray
            let open_i = MenuItem::with_id(app, "open", "Open FalconDM", true, None::<&str>)?;
            let settings_i = MenuItem::with_id(app, "settings", "Settings...", true, None::<&str>)?;
            let resume_i = MenuItem::with_id(app, "resume_all", "Resume All", true, None::<&str>)?;
            let pause_i = MenuItem::with_id(app, "pause_all", "Pause All", true, None::<&str>)?;
            let quit_i = MenuItem::with_id(app, "quit", "Exit FalconDM", true, None::<&str>)?;
            let menu = Menu::with_items(app, &[&open_i, &settings_i, &resume_i, &pause_i, &quit_i])?;

            let mgr_menu = mgr_setup.clone();
            let _tray = TrayIconBuilder::new()
                .icon(app.default_window_icon().unwrap().clone())
                .menu(&menu)
                .tooltip("FalconDM v3.3.0 — Spatial Glass")
                .on_menu_event(move |app, event| match event.id.as_ref() {
                    "open" => open_main_window(app),
                    "settings" => {
                        let existed = app.get_webview_window("main").is_some();
                        open_main_window(app);
                        let h = app.clone();
                        tauri::async_runtime::spawn(async move {
                            if !existed {
                                tokio::time::sleep(std::time::Duration::from_millis(550)).await;
                            }
                            let _ = h.emit_to("main", "open-settings", ());
                        });
                    }
                    "resume_all" => {
                        let m = mgr_menu.clone();
                        tauri::async_runtime::spawn(async move { m.resume_all().await; });
                    }
                    "pause_all" => {
                        let m = mgr_menu.clone();
                        tauri::async_runtime::spawn(async move { m.pause_all().await; });
                    }
                    "quit" => {
                        let m = mgr_menu.clone();
                        tauri::async_runtime::block_on(async move { m.shutdown_all_sidecars().await; });
                        ALLOW_EXIT.store(true, Ordering::SeqCst);
                        app.exit(0);
                    }
                    _ => {}
                })
                .on_tray_icon_event(|tray, event| {
                    let should_open = matches!(
                        event,
                        TrayIconEvent::Click {
                            button: MouseButton::Left,
                            ..
                        } | TrayIconEvent::DoubleClick {
                            button: MouseButton::Left,
                            ..
                        }
                    );
                    if should_open {
                        open_main_window(tray.app_handle());
                    }
                })
                .build(app)?;

            Ok(())
        })
        .on_window_event(|window, event| {
            if let WindowEvent::CloseRequested { .. } = event {
                if window.label() == "main" {
                    let mgr = window.state::<DownloadManager>();
                    let minimize = tauri::async_runtime::block_on(async {
                        mgr.settings.read().await.minimize_to_tray
                    });
                    if !minimize {
                        ALLOW_EXIT.store(true, Ordering::SeqCst);
                    }
                }
            }
        })
        .invoke_handler(tauri::generate_handler![
            get_tasks,
            take_pending_prompts,
            add_download,
            pause_task,
            resume_task,
            remove_task,
            update_task_url,
            convert_media,
            pause_all,
            resume_all,
            clear_failed,
            clear_completed,
            compute_hashes,
            probe_media,
            probe_torrent,
            repair_media_engine,
            repair_torrent_engine,
            get_engine_status,
            pick_torrent_file,
            set_task_speed_limit,
            get_local_ip,
            extract_batch_urls,
            open_file,
            open_folder,
            pick_folder,
            get_settings,
            save_settings,
            check_updates,
            install_update,
            window_minimize,
            window_maximize,
            window_close,
        ])
        .build(tauri::generate_context!())
        .expect("error while building FalconDM v3.3.0")
        .run(|app_handle, event| {
            match event {
                tauri::RunEvent::ExitRequested { api, code, .. } => {
                    if code.is_none() && !ALLOW_EXIT.load(Ordering::SeqCst) {
                        api.prevent_exit();
                    }
                }
                tauri::RunEvent::Exit => {
                    let mgr = app_handle.state::<DownloadManager>();
                    tauri::async_runtime::block_on(async {
                        mgr.shutdown_all_sidecars().await;
                    });
                }
                _ => {}
            }
        });
}
