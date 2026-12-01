import { useEffect, useMemo, useState } from "react";
import { invoke } from "@tauri-apps/api/core";
import { listen } from "@tauri-apps/api/event";
import {
  Download,
  Play,
  Pause,
  Trash2,
  FolderOpen,
  Film,
  Settings as SettingsIcon,
  RefreshCw,
  Search,
  Sun,
  Moon,
  Minus,
  Square,
  X,
  Copy,
  ShieldCheck,
  ExternalLink,
  Layers,
  Zap,
} from "lucide-react";
import type { AppSettings, DownloadTask, MediaProbeResult, UpdateInfo } from "./types";

function formatBytes(bytes: number): string {
  if (!bytes || bytes <= 0) return "0 B";
  const units = ["B", "KB", "MB", "GB", "TB"];
  let i = 0;
  let n = bytes;
  while (n >= 1024 && i < units.length - 1) {
    n /= 1024;
    i++;
  }
  return `${n.toFixed(i === 0 ? 0 : 1)} ${units[i]}`;
}

function formatSpeed(bps: number): string {
  if (!bps || bps <= 0) return "0 KB/s";
  if (bps >= 1024 * 1024) return `${(bps / (1024 * 1024)).toFixed(1)} MB/s`;
  return `${(bps / 1024).toFixed(0)} KB/s`;
}

function formatEta(sec: number): string {
  if (!sec || sec <= 0 || sec > 86400 * 30) return "--:--";
  const h = Math.floor(sec / 3600);
  const m = Math.floor((sec % 3600) / 60);
  const s = sec % 60;
  if (h > 0) return `${String(h).padStart(2, "0")}:${String(m).padStart(2, "0")}:${String(s).padStart(2, "0")}`;
  return `${String(m).padStart(2, "0")}:${String(s).padStart(2, "0")}`;
}

function extBadge(name: string): string {
  const ext = name.split(".").pop()?.toUpperCase() || "FILE";
  return ext.slice(0, 4);
}

