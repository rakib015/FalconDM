import { useEffect, useMemo, useRef, useState } from "react";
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
  Wrench,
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

function isPageTitleSimilarToFilename(pageTitle: string, filename: string): boolean {
  const stem = filename.trim().replace(/\.[a-z0-9]{1,8}$/i, "");
  const normTitle = pageTitle.toLowerCase().replace(/[^\p{L}\p{N}]+/gu, "");
  const normFile = stem.toLowerCase().replace(/[^\p{L}\p{N}]+/gu, "");
  if (!normTitle || !normFile) return false;
  if (normTitle.includes(normFile) || normFile.includes(normTitle)) return true;
  if (normTitle.length >= 24 && normFile.length >= 24) {
    return normTitle.slice(0, 24) === normFile.slice(0, 24);
  }
  return false;
}

function isMediaEngineError(msg?: string): boolean {
  return /media engine|yt-dlp|ffmpeg|antivirus/i.test(msg || "");
}

export default function App() {
  const isPopupMode = useMemo(
    () => new URLSearchParams(window.location.search).get("mode") === "popup",
    []
  );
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
  const [expectedHash, setExpectedHash] = useState("");
  const [convertStatus, setConvertStatus] = useState("");
  const [editingUrl, setEditingUrl] = useState(false);
  const [draftUrl, setDraftUrl] = useState("");
  const [quickUrl, setQuickUrl] = useState("");
  const [speedHistory, setSpeedHistory] = useState<number[]>(() => Array(24).fill(0));
  const [confirmDeleteFile, setConfirmDeleteFile] = useState(false);
  const [copiedCurl, setCopiedCurl] = useState(false);
  const [repairingEngine, setRepairingEngine] = useState(false);
  const [repairStatus, setRepairStatus] = useState<{ ok: boolean; text: string } | null>(null);
  const searchInputRef = useRef<HTMLInputElement | null>(null);

  useEffect(() => {
    setExpectedHash("");
    setConvertStatus("");
    setEditingUrl(false);
    setDraftUrl("");
    setConfirmDeleteFile(false);
    setCopiedCurl(false);
  }, [selectedId]);

  useEffect(() => {
    if (isPopupMode) return;
    const onKeyDown = (e: KeyboardEvent) => {
      const tag = (e.target as HTMLElement | null)?.tagName;
      const inField = tag === "INPUT" || tag === "TEXTAREA" || tag === "SELECT";
      if (e.key === "Escape") {
        setShowAdd(false);
        setShowMedia(false);
        setShowSettings(false);
        setUpdateInfo(null);
        setEditingUrl(false);
        setConfirmDeleteFile(false);
        return;
      }
      if ((e.ctrlKey || e.metaKey) && e.key.toLowerCase() === "n") {
        e.preventDefault();
        setShowAdd(true);
        return;
      }
      if ((e.ctrlKey || e.metaKey) && e.key.toLowerCase() === "f") {
        e.preventDefault();
        searchInputRef.current?.focus();
        return;
      }
      if (!inField && e.key === "Delete" && selectedId) {
        invoke("remove_task", { taskId: selectedId, deleteFile: false }).catch(() => {});
      }
    };
    window.addEventListener("keydown", onKeyDown);
    return () => window.removeEventListener("keydown", onKeyDown);
  }, [isPopupMode, selectedId]);

  const [confirmPrompt, setConfirmPrompt] = useState<{
    url: string;
    filename: string;
    saveDir: string;
    pageTitle?: string;
    formatId: string;
    connections: number;
    isMedia: boolean;
    probing: boolean;
    probe: MediaProbeResult | null;
    headers?: Record<string, string>;
  } | null>(null);
  const [activePopupTaskId, setActivePopupTaskId] = useState<string | null>(null);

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

    const guessFilenameFromUrl = (rawUrl: string): string => {
      try {
        const u = new URL(rawUrl);
        const rcd = u.searchParams.get("response-content-disposition") || u.searchParams.get("content-disposition") || "";
        const m = rcd.match(/filename\*?=(?:UTF-8'')?["']?([^"';]+)["']?/i);
        if (m && m[1]) return decodeURIComponent(m[1].trim());
        const fn = u.searchParams.get("filename") || u.searchParams.get("file");
        if (fn && fn.trim()) return fn.trim();
        const seg = u.pathname.split("/").pop() || "";
        const ext = seg.includes(".") ? seg.split(".").pop() || "" : "";
        if (ext.length >= 2 && ext.length <= 8 && /^[a-z0-9]+$/i.test(ext) && seg.length <= 160) {
          return decodeURIComponent(seg);
        }
      } catch {
        // ignore
      }
      return "";
    };

    const openIncomingPrompt = (p: {
      url: string;
      filename?: string;
      format_id?: string;
      is_media?: boolean;
      page_title?: string;
      suggested_dir?: string;
      headers?: Record<string, string>;
    }) => {
      const isMedia = Boolean(p.is_media);
      const defaultFmt =
        p.format_id && p.format_id.trim()
          ? p.format_id
          : isMedia
            ? "bestvideo[ext=mp4]+bestaudio[ext=m4a]/bestvideo+bestaudio/best[ext=mp4]/best"
            : "";
      const guessed = guessFilenameFromUrl(p.url);
      const rawFn = (p.filename || "").trim();
      const hasExt = /\.[a-z0-9]{2,8}$/i.test(rawFn);
      const initialName = rawFn && (hasExt || !guessed) ? rawFn : guessed || rawFn;
      const initialSaveDir =
        (p.suggested_dir && p.suggested_dir.trim()) || settings?.default_download_dir || "";

      setConfirmPrompt({
        url: p.url,
        filename: initialName,
        saveDir: initialSaveDir,
        pageTitle: p.page_title?.trim() || undefined,
        formatId: defaultFmt,
        connections: settings?.default_threads || 16,
        isMedia,
        probing: isMedia,
        probe: null,
        headers: p.headers,
      });

      invoke<AppSettings>("get_settings")
        .then((currentSettings) => {
          setConfirmPrompt((prev) =>
            prev && prev.url === p.url
              ? {
                  ...prev,
                  saveDir: prev.saveDir || currentSettings.default_download_dir,
                  connections: currentSettings.default_threads || prev.connections,
                }
              : prev
          );
        })
        .catch(() => {});

      if (isMedia) {
        invoke<MediaProbeResult>("probe_media", { url: p.url })
          .then((res) => {
            setConfirmPrompt((prev) => {
              if (!prev || prev.url !== p.url) return prev;
              const nextFilename =
                res.title && res.title !== "Video / Media Stream"
                  ? `${res.title}.mp4`
                  : prev.filename;
              let nextSaveDir = prev.saveDir;
              let nextPageTitle = prev.pageTitle;
              if (nextPageTitle && isPageTitleSimilarToFilename(nextPageTitle, nextFilename)) {
                const stripped = prev.saveDir.replace(/[\\/][^\\/]+[\\/]?$/, "");
                if (stripped) nextSaveDir = stripped;
                nextPageTitle = undefined;
              }
              return {
                ...prev,
                probing: false,
                probe: res,
                filename: nextFilename,
                saveDir: nextSaveDir,
                pageTitle: nextPageTitle,
              };
            });
          })
          .catch(() => {
            setConfirmPrompt((prev) =>
              prev && prev.url === p.url ? { ...prev, probing: false } : prev
            );
          });
      }
    };

    const flushPendingPrompts = () => {
      invoke<Array<{ url: string; filename?: string; format_id?: string; is_media?: boolean; headers?: Record<string, string> }>>("take_pending_prompts")
        .then((list) => {
          if (list && list.length > 0) {
            openIncomingPrompt(list[list.length - 1]);
          }
        })
        .catch(() => {});
    };

    const syncTasks = () => {
      invoke<DownloadTask[]>("get_tasks").then(setTasks).catch(() => {});
    };
    const handleVisibilityOrFocus = () => {
      if (document.hidden) return;
      flushPendingPrompts();
      syncTasks();
    };

    flushPendingPrompts();
    window.addEventListener("focus", handleVisibilityOrFocus);
    document.addEventListener("visibilitychange", handleVisibilityOrFocus);

    const unlisten = listen<DownloadTask[]>("tasks-updated", (ev) => {
      setTasks(ev.payload);
    });
    const unlistenIncoming = listen<{ url: string; filename?: string; format_id?: string; is_media?: boolean; headers?: Record<string, string> }>(
      "incoming-download",
      (ev) => {
        invoke("take_pending_prompts").catch(() => {});
        openIncomingPrompt(ev.payload);
      }
    );

    return () => {
      window.removeEventListener("focus", handleVisibilityOrFocus);
      document.removeEventListener("visibilitychange", handleVisibilityOrFocus);
      unlisten.then((fn) => fn());
      unlistenIncoming.then((fn) => fn());
    };
  }, []);

  const hasActiveTasks = tasks.some((t) => t.status === "Downloading" || t.status === "Queued");
  useEffect(() => {
    if (!hasActiveTasks) return;
    const pollTimer = window.setInterval(() => {
      if (document.hidden) return;
      invoke<DownloadTask[]>("get_tasks").then(setTasks).catch(() => {});
    }, 1500);
    return () => window.clearInterval(pollTimer);
  }, [hasActiveTasks]);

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

  useEffect(() => {
    setSpeedHistory((prev) => [...prev.slice(-23), totalSpeed]);
  }, [totalSpeed]);

  const sparklinePoints = useMemo(() => {
    const maxVal = Math.max(...speedHistory, 1024 * 64);
    const w = 180;
    const h = 34;
    const pts = speedHistory.map((v, i) => {
      const x = (i / Math.max(1, speedHistory.length - 1)) * w;
      const y = h - Math.min(1, v / maxVal) * (h - 6) - 3;
      return `${x.toFixed(1)},${y.toFixed(1)}`;
    });
    return {
      line: pts.join(" "),
      area: `0,${h} ${pts.join(" ")} ${w},${h}`,
    };
  }, [speedHistory]);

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

  const handleRepairMediaEngine = async (taskId?: string | null) => {
    if (repairingEngine) return;
    setRepairingEngine(true);
    setRepairStatus(null);
    try {
      const msg = await invoke<string>("repair_media_engine", { taskId: taskId || null });
      setRepairStatus({ ok: true, text: msg });
      if (taskId) {
        await invoke("resume_task", { taskId }).catch(() => {});
      }
    } catch (e) {
      setRepairStatus({ ok: false, text: String(e) });
    } finally {
      setRepairingEngine(false);
    }
  };

  if (isPopupMode) {
    const pt = activePopupTaskId ? tasks.find((t) => t.task_id === activePopupTaskId) : null;
    return (
      <div className="app-shell" style={{ padding: 18, justifyContent: "space-between", gap: 12, borderRadius: 0, overflowY: "auto" }}>
        {confirmPrompt ? (
          <>
            <div className="popup-header" data-tauri-drag-region>
              <div className="popup-title-row" data-tauri-drag-region>
                <span className="popup-file-chip">
                  {(confirmPrompt.filename.split(".").pop() || (confirmPrompt.isMedia ? "MP4" : "FILE")).toUpperCase().slice(0, 5)}
                </span>
                <span style={{ fontWeight: 700, fontSize: 15 }}>Download Confirmation</span>
              </div>
              <button className="icon-mini" onClick={() => { setConfirmPrompt(null); invoke("window_close"); }}><X size={13} /></button>
            </div>

            <div className="popup-url-box" title={confirmPrompt.url}>{confirmPrompt.url}</div>

            <label style={{ fontSize: 12 }}>
              File Name:
              <input
                className="input"
                style={{ marginTop: 4 }}
                placeholder={confirmPrompt.probing ? "Fetching title..." : "Auto-detected filename"}
                value={confirmPrompt.filename}
                onChange={(e) => setConfirmPrompt({ ...confirmPrompt, filename: e.target.value })}
              />
            </label>

            <label style={{ fontSize: 12 }}>
              <div style={{ display: "flex", justifyContent: "space-between", alignItems: "center" }}>
                <span>Save To Folder:</span>
                {confirmPrompt.pageTitle && (
                  <span style={{ fontSize: 10.5, color: "var(--accent)", fontWeight: 600 }}>
                    Auto-named from page
                  </span>
                )}
              </div>
              <div style={{ display: "flex", gap: 8, marginTop: 4 }}>
                <input
                  className="input"
                  value={confirmPrompt.saveDir}
                  onChange={(e) => setConfirmPrompt({ ...confirmPrompt, saveDir: e.target.value })}
                />
                <button
                  className="btn"
                  onClick={async () => {
                    const picked = await invoke<string | null>("pick_folder", {
                      initialDir: confirmPrompt.saveDir || null,
                    }).catch(() => null);
                    if (picked) {
                      setConfirmPrompt({ ...confirmPrompt, saveDir: picked });
                    }
                  }}
                >
                  Browse...
                </button>
              </div>
            </label>

            {confirmPrompt.isMedia ? (
              <label style={{ fontSize: 12 }}>
                Quality / Format {confirmPrompt.probing ? "(Probing stream...)" : ""}:
                <select
                  className="input"
                  style={{ marginTop: 4 }}
                  value={confirmPrompt.formatId}
                  onChange={(e) => setConfirmPrompt({ ...confirmPrompt, formatId: e.target.value })}
                >
                  {(confirmPrompt.probe?.formats?.length
                    ? confirmPrompt.probe.formats
                    : [
                        { format_id: "bestvideo[ext=mp4]+bestaudio[ext=m4a]/bestvideo+bestaudio/best[ext=mp4]/best", label: "Best Available Quality (Auto MP4)", ext: "mp4" },
                        { format_id: "bestvideo[height<=1080]+bestaudio/best[height<=1080]", label: "1080p Full HD (MP4)", ext: "mp4" },
                        { format_id: "bestvideo[height<=720]+bestaudio/best[height<=720]", label: "720p HD (MP4)", ext: "mp4" },
                        { format_id: "bestaudio/best", label: "Audio Only (320kbps MP3)", ext: "mp3" },
                      ]
                  ).map((f) => (
                    <option key={f.format_id} value={f.format_id}>
                      {f.label} ({f.ext.toUpperCase()})
                    </option>
                  ))}
                </select>
              </label>
            ) : (
              <div style={{ fontSize: 12 }}>
                <span style={{ color: "var(--text-secondary)" }}>Connections:</span>
                <div className="seg-pills">
                  {[1, 4, 8, 16, 32].map((n) => (
                    <button
                      key={n}
                      type="button"
                      className={`seg-pill-btn ${confirmPrompt.connections === n ? "active" : ""}`}
                      onClick={() => setConfirmPrompt({ ...confirmPrompt, connections: n })}
                    >
                      {n} {n === 1 ? "Stream" : "Streams"}
                    </button>
                  ))}
                </div>
              </div>
            )}

            <div style={{ display: "flex", justifyContent: "flex-end", gap: 8, marginTop: 4 }}>
              <button className="btn" onClick={() => { setConfirmPrompt(null); invoke("window_close"); }}>Cancel</button>
              <button
                className="btn btn-primary"
                onClick={async () => {
                  const cp = confirmPrompt;
                  setConfirmPrompt(null);
                  const created = await invoke<DownloadTask>("add_download", {
                    url: cp.url,
                    filename: cp.filename.trim() || null,
                    saveDir: cp.saveDir.trim() || null,
                    connections: cp.connections,
                    formatId: cp.isMedia ? cp.formatId : null,
                    headers: cp.headers || null,
                  }).catch(() => null);
                  if (created?.task_id) {
                    setTasks((prev) => [created, ...prev.filter((t) => t.task_id !== created.task_id)]);
                    setSelectedId(created.task_id);
                    setActivePopupTaskId(created.task_id);
                  }
                }}
              >
                Start Download
              </button>
            </div>
          </>
        ) : pt ? (
          <>
            <div className="popup-header" data-tauri-drag-region>
              <div className="popup-title-row" data-tauri-drag-region>
                <span className="popup-file-chip">{(pt.filename.split(".").pop() || "FILE").toUpperCase().slice(0, 5)}</span>
                <span style={{ fontWeight: 700, fontSize: 15 }}>
                  {pt.status === "Completed" ? "Download Complete" : pt.status === "Error" ? "Download Failed" : "Downloading Transfer"}
                </span>
              </div>
              <button className="icon-mini" onClick={() => { setActivePopupTaskId(null); invoke("window_close"); }}><X size={13} /></button>
            </div>

            <div style={{ fontWeight: 600, fontSize: 13.5, wordBreak: "break-word" }}>{pt.filename}</div>
            <div style={{ fontSize: 11.5, color: "var(--text-secondary)", wordBreak: "break-all" }}>
              Save path: {pt.save_path}
            </div>

            <div className="popup-stats-grid">
              <div className="popup-stat">
                <span className="popup-stat-label">Progress</span>
                <span className="popup-stat-val">{pt.progress_pct.toFixed(1)}%</span>
              </div>
              <div className="popup-stat">
                <span className="popup-stat-label">Size</span>
                <span className="popup-stat-val">
                  {formatBytes(pt.downloaded_bytes)}
                  {pt.file_size > 0 ? ` / ${formatBytes(pt.file_size)}` : ""}
                </span>
              </div>
              <div className="popup-stat">
                <span className="popup-stat-label">Speed</span>
                <span className="popup-stat-val" style={{ color: pt.status === "Completed" ? "#10b981" : "var(--accent)" }}>
                  {pt.status === "Completed" ? "Done" : formatSpeed(pt.speed_bps)}
                </span>
              </div>
              <div className="popup-stat">
                <span className="popup-stat-label">ETA</span>
                <span className="popup-stat-val">
                  {pt.status === "Completed"
                    ? "Done"
                    : pt.status === "Error"
                      ? "--:--"
                      : pt.eta_seconds > 0
                        ? formatEta(pt.eta_seconds)
                        : "--:--"}
                </span>
              </div>
            </div>

            <div style={{ height: 8, borderRadius: 99, background: "rgba(148,163,184,0.20)", overflow: "hidden" }}>
              {pt.status !== "Completed" && pt.status !== "Error" && pt.file_size === 0 && pt.progress_pct === 0 ? (
                <div className="indeterminate-bar" />
              ) : (
                <div
                  style={{
                    width: `${Math.min(100, Math.max(0, pt.progress_pct))}%`,
                    height: "100%",
                    background: pt.status === "Completed"
                      ? "linear-gradient(90deg, #10b981, #34d399)"
                      : pt.status === "Error"
                        ? "#ef4444"
                        : "linear-gradient(90deg, #2563eb, #38bdf8)",
                    transition: "width 0.2s ease",
                  }}
                />
              )}
            </div>

            {pt.status === "Error" && (
              <div style={{ fontSize: 11.5, color: "#f87171" }}>
                {pt.error_message || "Download failed."}
              </div>
            )}

            <div style={{ display: "flex", justifyContent: "flex-end", gap: 8, marginTop: 4 }}>
              {pt.status === "Completed" ? (
                <>
                  <button className="btn btn-primary" onClick={() => invoke("open_file", { path: pt.save_path })}>
                    Open File
                  </button>
                  <button className="btn" onClick={() => invoke("open_folder", { path: pt.save_path })}>
                    Open Folder
                  </button>
                  <button className="btn" onClick={() => { setActivePopupTaskId(null); invoke("window_close"); }}>
                    Close
                  </button>
                </>
              ) : (
                <>
                  {pt.status === "Downloading" ? (
                    <button className="btn" onClick={() => invoke("pause_task", { taskId: pt.task_id })}>
                      Pause
                    </button>
                  ) : (
                    <>
                      <button className="btn btn-primary" onClick={() => invoke("resume_task", { taskId: pt.task_id })}>
                        {pt.status === "Error" ? "Retry" : "Resume"}
                      </button>
                      {pt.status === "Error" && isMediaEngineError(pt.error_message) && (
                        <button
                          className="btn"
                          disabled={repairingEngine}
                          onClick={() => handleRepairMediaEngine(pt.task_id)}
                        >
                          <Wrench size={12} /> {repairingEngine ? "Repairing..." : "Repair"}
                        </button>
                      )}
                    </>
                  )}
                  <button className="btn" onClick={() => invoke("open_folder", { path: pt.save_path })}>
                    Open Folder
                  </button>
                  <button className="btn" onClick={() => { setActivePopupTaskId(null); invoke("window_close"); }}>
                    Run in Background
                  </button>
                </>
              )}
            </div>
          </>
        ) : (
          <div style={{ margin: "auto", textAlign: "center", color: "var(--text-secondary)", fontSize: 13 }}>
            Waiting for download details...
          </div>
        )}
      </div>
    );
  }

  return (
    <div
      className="app-shell"
      onDragOver={(e) => {
        e.preventDefault();
      }}
      onDrop={async (e) => {
        e.preventDefault();
        const text = e.dataTransfer.getData("text/uri-list") || e.dataTransfer.getData("text/plain");
        if (text && text.trim()) {
          setAddInput(text.trim());
          setShowAdd(true);
          return;
        }
        if (e.dataTransfer.files && e.dataTransfer.files.length > 0) {
          const f = e.dataTransfer.files[0];
          if (f.name.toLowerCase().endsWith(".txt")) {
            const content = await f.text();
            if (content.trim()) {
              setAddInput(content.trim());
              setShowAdd(true);
            }
          }
        }
      }}
    >
      {/* Custom Windows 11 Mica Titlebar */}
      <div className="titlebar" data-tauri-drag-region>
        <div className="brand" data-tauri-drag-region>
          <img src="/icon.png" alt="FalconDM" style={{ width: 24, height: 24, borderRadius: 6 }} />
          <span>FalconDM</span>
          <span className="ver-pill">v3.0.6 Spatial Glass</span>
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

          <div style={{ display: "flex", gap: 4, marginTop: 8 }}>
            <button
              className="btn"
              style={{ flex: 1, padding: "5px 4px", fontSize: 10.5, justifyContent: "center" }}
              onClick={() => invoke("resume_all")}
              title="Resume all paused/queued downloads"
            >
              <Play size={11} /> Resume
            </button>
            <button
              className="btn"
              style={{ flex: 1, padding: "5px 4px", fontSize: 10.5, justifyContent: "center" }}
              onClick={() => invoke("pause_all")}
              title="Pause all active downloads"
            >
              <Pause size={11} /> Pause
            </button>
            <button
              className="btn"
              style={{ flex: 1, padding: "5px 4px", fontSize: 10.5, justifyContent: "center" }}
              onClick={() => invoke("clear_completed")}
              title="Remove completed items from list"
            >
              Clear
            </button>
          </div>
          {counts.Error > 0 && (
            <div style={{ display: "flex", gap: 4, marginTop: 4 }}>
              <button
                className="btn"
                style={{ flex: 1, padding: "5px 4px", fontSize: 10.5, justifyContent: "center", color: "#f59e0b" }}
                onClick={() => {
                  tasks.filter((t) => t.status === "Error").forEach((t) => {
                    invoke("resume_task", { taskId: t.task_id }).catch(() => {});
                  });
                }}
                title="Retry all failed downloads"
              >
                <RefreshCw size={11} /> Retry Failed
              </button>
              <button
                className="btn"
                style={{ flex: 1, padding: "5px 4px", fontSize: 10.5, justifyContent: "center", color: "#ef4444" }}
                onClick={() => invoke("clear_failed")}
                title="Clear all failed items"
              >
                Clear Failed
              </button>
            </div>
          )}

          <div className="sidebar-speed-card">
            <div style={{ display: "flex", justifyContent: "space-between", fontSize: 10, fontWeight: 700, color: "#10b981" }}>
              <span>● LIVE THROUGHPUT</span>
              <span>{counts.Downloading} Active</span>
            </div>
            <div style={{ fontSize: 20, fontWeight: 800, color: "var(--accent)" }}>{formatSpeed(totalSpeed)}</div>
            <div style={{ fontSize: 10.5, color: "var(--text-secondary)" }}>
              {settings && settings.speed_limit_kbps > 0
                ? `Speed Cap: ${formatSpeed(settings.speed_limit_kbps * 1024)}`
                : "Rust Zero-Copy Engine"}
            </div>
            {settings && (
              <div
                onClick={() => setShowSettings(true)}
                title="Click to configure automation & limits"
                style={{ display: "flex", flexWrap: "wrap", gap: 4, marginTop: 6, cursor: "pointer" }}
              >
                {settings.clipboard_monitor && <span className="ver-pill">Clipboard</span>}
                {settings.schedule_enabled && <span className="ver-pill">Scheduled</span>}
                {settings.auto_extract_archives && <span className="ver-pill">Auto-Unzip</span>}
                {settings.post_download_action !== "none" && settings.post_download_action && (
                  <span className="ver-pill" style={{ color: "#f59e0b" }}>After: {settings.post_download_action}</span>
                )}
              </div>
            )}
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
                ref={searchInputRef}
                placeholder="Search downloads or URL (Ctrl+F)..."
                value={search}
                onChange={(e) => setSearch(e.target.value)}
              />
            </div>
          </div>

          {/* Antigravity Spatial Telemetry Ribbon */}
          <div className="spatial-ribbon">
            <div className="spatial-card">
              <div className="spatial-label">
                <span>Live Velocity</span>
                <span style={{ color: totalSpeed > 0 ? "#10b981" : "var(--text-secondary)" }}>
                  {counts.Downloading} Active
                </span>
              </div>
              <div style={{ display: "flex", alignItems: "flex-end", justifyContent: "space-between", gap: 8 }}>
                <div>
                  <div style={{ fontSize: 18, fontWeight: 800, color: "var(--accent)", lineHeight: 1.1 }}>
                    {formatSpeed(totalSpeed)}
                  </div>
                  <div style={{ fontSize: 10, color: "var(--text-secondary)", marginTop: 2 }}>
                    {settings && settings.speed_limit_kbps > 0
                      ? `Cap ${formatSpeed(settings.speed_limit_kbps * 1024)}`
                      : "Max Turbo • Auto 32x"}
                  </div>
                </div>
                <svg viewBox="0 0 180 34" width="110" height="30" style={{ overflow: "visible" }}>
                  <defs>
                    <linearGradient id="sparkFill" x1="0" y1="0" x2="0" y2="1">
                      <stop offset="0%" stopColor="#38bdf8" stopOpacity="0.45" />
                      <stop offset="100%" stopColor="#38bdf8" stopOpacity="0.0" />
                    </linearGradient>
                  </defs>
                  <polygon points={sparklinePoints.area} fill="url(#sparkFill)" />
                  <polyline
                    fill="none"
                    stroke="#38bdf8"
                    strokeWidth="2"
                    strokeLinecap="round"
                    strokeLinejoin="round"
                    points={sparklinePoints.line}
                  />
                </svg>
              </div>
            </div>

            <div className="spatial-card">
              <div className="spatial-label">
                <span>Queue Pulse</span>
                <span>Aria2 :6800</span>
              </div>
              <div style={{ display: "flex", justifyContent: "space-between", alignItems: "center", marginTop: 2 }}>
                <div style={{ fontSize: 12, fontWeight: 700 }}>
                  <span style={{ color: "#10b981" }}>{counts.Completed}</span>
                  <span style={{ color: "var(--text-secondary)", fontWeight: 500 }}> Done</span>
                </div>
                <div style={{ fontSize: 12, fontWeight: 700 }}>
                  <span style={{ color: "#f59e0b" }}>{counts.Paused}</span>
                  <span style={{ color: "var(--text-secondary)", fontWeight: 500 }}> Paused</span>
                </div>
                <div style={{ fontSize: 12, fontWeight: 700 }}>
                  <span style={{ color: "#ef4444" }}>{counts.Error}</span>
                  <span style={{ color: "var(--text-secondary)", fontWeight: 500 }}> Failed</span>
                </div>
              </div>
              <div style={{ fontSize: 10, color: "var(--text-secondary)" }}>
                Self-healing yt-dlp + FFmpeg ready
              </div>
            </div>

            <div className="spatial-card">
              <div className="spatial-label">
                <span>Instant Drop & Grab</span>
                <span>Drag & Drop OK</span>
              </div>
              <form
                style={{ display: "flex", gap: 6 }}
                onSubmit={async (e) => {
                  e.preventDefault();
                  const u = quickUrl.trim();
                  if (!u) return;
                  await invoke("add_download", {
                    rawUrl: u,
                    connections: settings?.default_threads || 16,
                  }).catch(() => {});
                  setQuickUrl("");
                }}
              >
                <input
                  className="input"
                  style={{ padding: "5px 10px", fontSize: 11.5, borderRadius: 999 }}
                  placeholder="Paste URL & press Enter..."
                  value={quickUrl}
                  onChange={(e) => setQuickUrl(e.target.value)}
                />
                <button type="submit" className="btn btn-primary" style={{ padding: "5px 11px", fontSize: 11 }}>
                  <Zap size={11} /> Go
                </button>
              </form>
            </div>
          </div>

          {/* Download Cards */}
          <div className="download-list">
            {filteredTasks.length === 0 ? (
              <div style={{ margin: "auto", textAlign: "center", color: "var(--text-secondary)", padding: 36 }}>
                <div className="hero-orb">
                  <Zap size={28} color="#38bdf8" />
                </div>
                <div style={{ fontSize: 16, fontWeight: 800, color: "var(--text-primary)", marginBottom: 6 }}>
                  Weightless Turbo Transfers
                </div>
                <div style={{ fontSize: 12.5, marginBottom: 14, maxWidth: 380, marginInline: "auto" }}>
                  Drop a link or batch <code>.txt</code> anywhere, copy a URL for clipboard capture, or use your browser extension.
                </div>
                <button className="btn btn-primary" onClick={() => setShowAdd(true)}>
                  + Add URL or Batch Links
                </button>
              </div>
            ) : (
              filteredTasks.map((task, idx) => {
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
                    style={{ ["--i" as string]: Math.min(idx, 12) }}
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
                          task.error_message && (task.error_message.startsWith("Retrying") || task.error_message.startsWith("Installing")) ? (
                            <span style={{ color: "#f59e0b", fontWeight: 600 }}>{task.error_message}</span>
                          ) : task.progress_pct === 0 && task.downloaded_bytes === 0 && task.file_size === 0 ? (
                            <span style={{ color: "var(--accent)", fontWeight: 600 }}>Connecting...</span>
                          ) : (
                            <>
                              <span style={{ color: "#10b981", fontWeight: 700 }}>{formatSpeed(task.speed_bps)}</span>
                              <span>
                                {task.file_size > 0
                                  ? `${formatBytes(task.downloaded_bytes)} / ${formatBytes(task.file_size)} (${task.progress_pct.toFixed(0)}%)`
                                  : formatBytes(task.downloaded_bytes)}
                              </span>
                              <span>ETA {formatEta(task.eta_seconds)}</span>
                            </>
                          )
                        )}
                        {task.status === "Queued" && (
                          <span style={{ color: "var(--accent)", fontWeight: 600 }}>⏳ Queued</span>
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
                        {task.status === "Downloading" && task.file_size === 0 && task.progress_pct === 0 ? (
                          <div className="seg" style={{ flex: 1 }}>
                            <div className="indeterminate-bar" />
                          </div>
                        ) : (
                          segs.slice(0, 16).map((s, idx) => {
                            const tot = s.end >= s.start ? s.end - s.start + 1 : 1;
                            const pct = s.status === "completed" ? 100 : Math.min(100, ((s.current - s.start) / tot) * 100);
                            return (
                              <div className="seg" key={idx}>
                                <div className={`seg-fill ${s.status === "completed" ? "done" : ""}`} style={{ width: `${pct}%` }} />
                              </div>
                            );
                          })
                        )}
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
              <div style={{ fontSize: 11, color: "var(--accent)", wordBreak: "break-all", maxHeight: 72, overflowY: "auto", background: "var(--pill-bg)", padding: "6px 8px", borderRadius: 8, userSelect: "text" }}>
                {selectedTask.url}
              </div>
              {selectedTask.status === "Error" && selectedTask.error_message && (
                <div style={{ fontSize: 11, color: "#f87171", wordBreak: "break-word" }}>
                  {selectedTask.error_message}
                </div>
              )}
            </div>

            {selectedTask.status === "Error" && (
              <div style={{ display: "flex", gap: 6 }}>
                <button
                  className="btn btn-primary"
                  style={{ flex: 1, justifyContent: "center" }}
                  onClick={() => invoke("resume_task", { taskId: selectedTask.task_id }).catch(() => {})}
                >
                  <RefreshCw size={12} /> Retry
                </button>
                {isMediaEngineError(selectedTask.error_message) && (
                  <button
                    className="btn"
                    style={{ flex: 1, justifyContent: "center" }}
                    disabled={repairingEngine}
                    onClick={() => handleRepairMediaEngine(selectedTask.task_id)}
                  >
                    <Wrench size={12} /> {repairingEngine ? "Repairing..." : "Repair"}
                  </button>
                )}
              </div>
            )}

            <div style={{ display: "flex", gap: 6 }}>
              <button className="btn" style={{ flex: 1, justifyContent: "center" }} onClick={() => navigator.clipboard.writeText(selectedTask.url)}>
                <Copy size={12} /> Copy URL
              </button>
              <button className="btn" style={{ flex: 1, justifyContent: "center" }} onClick={() => invoke("open_folder", { path: selectedTask.save_path })}>
                <FolderOpen size={12} /> Folder
              </button>
            </div>
            <div style={{ display: "flex", gap: 6 }}>
              <button
                className="btn"
                style={{ flex: 1, justifyContent: "center" }}
                onClick={() => {
                  const safeUrl = selectedTask.url.replace(/"/g, '\\"');
                  const safeFile = selectedTask.filename.replace(/"/g, '\\"');
                  navigator.clipboard.writeText(`curl -L "${safeUrl}" -o "${safeFile}"`);
                  setCopiedCurl(true);
                  window.setTimeout(() => setCopiedCurl(false), 1800);
                }}
              >
                <Copy size={12} /> {copiedCurl ? "✓ Copied" : "Copy cURL"}
              </button>
              {confirmDeleteFile ? (
                <button
                  className="btn"
                  style={{ flex: 1, justifyContent: "center", color: "#fff", background: "#ef4444", borderColor: "#ef4444" }}
                  onClick={() => {
                    const tid = selectedTask.task_id;
                    setConfirmDeleteFile(false);
                    setSelectedId(null);
                    invoke("remove_task", { taskId: tid, deleteFile: true }).catch(() => {});
                  }}
                >
                  <Trash2 size={12} /> Confirm?
                </button>
              ) : (
                <button
                  className="btn"
                  style={{ flex: 1, justifyContent: "center", color: "#ef4444" }}
                  onClick={() => setConfirmDeleteFile(true)}
                >
                  <Trash2 size={12} /> Delete + File
                </button>
              )}
            </div>
            {editingUrl ? (
              <div style={{ display: "flex", flexDirection: "column", gap: 6 }}>
                <input
                  className="input"
                  style={{ fontSize: 11.5 }}
                  placeholder="Paste fresh http:// or https:// URL..."
                  value={draftUrl}
                  onChange={(e) => setDraftUrl(e.target.value)}
                />
                <div style={{ display: "flex", gap: 6 }}>
                  <button
                    className="btn btn-primary"
                    style={{ flex: 1, justifyContent: "center" }}
                    onClick={async () => {
                      if (draftUrl.trim() && draftUrl.trim() !== selectedTask.url) {
                        await invoke("update_task_url", { taskId: selectedTask.task_id, newUrl: draftUrl.trim() });
                      }
                      setEditingUrl(false);
                    }}
                  >
                    Save URL
                  </button>
                  <button className="btn" onClick={() => setEditingUrl(false)}>Cancel</button>
                </div>
              </div>
            ) : (
              <button
                className="btn"
                style={{ width: "100%", justifyContent: "center" }}
                onClick={() => {
                  setDraftUrl(selectedTask.url);
                  setEditingUrl(true);
                }}
              >
                <RefreshCw size={12} /> Replace Expired URL
              </button>
            )}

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
                <input
                  className="input"
                  style={{ marginTop: 4, fontSize: 11, padding: "5px 8px" }}
                  placeholder="Paste expected MD5 or SHA-256 to compare..."
                  value={expectedHash}
                  onChange={(e) => setExpectedHash(e.target.value)}
                />
                {expectedHash.trim() && (selectedTask.sha256 || selectedTask.md5) && (() => {
                  const exp = expectedHash.trim().toLowerCase();
                  const matched =
                    exp === selectedTask.sha256?.toLowerCase() ||
                    exp === selectedTask.md5?.toLowerCase();
                  return (
                    <div style={{ fontSize: 11, fontWeight: 700, color: matched ? "#10b981" : "#ef4444" }}>
                      {matched ? "✓ Checksum Match Verified" : "✗ Checksum Mismatch"}
                    </div>
                  );
                })()}
              </div>
            )}
            {selectedTask.status === "Completed" && (selectedTask.category === "Video" || selectedTask.category === "Music") && (
              <div className="dl-card" style={{ cursor: "default" }}>
                <span style={{ fontSize: 11.5, fontWeight: 700 }}>Convert Media (FFmpeg)</span>
                <div className="seg-pills" style={{ marginTop: 2 }}>
                  {["mp4", "mkv", "mp3", "wav", "gif"].map((fmt) => (
                    <button
                      key={fmt}
                      type="button"
                      className="seg-pill-btn"
                      onClick={async () => {
                        setConvertStatus(`Converting to .${fmt}...`);
                        try {
                          const out = await invoke<string>("convert_media", {
                            taskId: selectedTask.task_id,
                            targetExt: fmt,
                          });
                          setConvertStatus(`✓ Saved: ${out.split(/[\\/]/).pop()}`);
                        } catch (err) {
                          setConvertStatus(`✗ ${String(err)}`);
                        }
                      }}
                    >
                      {fmt.toUpperCase()}
                    </button>
                  ))}
                </div>
                {convertStatus && (
                  <div style={{ fontSize: 10.5, color: convertStatus.startsWith("✓") ? "#10b981" : "var(--text-secondary)" }}>
                    {convertStatus}
                  </div>
                )}
              </div>
            )}
          </aside>
        )}
      </div>

      {/* Floating Mini-Widget */}
      {counts.Downloading > 0 && (
        <div className="mini-widget" style={{ right: selectedTask ? 328 : 18 }}>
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

      {/* IDM-Style Download Confirmation Pop-Up */}
      {confirmPrompt && (
        <div className="modal-backdrop" onClick={() => setConfirmPrompt(null)}>
          <div className="modal" onClick={(e) => e.stopPropagation()}>
            <div className="popup-header">
              <div className="popup-title-row">
                <span className="popup-file-chip">
                  {(confirmPrompt.filename.split(".").pop() || (confirmPrompt.isMedia ? "MP4" : "FILE")).toUpperCase().slice(0, 5)}
                </span>
                <span style={{ fontWeight: 700, fontSize: 15 }}>Download Confirmation</span>
              </div>
              <button className="icon-mini" onClick={() => setConfirmPrompt(null)}><X size={13} /></button>
            </div>

            <div className="popup-url-box" title={confirmPrompt.url}>{confirmPrompt.url}</div>

            <label style={{ fontSize: 12 }}>
              File Name:
              <input
                className="input"
                style={{ marginTop: 4 }}
                placeholder={confirmPrompt.probing ? "Fetching title..." : "Auto-detected filename"}
                value={confirmPrompt.filename}
                onChange={(e) => setConfirmPrompt({ ...confirmPrompt, filename: e.target.value })}
              />
            </label>

            <label style={{ fontSize: 12 }}>
              <div style={{ display: "flex", justifyContent: "space-between", alignItems: "center" }}>
                <span>Save To Folder:</span>
                {confirmPrompt.pageTitle && (
                  <span style={{ fontSize: 10.5, color: "var(--accent)", fontWeight: 600 }}>
                    Auto-named from page
                  </span>
                )}
              </div>
              <div style={{ display: "flex", gap: 8, marginTop: 4 }}>
                <input
                  className="input"
                  value={confirmPrompt.saveDir}
                  onChange={(e) => setConfirmPrompt({ ...confirmPrompt, saveDir: e.target.value })}
                />
                <button
                  className="btn"
                  onClick={async () => {
                    const picked = await invoke<string | null>("pick_folder", {
                      initialDir: confirmPrompt.saveDir || null,
                    }).catch(() => null);
                    if (picked) {
                      setConfirmPrompt({ ...confirmPrompt, saveDir: picked });
                    }
                  }}
                >
                  Browse...
                </button>
              </div>
            </label>

            {confirmPrompt.isMedia ? (
              <label style={{ fontSize: 12 }}>
                Quality / Format {confirmPrompt.probing ? "(Probing stream...)" : ""}:
                <select
                  className="input"
                  style={{ marginTop: 4 }}
                  value={confirmPrompt.formatId}
                  onChange={(e) => setConfirmPrompt({ ...confirmPrompt, formatId: e.target.value })}
                >
                  {(confirmPrompt.probe?.formats?.length
                    ? confirmPrompt.probe.formats
                    : [
                        { format_id: "bestvideo[ext=mp4]+bestaudio[ext=m4a]/bestvideo+bestaudio/best[ext=mp4]/best", label: "Best Available Quality (Auto MP4)", ext: "mp4" },
                        { format_id: "bestvideo[height<=1080]+bestaudio/best[height<=1080]", label: "1080p Full HD (MP4)", ext: "mp4" },
                        { format_id: "bestvideo[height<=720]+bestaudio/best[height<=720]", label: "720p HD (MP4)", ext: "mp4" },
                        { format_id: "bestaudio/best", label: "Audio Only (320kbps MP3)", ext: "mp3" },
                      ]
                  ).map((f) => (
                    <option key={f.format_id} value={f.format_id}>
                      {f.label} ({f.ext.toUpperCase()})
                    </option>
                  ))}
                </select>
              </label>
            ) : (
              <div style={{ fontSize: 12 }}>
                <span style={{ color: "var(--text-secondary)" }}>Connections:</span>
                <div className="seg-pills">
                  {[1, 4, 8, 16, 32].map((n) => (
                    <button
                      key={n}
                      type="button"
                      className={`seg-pill-btn ${confirmPrompt.connections === n ? "active" : ""}`}
                      onClick={() => setConfirmPrompt({ ...confirmPrompt, connections: n })}
                    >
                      {n} {n === 1 ? "Stream" : "Streams"}
                    </button>
                  ))}
                </div>
              </div>
            )}

            <div style={{ display: "flex", justifyContent: "flex-end", gap: 8, marginTop: 4 }}>
              <button className="btn" onClick={() => setConfirmPrompt(null)}>Cancel</button>
              <button
                className="btn btn-primary"
                onClick={async () => {
                  const cp = confirmPrompt;
                  setConfirmPrompt(null);
                  const created = await invoke<DownloadTask>("add_download", {
                    url: cp.url,
                    filename: cp.filename.trim() || null,
                    saveDir: cp.saveDir.trim() || null,
                    connections: cp.connections,
                    formatId: cp.isMedia ? cp.formatId : null,
                    headers: cp.headers || null,
                  }).catch(() => null);
                  if (created?.task_id) {
                    setTasks((prev) => [created, ...prev.filter((t) => t.task_id !== created.task_id)]);
                    setSelectedId(created.task_id);
                    setActivePopupTaskId(created.task_id);
                  }
                }}
              >
                Start Download
              </button>
            </div>
          </div>
        </div>
      )}

      {/* IDM-Style Live Download Progress & Completion Pop-Up */}
      {(() => {
        const pt = activePopupTaskId ? tasks.find((t) => t.task_id === activePopupTaskId) : null;
        if (!pt) return null;
        const isDone = pt.status === "Completed";
        const isErr = pt.status === "Error";
        const ext = (pt.filename.split(".").pop() || "FILE").toUpperCase().slice(0, 5);
        return (
          <div className="modal-backdrop" onClick={() => setActivePopupTaskId(null)}>
            <div className="modal" onClick={(e) => e.stopPropagation()}>
              <div className="popup-header">
                <div className="popup-title-row">
                  <span className="popup-file-chip">{ext}</span>
                  <span style={{ fontWeight: 700, fontSize: 15 }}>
                    {isDone ? "Download Complete" : isErr ? "Download Failed" : "Downloading Transfer"}
                  </span>
                </div>
                <button className="icon-mini" onClick={() => setActivePopupTaskId(null)}><X size={13} /></button>
              </div>

              <div style={{ fontWeight: 600, fontSize: 13.5, wordBreak: "break-word" }}>{pt.filename}</div>
              <div style={{ fontSize: 11.5, color: "var(--text-secondary)", wordBreak: "break-all" }}>
                Save path: {pt.save_path}
              </div>

              <div className="popup-stats-grid">
                <div className="popup-stat">
                  <span className="popup-stat-label">Progress</span>
                  <span className="popup-stat-val">{pt.progress_pct.toFixed(1)}%</span>
                </div>
                <div className="popup-stat">
                  <span className="popup-stat-label">Size</span>
                  <span className="popup-stat-val">
                    {formatBytes(pt.downloaded_bytes)}
                    {pt.file_size > 0 ? ` / ${formatBytes(pt.file_size)}` : ""}
                  </span>
                </div>
                <div className="popup-stat">
                  <span className="popup-stat-label">Speed</span>
                  <span className="popup-stat-val" style={{ color: isDone ? "#10b981" : "var(--accent)" }}>
                    {isDone ? "Done" : formatSpeed(pt.speed_bps)}
                  </span>
                </div>
                <div className="popup-stat">
                  <span className="popup-stat-label">ETA</span>
                  <span className="popup-stat-val">
                    {!isDone && !isErr && pt.eta_seconds > 0 ? formatEta(pt.eta_seconds) : `${pt.num_connections}x`}
                  </span>
                </div>
              </div>

              <div style={{ height: 8, borderRadius: 99, background: "rgba(148,163,184,0.20)", overflow: "hidden" }}>
                {!isDone && !isErr && pt.file_size === 0 && pt.progress_pct === 0 ? (
                  <div className="indeterminate-bar" />
                ) : (
                  <div
                    style={{
                      width: `${Math.min(100, Math.max(0, pt.progress_pct))}%`,
                      height: "100%",
                      background: isDone
                        ? "linear-gradient(90deg, #10b981, #34d399)"
                        : isErr
                          ? "#ef4444"
                          : "linear-gradient(90deg, #2563eb, #38bdf8)",
                      transition: "width 0.2s ease",
                    }}
                  />
                )}
              </div>

              {isErr && (
                <div style={{ fontSize: 11.5, color: "#f87171" }}>
                  {pt.error_message || "Download failed."}
                </div>
              )}

              <div style={{ display: "flex", justifyContent: "flex-end", gap: 8, marginTop: 4 }}>
                {isDone ? (
                  <>
                    <button className="btn btn-primary" onClick={() => invoke("open_file", { path: pt.save_path })}>
                      Open File
                    </button>
                    <button className="btn" onClick={() => invoke("open_folder", { path: pt.save_path })}>
                      Open Folder
                    </button>
                    <button className="btn" onClick={() => setActivePopupTaskId(null)}>
                      Close
                    </button>
                  </>
                ) : (
                  <>
                    {pt.status === "Downloading" ? (
                      <button className="btn" onClick={() => invoke("pause_task", { taskId: pt.task_id })}>
                        Pause
                      </button>
                    ) : (
                      <>
                        <button className="btn btn-primary" onClick={() => invoke("resume_task", { taskId: pt.task_id })}>
                          {isErr ? "Retry" : "Resume"}
                        </button>
                        {isErr && isMediaEngineError(pt.error_message) && (
                          <button
                            className="btn"
                            disabled={repairingEngine}
                            onClick={() => handleRepairMediaEngine(pt.task_id)}
                          >
                            <Wrench size={12} /> {repairingEngine ? "Repairing..." : "Repair"}
                          </button>
                        )}
                      </>
                    )}
                    <button className="btn" onClick={() => invoke("open_folder", { path: pt.save_path })}>
                      Open Folder
                    </button>
                    <button className="btn" onClick={() => setActivePopupTaskId(null)}>
                      Run in Background
                    </button>
                  </>
                )}
              </div>
            </div>
          </div>
        );
      })()}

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
            <div style={{ display: "flex", justifyContent: "space-between", alignItems: "center", gap: 12 }}>
              <div className="seg-pills" style={{ marginTop: 0, flex: 1 }}>
                {[4, 8, 16, 32].map((n) => (
                  <button
                    key={n}
                    type="button"
                    className={`seg-pill-btn ${addConnections === n ? "active" : ""}`}
                    onClick={() => setAddConnections(n)}
                  >
                    {n}x
                  </button>
                ))}
              </div>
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
              <span style={{ fontWeight: 700, fontSize: 15 }}>FalconDM v3.0.6 Preferences</span>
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
            <label style={{ display: "flex", alignItems: "center", gap: 8, fontSize: 12.5 }}>
              <input
                type="checkbox"
                checked={settings.auto_folder_by_page_title}
                onChange={(e) => setSettings({ ...settings, auto_folder_by_page_title: e.target.checked })}
              />
              Auto-organize downloads into page-title subfolder
            </label>
            <label style={{ display: "flex", alignItems: "center", gap: 8, fontSize: 12.5 }}>
              <input
                type="checkbox"
                checked={settings.auto_extract_archives}
                onChange={(e) => setSettings({ ...settings, auto_extract_archives: e.target.checked })}
              />
              Auto-extract completed .zip / .tar archives
            </label>
            <label style={{ display: "flex", alignItems: "center", gap: 8, fontSize: 12.5 }}>
              <input
                type="checkbox"
                checked={settings.clipboard_monitor}
                onChange={(e) => setSettings({ ...settings, clipboard_monitor: e.target.checked })}
              />
              Clipboard URL Monitor (auto-detect copied links)
            </label>
            <div style={{ fontSize: 12 }}>
              <div style={{ display: "flex", justifyContent: "space-between", alignItems: "center", marginBottom: 4 }}>
                <label style={{ display: "flex", alignItems: "center", gap: 8, fontSize: 12.5 }}>
                  <input
                    type="checkbox"
                    checked={settings.schedule_enabled}
                    onChange={(e) => setSettings({ ...settings, schedule_enabled: e.target.checked })}
                  />
                  Download Scheduler (Daily Active Window)
                </label>
              </div>
              {settings.schedule_enabled && (
                <div style={{ display: "flex", gap: 8, marginTop: 4 }}>
                  <input
                    type="time"
                    className="input"
                    value={settings.schedule_start_time}
                    onChange={(e) => setSettings({ ...settings, schedule_start_time: e.target.value })}
                  />
                  <span style={{ alignSelf: "center", color: "var(--text-secondary)" }}>to</span>
                  <input
                    type="time"
                    className="input"
                    value={settings.schedule_stop_time}
                    onChange={(e) => setSettings({ ...settings, schedule_stop_time: e.target.value })}
                  />
                </div>
              )}
            </div>
            <label style={{ fontSize: 12 }}>
              Custom Proxy URL (HTTP / SOCKS5, optional):
              <input
                className="input"
                style={{ marginTop: 4 }}
                placeholder="e.g. http://127.0.0.1:7890 or socks5://127.0.0.1:1080"
                value={settings.proxy_url || ""}
                onChange={(e) => setSettings({ ...settings, proxy_url: e.target.value })}
              />
            </label>
            <div style={{ fontSize: 12 }}>
              <div style={{ display: "flex", justifyContent: "space-between", marginBottom: 4 }}>
                <span>Max Concurrent Downloads:</span>
                <span style={{ color: "var(--accent)", fontWeight: 600 }}>
                  {settings.max_concurrent_tasks > 0 ? settings.max_concurrent_tasks : "Unlimited"}
                </span>
              </div>
              <div className="seg-pills">
                {[1, 2, 3, 5, 0].map((c) => (
                  <button
                    key={c}
                    type="button"
                    className={`seg-pill-btn ${settings.max_concurrent_tasks === c ? "active" : ""}`}
                    onClick={() => setSettings({ ...settings, max_concurrent_tasks: c })}
                  >
                    {c === 0 ? "Unlimited" : c}
                  </button>
                ))}
              </div>
            </div>
            <label style={{ fontSize: 12 }}>
              When All Downloads Finish:
              <select
                className="input"
                style={{ marginTop: 4 }}
                value={settings.post_download_action || "none"}
                onChange={(e) => setSettings({ ...settings, post_download_action: e.target.value })}
              >
                <option value="none">Do Nothing</option>
                <option value="shutdown">Shut Down PC (15s delay)</option>
                <option value="sleep">Sleep PC</option>
                <option value="hibernate">Hibernate PC</option>
              </select>
            </label>
            <div style={{ fontSize: 12 }}>
              <div style={{ display: "flex", justifyContent: "space-between", marginBottom: 4 }}>
                <span>Bandwidth Speed Limit (KB/s, 0 = Unlimited):</span>
                <span style={{ color: "var(--accent)", fontWeight: 600 }}>
                  {settings.speed_limit_kbps > 0 ? formatSpeed(settings.speed_limit_kbps * 1024) : "Unlimited"}
                </span>
              </div>
              <div className="seg-pills">
                {[
                  { label: "Unlimited", val: 0 },
                  { label: "500 KB/s", val: 500 },
                  { label: "2 MB/s", val: 2048 },
                  { label: "5 MB/s", val: 5120 },
                  { label: "10 MB/s", val: 10240 },
                ].map((opt) => (
                  <button
                    key={opt.val}
                    type="button"
                    className={`seg-pill-btn ${settings.speed_limit_kbps === opt.val ? "active" : ""}`}
                    onClick={() => setSettings({ ...settings, speed_limit_kbps: opt.val })}
                  >
                    {opt.label}
                  </button>
                ))}
              </div>
            </div>
            <div style={{ display: "flex", flexDirection: "column", gap: 6, padding: "8px 10px", borderRadius: 10, border: "1px solid var(--border)", background: "var(--pill-bg)" }}>
              <div style={{ display: "flex", justifyContent: "space-between", alignItems: "center", gap: 8 }}>
                <span style={{ fontSize: 12 }}>Media Engine (<code>yt-dlp</code> &amp; <code>FFmpeg</code>):</span>
                <button
                  type="button"
                  className="btn"
                  disabled={repairingEngine}
                  onClick={() => handleRepairMediaEngine(null)}
                >
                  <Wrench size={12} /> {repairingEngine ? "Repairing..." : "Repair media engine"}
                </button>
              </div>
              {repairStatus && (
                <div style={{ fontSize: 11, color: repairStatus.ok ? "#10b981" : "#f87171" }}>
                  {repairStatus.text}
                </div>
              )}
            </div>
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