export default function App() {
  const [tasks, setTasks] = useState<DownloadTask[]>([]);
  const [filter, setFilter] = useState<string>("All");
  const [search, setSearch] = useState<string>("");
  const [selectedId, setSelectedId] = useState<string | null>(null);
  const [settings, setSettings] = useState<AppSettings | null>(null);
  const [lightMode, setLightMode] = useState<boolean>(false);

  // Modals
  const [showAdd, setShowAdd] = useState(false);
  const [addInput, setAddInput] = useState("");
  const [addConnections, setAddConnections] = useState(16);

  const [showMedia, setShowMedia] = useState(false);
  const [mediaUrl, setMediaUrl] = useState("");
  const [mediaProbe, setMediaProbe] = useState<MediaProbeResult | null>(null);
  const [mediaProbing, setMediaProbing] = useState(false);

  const [showSettings, setShowSettings] = useState(false);
  const [updateInfo, setUpdateInfo] = useState<UpdateInfo | null>(null);

  useEffect(() => {
    invoke<DownloadTask[]>("get_tasks").then(setTasks).catch(() => {});
    invoke<AppSettings>("get_settings")
      .then((s) => {
        setSettings(s);
        setAddConnections(s.default_threads);
        const isLight = s.theme_mode === "light";
        setLightMode(isLight);
        document.body.classList.toggle("light", isLight);
        if (s.auto_check_updates) {
          setTimeout(() => {
            invoke<UpdateInfo>("check_updates")
              .then((u) => {
                if (u.has_update && u.latest_version !== s.skipped_update_version) {
                  setUpdateInfo(u);
                }
              })
              .catch(() => {});
          }, 3500);
        }
      })
      .catch(() => {});

    const unlisten = listen<DownloadTask[]>("tasks-updated", (ev) => {
      setTasks(ev.payload);
    });
    return () => {
      unlisten.then((fn) => fn());
    };
  }, []);

  const toggleTheme = async () => {
    const next = !lightMode;
    setLightMode(next);
    document.body.classList.toggle("light", next);
    if (settings) {
      const updated = { ...settings, theme_mode: next ? ("light" as const) : ("dark" as const) };
      setSettings(updated);
      await invoke("save_settings", { settings: updated }).catch(() => {});
    }
  };

  const counts = useMemo(() => {
    return {
      All: tasks.length,
      Downloading: tasks.filter((t) => t.status === "Downloading" || t.status === "Queued").length,
      Completed: tasks.filter((t) => t.status === "Completed").length,
      Paused: tasks.filter((t) => t.status === "Paused").length,
      Error: tasks.filter((t) => t.status === "Error").length,
      Video: tasks.filter((t) => t.category === "Video").length,
      Audio: tasks.filter((t) => t.category === "Audio").length,
      Compressed: tasks.filter((t) => t.category === "Compressed").length,
      Program: tasks.filter((t) => t.category === "Program").length,
    };
  }, [tasks]);

  const filteredTasks = useMemo(() => {
    return tasks.filter((t) => {
      if (filter === "Downloading" && t.status !== "Downloading" && t.status !== "Queued") return false;
      if (filter === "Completed" && t.status !== "Completed") return false;
      if (filter === "Paused" && t.status !== "Paused") return false;
      if (filter === "Error" && t.status !== "Error") return false;
      if (["Video", "Audio", "Compressed", "Program"].includes(filter) && t.category !== filter) return false;
      if (search.trim()) {
        const q = search.toLowerCase();
        return t.filename.toLowerCase().includes(q) || t.url.toLowerCase().includes(q);
      }
      return true;
    });
  }, [tasks, filter, search]);

  const selectedTask = useMemo(
    () => tasks.find((t) => t.task_id === selectedId) || null,
    [tasks, selectedId]
  );

  const totalSpeed = useMemo(
    () => tasks.filter((t) => t.status === "Downloading").reduce((acc, t) => acc + t.speed_bps, 0),
    [tasks]
  );

  const handleAddSubmit = async () => {
    const raw = addInput.trim();
    if (!raw) return;
    const urls = await invoke<string[]>("extract_batch_urls", { input: raw, extFilter: null });
    const targets = urls.length > 0 ? urls : [raw];
    for (const u of targets) {
      await invoke("add_download", {
        url: u,
        filename: null,
        saveDir: null,
        connections: addConnections,
        formatId: null,
      });
    }
    setAddInput("");
    setShowAdd(false);
  };

  const handleProbeMedia = async () => {
    if (!mediaUrl.trim()) return;
    setMediaProbing(true);
    try {
      const res = await invoke<MediaProbeResult>("probe_media", { url: mediaUrl.trim() });
      setMediaProbe(res);
    } finally {
      setMediaProbing(false);
    }
  };

  const handleStartMedia = async (formatId: string) => {
    if (!mediaUrl.trim()) return;
    await invoke("add_download", {
      url: mediaUrl.trim(),
      filename: mediaProbe?.title || null,
      saveDir: null,
      connections: null,
      formatId,
    });
    setShowMedia(false);
    setMediaUrl("");
    setMediaProbe(null);
  };

  const handleManualUpdateCheck = async () => {
    const u = await invoke<UpdateInfo>("check_updates");
    setUpdateInfo(u);
  };

  return (
    <div className="app-shell">
      {/* Custom Windows 11 Mica Titlebar */}
      <div className="titlebar" data-tauri-drag-region>
        <div className="brand" data-tauri-drag-region>
          <img src="/icon.png" alt="FalconDM" style={{ width: 24, height: 24, borderRadius: 6 }} />
          <span>FalconDM</span>
          <span className="ver-pill">v3.0 Fluent Glass</span>
          <span className="bridge-pill">● Bridge :9666</span>
        </div>

        <div className="win-actions">
          <button className="theme-toggle" onClick={toggleTheme}>
            {lightMode ? <Moon size={12} /> : <Sun size={12} />}
            {lightMode ? "Dark Glass" : "Light Glass"}
          </button>
          <button className="win-btn" onClick={() => invoke("window_minimize")}><Minus size={14} /></button>
          <button className="win-btn" onClick={() => invoke("window_maximize")}><Square size={12} /></button>
          <button className="win-btn close" onClick={() => invoke("window_close")}><X size={14} /></button>
        </div>
      </div>

      <div className="workspace">
        {/* Navigation Rail */}
        <aside className="sidebar">
          <div className="nav-section">OVERVIEW</div>
          {[
            { id: "All", label: "All Downloads", count: counts.All },
            { id: "Downloading", label: "Downloading", count: counts.Downloading },
            { id: "Completed", label: "Completed", count: counts.Completed },
            { id: "Paused", label: "Paused", count: counts.Paused },
            { id: "Error", label: "Failed", count: counts.Error },
          ].map((item) => (
            <div
              key={item.id}
              className={`nav-item ${filter === item.id ? "active" : ""}`}
              onClick={() => setFilter(item.id)}
            >
              <span className="nav-left">{item.label}</span>
              <span className="badge">{item.count}</span>
            </div>
          ))}

          <div className="nav-section">CATEGORIES</div>
          {[
            { id: "Video", label: "Videos", count: counts.Video },
            { id: "Audio", label: "Audio", count: counts.Audio },
            { id: "Compressed", label: "Archives", count: counts.Compressed },
            { id: "Program", label: "Programs", count: counts.Program },
          ].map((item) => (
            <div
              key={item.id}
              className={`nav-item ${filter === item.id ? "active" : ""}`}
              onClick={() => setFilter(item.id)}
            >
              <span className="nav-left">{item.label}</span>
              <span className="badge">{item.count}</span>
            </div>
          ))}

          <div className="sidebar-speed-card">
            <div style={{ display: "flex", justifyContent: "space-between", fontSize: 10, fontWeight: 700, color: "#10b981" }}>
              <span>● LIVE THROUGHPUT</span>
              <span>{counts.Downloading} Active</span>
            </div>
            <div style={{ fontSize: 20, fontWeight: 800, color: "var(--accent)" }}>{formatSpeed(totalSpeed)}</div>
            <div style={{ fontSize: 10.5, color: "var(--text-secondary)" }}>Rust Zero-Copy Engine</div>
          </div>
        </aside>

        {/* Main Content */}
        <main className="main-panel">
          <div className="toolbar">
            <div className="pill-group">
              <button className="btn btn-primary" onClick={() => setShowAdd(true)}>
                <Download size={13} /> New Download
              </button>
              <button
                className="btn"
                onClick={() => selectedId && invoke("resume_task", { taskId: selectedId })}
              >
                <Play size={13} /> Start
              </button>
              <button
                className="btn"
                onClick={() => selectedId && invoke("pause_task", { taskId: selectedId })}
              >
                <Pause size={13} /> Pause
              </button>
              <button
                className="btn"
                onClick={() => selectedId && invoke("remove_task", { taskId: selectedId, deleteFile: false })}
              >
                <Trash2 size={13} /> Delete
              </button>
              <button className="btn" onClick={() => setShowMedia(true)}>
                <Film size={13} /> Grab Video
              </button>
              <button className="btn" onClick={handleManualUpdateCheck} title="Check for Updates">
                <RefreshCw size={13} />
              </button>
              <button className="btn" onClick={() => setShowSettings(true)} title="Settings">
                <SettingsIcon size={13} />
              </button>
            </div>

            <div className="search-box">
              <Search size={13} color="var(--text-secondary)" />
              <input
                placeholder="Search downloads or URL..."
                value={search}
                onChange={(e) => setSearch(e.target.value)}
              />
            </div>
          </div>

          {/* Download Cards */}
          <div className="download-list">
            {filteredTasks.length === 0 ? (
              <div style={{ margin: "auto", textAlign: "center", color: "var(--text-secondary)", padding: 40 }}>
                <Layers size={36} style={{ opacity: 0.4, marginBottom: 10 }} />
                <div style={{ fontSize: 15, fontWeight: 700, color: "var(--text-primary)", marginBottom: 6 }}>
                  Ready for Turbo Downloads
                </div>
                <div style={{ fontSize: 12.5, marginBottom: 14 }}>
                  Click "+ New Download" or send links directly from your Chrome/Edge extension.
                </div>
                <button className="btn btn-primary" onClick={() => setShowAdd(true)}>
                  + Add URL or Batch Links
                </button>
              </div>
            ) : (
              filteredTasks.map((task) => {
                const isDone = task.status === "Completed";
                const isErr = task.status === "Error";
                const isPaused = task.status === "Paused";
                const segs = task.segments.length > 0 ? task.segments : Array.from({ length: 8 }, (_, idx) => ({
                  index: idx,
                  start: 0,
                  end: 1,
                  current: isDone ? 2 : 0,
                  status: isDone ? "completed" : "pending",
                }));

                return (
                  <div
                    key={task.task_id}
                    className={`dl-card ${selectedId === task.task_id ? "selected" : ""}`}
                    onClick={() => setSelectedId(task.task_id)}
                  >
                    <div className="dl-top">
                      <div className="dl-left">
                        <div className={`file-badge ${isDone ? "done" : isErr ? "err" : isPaused ? "paused" : ""}`}>
                          {extBadge(task.filename)}
                        </div>
                        <div style={{ minWidth: 0 }}>
                          <div className="dl-name">{task.filename}</div>
                          <div style={{ fontSize: 11, color: "var(--text-secondary)" }}>
                            {isErr ? task.error_message : `${task.category} • ${task.num_connections} Connections`}
                          </div>
                        </div>
                      </div>

                      <div className="dl-meta">
                        {task.status === "Downloading" && (
                          <>
                            <span style={{ color: "#10b981", fontWeight: 700 }}>{formatSpeed(task.speed_bps)}</span>
                            <span>
                              {formatBytes(task.downloaded_bytes)} / {formatBytes(task.file_size)} ({task.progress_pct.toFixed(0)}%)
                            </span>
                            <span>ETA {formatEta(task.eta_seconds)}</span>
                          </>
                        )}
                        {isDone && (
                          <>
                            <span style={{ color: "#10b981", fontWeight: 700 }}>✓ Completed</span>
                            <span>{formatBytes(task.file_size)}</span>
                          </>
                        )}
                        {isPaused && (
                          <>
                            <span style={{ color: "#f59e0b", fontWeight: 600 }}>⏸ Paused</span>
                            <span>{task.progress_pct.toFixed(0)}%</span>
                          </>
                        )}
                        {isErr && <span style={{ color: "#ef4444", fontWeight: 700 }}>✕ Error</span>}

                        <div className="dl-actions" onClick={(e) => e.stopPropagation()}>
                          {isDone ? (
                            <button className="icon-mini" title="Open File" onClick={() => invoke("open_file", { path: task.save_path })}>
                              <ExternalLink size={12} />
                            </button>
                          ) : task.status === "Downloading" ? (
                            <button className="icon-mini" title="Pause" onClick={() => invoke("pause_task", { taskId: task.task_id })}>
                              <Pause size={12} />
                            </button>
                          ) : (
                            <button className="icon-mini" title="Resume" onClick={() => invoke("resume_task", { taskId: task.task_id })}>
                              <Play size={12} />
                            </button>
                          )}
                          <button className="icon-mini" title="Open Folder" onClick={() => invoke("open_folder", { path: task.save_path })}>
                            <FolderOpen size={12} />
                          </button>
                        </div>
                      </div>
                    </div>

                    {(task.status === "Downloading" || isPaused) && (
                      <div className="seg-bar">
                        {segs.slice(0, 16).map((s, idx) => {
                          const tot = s.end >= s.start ? s.end - s.start + 1 : 1;
                          const pct = s.status === "completed" ? 100 : Math.min(100, ((s.current - s.start) / tot) * 100);
                          return (
                            <div className="seg" key={idx}>
                              <div className={`seg-fill ${s.status === "completed" ? "done" : ""}`} style={{ width: `${pct}%` }} />
                            </div>
                          );
                        })}
                      </div>
                    )}
                  </div>
                );
              })
            )}
          </div>
        </main>

        {/* Right Slide-Over Task Inspector */}
        {selectedTask && (
          <aside className="inspector">
            <div style={{ display: "flex", justifyContent: "space-between", alignItems: "center" }}>
              <span style={{ fontWeight: 700, fontSize: 13 }}>Task Inspector</span>
              <button className="icon-mini" onClick={() => setSelectedId(null)}><X size={12} /></button>
            </div>

            <div className="dl-card" style={{ cursor: "default" }}>
              <div style={{ fontWeight: 700, fontSize: 12.5, wordBreak: "break-word" }}>{selectedTask.filename}</div>
              <div style={{ fontSize: 11, color: "var(--text-secondary)" }}>
                Status: <strong>{selectedTask.status}</strong> • Size: {formatBytes(selectedTask.file_size)}
              </div>
              <div style={{ fontSize: 11, color: "var(--text-secondary)", wordBreak: "break-all" }}>
                Save To: {selectedTask.save_path}
              </div>
              <div style={{ fontSize: 11, color: "var(--accent)", wordBreak: "break-all" }}>
                {selectedTask.url}
              </div>
            </div>

            <div style={{ display: "flex", gap: 6 }}>
              <button className="btn" style={{ flex: 1, justifyContent: "center" }} onClick={() => navigator.clipboard.writeText(selectedTask.url)}>
                <Copy size={12} /> Copy URL
              </button>
              <button className="btn" style={{ flex: 1, justifyContent: "center" }} onClick={() => invoke("open_folder", { path: selectedTask.save_path })}>
                <FolderOpen size={12} /> Folder
              </button>
            </div>

            {selectedTask.status === "Completed" && (
              <div className="dl-card" style={{ cursor: "default" }}>
                <div style={{ display: "flex", justifyContent: "space-between", alignItems: "center" }}>
                  <span style={{ fontSize: 11.5, fontWeight: 700 }}>Integrity & Checksum</span>
                  <button
                    className="btn"
                    style={{ padding: "4px 9px", fontSize: 10.5 }}
                    onClick={() => invoke("compute_hashes", { taskId: selectedTask.task_id })}
                  >
                    <ShieldCheck size={11} /> Verify
                  </button>
                </div>
                {selectedTask.sha256 && (
                  <div style={{ fontSize: 10, color: "var(--text-secondary)", wordBreak: "break-all", userSelect: "text" }}>
                    <strong>SHA-256:</strong> {selectedTask.sha256}
                  </div>
                )}
                {selectedTask.md5 && (
                  <div style={{ fontSize: 10, color: "var(--text-secondary)", wordBreak: "break-all", userSelect: "text" }}>
                    <strong>MD5:</strong> {selectedTask.md5}
                  </div>
                )}
              </div>
            )}
          </aside>
        )}
      </div>

      {/* Floating Mini-Widget */}
      {counts.Downloading > 0 && (
        <div className="mini-widget">
          <div style={{ display: "flex", justifyContent: "space-between", fontSize: 11, fontWeight: 700 }}>
            <span>⚡ Active: {counts.Downloading}</span>
            <span style={{ color: "#10b981" }}>{formatSpeed(totalSpeed)}</span>
          </div>
          <div style={{ height: 5, borderRadius: 99, background: "rgba(148,163,184,0.2)", overflow: "hidden" }}>
            <div
              style={{
                width: `${tasks.find((t) => t.status === "Downloading")?.progress_pct || 0}%`,
                height: "100%",
                background: "linear-gradient(90deg, #2563eb, #38bdf8)",
              }}
            />
          </div>
        </div>
      )}

      {/* Add Download / Batch Modal */}
      {showAdd && (
        <div className="modal-backdrop" onClick={() => setShowAdd(false)}>
          <div className="modal" onClick={(e) => e.stopPropagation()}>
            <div style={{ display: "flex", justifyContent: "space-between", alignItems: "center" }}>
              <span style={{ fontWeight: 700, fontSize: 15 }}>New Download / Batch Extractor</span>
              <button className="icon-mini" onClick={() => setShowAdd(false)}><X size={13} /></button>
            </div>
            <textarea
              className="input"
              rows={4}
              placeholder="Paste URL, thunder://, flashget://, pattern [01-10], or messy text containing multiple links..."
              value={addInput}
              onChange={(e) => setAddInput(e.target.value)}
            />
            <div style={{ display: "flex", justifyContent: "space-between", alignItems: "center" }}>
              <label style={{ fontSize: 12, color: "var(--text-secondary)" }}>
                Connections:
                <select
                  className="input"
                  style={{ width: 90, marginLeft: 8, padding: "5px 8px" }}
                  value={addConnections}
                  onChange={(e) => setAddConnections(Number(e.target.value))}
                >
                  {[4, 8, 16, 32].map((n) => (
                    <option key={n} value={n}>{n} Streams</option>
                  ))}
                </select>
              </label>
              <button className="btn btn-primary" onClick={handleAddSubmit}>Start Download</button>
            </div>
          </div>
        </div>
      )}

      {/* Video & Media Grabber Modal */}
      {showMedia && (
        <div className="modal-backdrop" onClick={() => setShowMedia(false)}>
          <div className="modal" onClick={(e) => e.stopPropagation()}>
            <div style={{ display: "flex", justifyContent: "space-between", alignItems: "center" }}>
              <span style={{ fontWeight: 700, fontSize: 15 }}>Universal Video & Media Grabber</span>
              <button className="icon-mini" onClick={() => setShowMedia(false)}><X size={13} /></button>
            </div>
            <div style={{ display: "flex", gap: 8 }}>
              <input
                className="input"
                placeholder="Paste YouTube, Facebook Reel, TikTok, Instagram, or X URL..."
                value={mediaUrl}
                onChange={(e) => setMediaUrl(e.target.value)}
              />
              <button className="btn btn-primary" onClick={handleProbeMedia} disabled={mediaProbing}>
                {mediaProbing ? "Probing..." : "Probe"}
              </button>
            </div>
            {mediaProbe && (
              <div style={{ display: "flex", flexDirection: "column", gap: 8 }}>
                <div style={{ fontWeight: 700, fontSize: 13 }}>{mediaProbe.title}</div>
                <div style={{ fontSize: 11.5, color: "var(--text-secondary)" }}>
                  {mediaProbe.uploader} {mediaProbe.duration ? `• ${mediaProbe.duration}` : ""}
                </div>
                {mediaProbe.formats.map((f) => (
                  <button key={f.format_id} className="btn" style={{ justifyContent: "space-between" }} onClick={() => handleStartMedia(f.format_id)}>
                    <span>{f.label}</span>
                    <span className="ver-pill">{f.ext.toUpperCase()}</span>
                  </button>
                ))}
              </div>
            )}
          </div>
        </div>
      )}

      {/* Settings Modal */}
      {showSettings && settings && (
        <div className="modal-backdrop" onClick={() => setShowSettings(false)}>
          <div className="modal" onClick={(e) => e.stopPropagation()}>
            <div style={{ display: "flex", justifyContent: "space-between", alignItems: "center" }}>
              <span style={{ fontWeight: 700, fontSize: 15 }}>FalconDM v3.0 Preferences</span>
              <button className="icon-mini" onClick={() => setShowSettings(false)}><X size={13} /></button>
            </div>
            <label style={{ fontSize: 12 }}>
              Default Download Folder:
              <input
                className="input"
                style={{ marginTop: 4 }}
                value={settings.default_download_dir}
                onChange={(e) => setSettings({ ...settings, default_download_dir: e.target.value })}
              />
            </label>
            <label style={{ display: "flex", alignItems: "center", gap: 8, fontSize: 12.5 }}>
              <input
                type="checkbox"
                checked={settings.github_acceleration_enabled}
                onChange={(e) => setSettings({ ...settings, github_acceleration_enabled: e.target.checked })}
              />
              Enable GitHub & HuggingFace Edge Mirror Acceleration
            </label>
            <label style={{ display: "flex", alignItems: "center", gap: 8, fontSize: 12.5 }}>
              <input
                type="checkbox"
                checked={settings.auto_speed_optimizer}
                onChange={(e) => setSettings({ ...settings, auto_speed_optimizer: e.target.checked })}
              />
              Auto-Speed Optimizer (Dynamic 8–32 Connections)
            </label>
            <label style={{ display: "flex", alignItems: "center", gap: 8, fontSize: 12.5 }}>
              <input
                type="checkbox"
                checked={settings.auto_check_updates}
                onChange={(e) => setSettings({ ...settings, auto_check_updates: e.target.checked })}
              />
              Automatically Check for Updates on Startup
            </label>
            <div style={{ display: "flex", justifyContent: "flex-end", gap: 8 }}>
              <button className="btn" onClick={() => setShowSettings(false)}>Cancel</button>
              <button
                className="btn btn-primary"
                onClick={async () => {
                  await invoke("save_settings", { settings });
                  setShowSettings(false);
                }}
              >
                Save Preferences
              </button>
            </div>
          </div>
        </div>
      )}

      {/* Auto-Update Modal */}
      {updateInfo && (
        <div className="modal-backdrop" onClick={() => setUpdateInfo(null)}>
          <div className="modal" onClick={(e) => e.stopPropagation()}>
            <div style={{ display: "flex", justifyContent: "space-between", alignItems: "center" }}>
              <span style={{ fontWeight: 700, fontSize: 15 }}>
                {updateInfo.has_update ? `Update Available: v${updateInfo.latest_version}` : "FalconDM is Up to Date"}
              </span>
              <button className="icon-mini" onClick={() => setUpdateInfo(null)}><X size={13} /></button>
            </div>
            <div style={{ fontSize: 12.5, color: "var(--text-secondary)", maxHeight: 160, overflowY: "auto", whiteSpace: "pre-wrap" }}>
              {updateInfo.error
                ? `Could not check updates: ${updateInfo.error}`
                : updateInfo.has_update
                  ? updateInfo.release_notes
                  : `You are running FalconDM v${updateInfo.current_version}.`}
            </div>
            <div style={{ display: "flex", justifyContent: "flex-end", gap: 8 }}>
              {updateInfo.has_update && updateInfo.installer_url && (
                <button
                  className="btn btn-primary"
                  onClick={() => invoke("install_update", { installerUrl: updateInfo.installer_url, installerName: updateInfo.installer_name })}
                >
                  Update & Restart
                </button>
              )}
              <button className="btn" onClick={() => setUpdateInfo(null)}>Close</button>
            </div>
          </div>
        </div>
      )}
    </div>
  );
}
