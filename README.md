<div align="center">
  <img src="assets/logo.png" alt="FalconDM Logo" width="148"/>
  <h1>FalconDM v3.3.0 — Spatial Glass</h1>
  <p><strong>Free, Open-Source Multi-Threaded Download Accelerator &amp; Universal Media Grabber</strong></p>
  <p>
    Built with native <strong>Rust (<code>tokio</code> + <code>reqwest</code>)</strong> and <strong>Tauri v2</strong> — combining a zero-copy 32-stream HTTP engine, an Antigravity Spatial Glass UI, Aria2 JSON-RPC (<code>:6800</code>), 1,000+ site media extraction, and zero-setup Windows portability.
  </p>

  <p>
    <a href="https://github.com/rakib015/FalconDM/releases/latest">
      <img src="https://img.shields.io/github/v/release/rakib015/FalconDM?color=2563eb&label=Release&style=for-the-badge" alt="Latest Release"/>
    </a>
    <a href="https://github.com/rakib015/FalconDM/releases">
      <img src="https://img.shields.io/github/downloads/rakib015/FalconDM/total?color=10b981&label=Downloads&style=for-the-badge" alt="Total Downloads"/>
    </a>
    <a href="https://github.com/rakib015/FalconDM/stargazers">
      <img src="https://img.shields.io/github/stars/rakib015/FalconDM?color=f59e0b&style=for-the-badge" alt="GitHub Stars"/>
    </a>
    <img src="https://img.shields.io/badge/Core-Rust%20%2B%20Tauri%20v2-ea580c?style=for-the-badge&logo=rust&logoColor=white" alt="Rust + Tauri v2"/>
    <img src="https://img.shields.io/badge/UI-Spatial%20Glass-0ea5e9?style=for-the-badge" alt="Spatial Glass"/>
    <img src="https://img.shields.io/badge/Aria2%20RPC-%3A6800-06b6d4?style=for-the-badge" alt="Aria2 JSON-RPC"/>
    <img src="https://img.shields.io/badge/Windows-10%20%2F%2011%20(x64)-0078D4?style=for-the-badge&logo=windows&logoColor=white" alt="Windows 10 / 11"/>
    <a href="https://github.com/rakib015">
      <img src="https://img.shields.io/badge/Author-MOTAVAI-8b5cf6?style=for-the-badge" alt="Author MOTAVAI"/>
    </a>
  </p>

  <p>
    <a href="#-installation">Installation</a> •
    <a href="#-quick-start">Quick Start</a> •
    <a href="#-why-falcondm">Why FalconDM</a> •
    <a href="#-features">Features</a> •
    <a href="#-power-tips--endpoints">Power Tips</a> •
    <a href="#-architecture">Architecture</a> •
    <a href="#-development">Development</a> •
    <a href="#-faq">FAQ</a> •
    <a href="#-author">Author</a>
  </p>
</div>

---

<div align="center">
  <img src="assets/ui_preview.png" alt="FalconDM v3.3.0 Spatial Glass Dashboard" width="92%"/>
</div>

---

## 🆕 What's New in v3.3.0

- **Media download fix for Windows:** Videos with special characters in the title (like Facebook's `·`) no longer fail with `ERROR: unable to open for writing: [Errno 22] Invalid argument`.
- **Correct international filenames:** Bangla, Hindi, Arabic, CJK, and other non-Latin titles are saved and displayed with their real names and file sizes. They no longer show up as blank `"   .mp4"` files.
- **Dedicated Settings access:** Open Settings from the bottom-left sidebar button, the labeled **Settings** toolbar button, `Ctrl+,`, or **Settings...** in the System Tray menu.

---

## ⬇️ Installation

| Package | Supported Platforms | Download |
|---|---|---|
| **Windows Setup Installer** *(Recommended)* | Windows 10 / 11 (64-bit) | [**`FalconDM-Setup-v3.3.0.exe`**](https://github.com/rakib015/FalconDM/releases/latest) |
| **Windows Portable ZIP** *(USB / No Install)* | Windows 10 / 11 (64-bit) | [**`FalconDM-Portable-v3.3.0-x64.zip`**](https://github.com/rakib015/FalconDM/releases/latest) |
| **Chromium Browser Extension** | Chrome, Brave, Edge, Opera, Vivaldi, Arc | [**`FalconDM-Chrome-WebStore-v3.3.0.zip`**](https://github.com/rakib015/FalconDM/releases/latest) |
| **Firefox Add-on** | Mozilla Firefox | [**`FalconDM-Firefox-AMO-v3.3.0.zip`**](https://github.com/rakib015/FalconDM/releases/latest) |
| **Build from Source** | Windows 10 / 11 (Rust + Node.js / pnpm) | `git clone https://github.com/rakib015/FalconDM.git` |

> **Works Out-of-the-Box on Any Windows 10 / 11 PC:** `FalconDM-Setup-v3.3.0.exe` (and the Portable ZIP) bundles `WebView2Loader.dll`, standalone `yt-dlp.exe`, `ffmpeg.exe`, **and `aria2c.exe` right out of the box** (with automatic self-heal + **Repair** if antivirus removes a binary), silently installs Microsoft Edge WebView2 Runtime if missing on older Windows 10 systems, and uses a **Zero-WebView2-in-Tray** architecture + on-demand BitTorrent sidecar (~16 MB idle RAM) so it runs smoothly even on low-RAM machines.

---

## ⚡ Quick Start

1. **Install FalconDM:** Run [`FalconDM-Setup-v3.3.0.exe`](https://github.com/rakib015/FalconDM/releases/latest) (or unzip `FalconDM-Portable-v3.3.0-x64.zip`) — FalconDM launches cleanly in the System Tray (~16 MB RAM, zero background browser overhead) and registers browser native messaging + optional `magnet:` / `.torrent` Windows associations automatically.
2. **Connect Your Browser (1-Time):**
   - Run **`install_extension.bat`** from the install folder (auto-detects **Brave / Chrome / Edge**, copies the extension path, and opens the extensions page).
   - Turn **Developer mode** **ON** *(keep it ON so the browser retains unpacked extensions after restarting)*, click **Load unpacked**, press **Ctrl + V**, and hit **Enter**.
3. **Download Anything:** Click any file or video download button in your browser, paste a link in the **Instant Drop & Grab** bar, or drag-and-drop URLs / `.txt` batch files directly onto FalconDM.

---

## 📊 Why FalconDM

| Capability | Internet Download Manager (IDM) | FalconDM v3.3.0 |
|---|---|---|
| **License & Price** | $24.95 Paid Trialware | **100% Free & Open Source** |
| **Core Engine** | Legacy C++ (Windows-only) | **Native Rust (`tokio` + `reqwest`) + Tauri v2** |
| **Multi-Stream Acceleration** | Up to 32 Connections | **Up to 32 Byte-Range Streams + Exponential Backoff Retries** |
| **Disk Writing** | Post-download file merge | **Zero-Copy Sparse Offset Writes (Instant Completion)** |
| **Video & Audio Extraction** | Basic stream capture | **Media Pro: Playlists, Subtitles, Cover Art, Audio Tracks, Clip Trim & 1,000+ Sites** |
| **BitTorrent & Magnet** | Not supported | **Full `magnet:?` & `.torrent` Engine (File Picker, DHT, Swarm Peers & Seed Ratio Cap)** |
| **Developer & AI Mirrors** | Not supported | **Built-in `gh-proxy`, `ghfast`, & `hf-mirror` Failover** |
| **Local APIs & RPC** | Proprietary extension | **HTTP Bridge (`:9666` / `:15151`) + Aria2 JSON-RPC (`:6800`)** |
| **Integrity & Conversion** | Not supported | **SHA-256 / MD5 Verifier + Built-in FFmpeg Converter** |
| **Desktop Interface** | Legacy Windows XP/7 UI | **Spatial Glass (Mica/Acrylic), Live SVG Sparkline, Dark/Light** |

---

## ✨ Features

<table>
  <tr>
    <td width="50%" valign="top">
      <h3>🚀 Turbo Engine &amp; Recovery</h3>
      <ul>
        <li><strong>32-Stream Segmentation:</strong> Splits resumable files into concurrent byte-range chunks with seamless single-stream fallback.</li>
        <li><strong>Exponential Backoff Retries:</strong> Automatically recovers from transient network drops and <code>408</code>/<code>429</code>/<code>5xx</code> errors (<code>1s</code>–<code>8s</code>) without losing byte offsets.</li>
        <li><strong>Mid-Download URL Replacement:</strong> Swap expired CDN or presigned URLs from the Task Inspector while preserving downloaded progress.</li>
        <li><strong>Pre-Download Disk Space Guard:</strong> Verifies available drive space before allocating large files.</li>
      </ul>
    </td>
    <td width="50%" valign="top">
      <h3>🎬 Media Pro &amp; BitTorrent</h3>
      <ul>
        <li><strong>Playlists, Subtitles &amp; Covers:</strong> Auto-detects playlists with item selection into clean folders, embeds or saves <code>.srt</code> subtitles (including auto-captions), embeds thumbnail cover art &amp; chapters, selects audio tracks/containers (<code>MP4</code>/<code>MKV</code>/<code>MP3</code>/<code>M4A</code>), and trims clips by timestamp.</li>
        <li><strong>BitTorrent &amp; Magnet Support:</strong> Bundled on-demand <code>aria2c.exe</code> with selective file picker, DHT/PEX, live peers/seeders/upload telemetry, seeding ratio cap (<code>0x</code>–<code>Unlimited</code>), and Windows <code>magnet:</code> / <code>.torrent</code> associations.</li>
        <li><strong>Built-in FFmpeg Converter &amp; Statistics:</strong> Transcode media to <code>MP4</code>/<code>MKV</code>/<code>MP3</code>/<code>WAV</code>/<code>GIF</code> and view download volume, reliability, and top domains.</li>
        <li><strong>Shadow DOM Browser Grabber &amp; Clean Naming:</strong> Floating quality-picker overlay on web videos plus tokenized CDN filename resolution.</li>
      </ul>
    </td>
  </tr>
  <tr>
    <td width="50%" valign="top">
      <h3>🧠 Smart Queue &amp; Automation</h3>
      <ul>
        <li><strong>Spatial Telemetry Ribbon:</strong> Real-time SVG throughput sparkline, live queue counters, and 1-line instant URL drop bar.</li>
        <li><strong>Concurrency, Per-Task &amp; Speed Caps:</strong> Limit simultaneous downloads (<code>1</code>–<code>5</code>), set global or per-task bandwidth caps, and toggle Bytes/s vs Bits/s (<code>Mbps</code>).</li>
        <li><strong>Per-Site Rules &amp; Web Remote (<code>/remote</code>):</strong> Configure per-domain connections, proxy, or User-Agent rules, pause extension capture per site, and manage queues from your phone.</li>
        <li><strong>Safe Recycle Bin &amp; Portable Backup:</strong> Deleted files go to Windows Recycle Bin safely, and settings + URL lists export/import via JSON.</li>
        <li><strong>Smart Page-Title Auto-Folders:</strong> Organizes multi-file page downloads into clean subfolders while automatically keeping single-video files flat (no duplicated folder names).</li>
      </ul>
    </td>
    <td width="50%" valign="top">
      <h3>☁️ Resolvers, Proxy &amp; Integrity</h3>
      <ul>
        <li><strong>GitHub &amp; HuggingFace Acceleration:</strong> Routes releases, archives, and AI weights through edge mirrors with direct failover.</li>
        <li><strong>Direct Cloud &amp; Research:</strong> Resolves Google Drive, Dropbox, MediaFire, PixelDrain, and arXiv PDFs cleanly.</li>
        <li><strong>Legacy Link Unpacking:</strong> Decodes <code>thunder://</code>, <code>flashget://</code>, and <code>qqdl://</code> URLs plus <code>[01-20]</code> batch patterns.</li>
        <li><strong>Proxy &amp; Checksum Matcher:</strong> Supports HTTP/SOCKS5 proxies across HTTP &amp; <code>yt-dlp</code>, plus expected MD5/SHA-256 comparison.</li>
      </ul>
    </td>
  </tr>
</table>

---

## 💡 Power Tips & Endpoints

| Action / Endpoint | How It Works |
|---|---|
| **`Alt + Click` in Browser** | Bypass FalconDM interception for a single link and use the browser's built-in downloader. |
| **Drag & Drop Batch Lists** | Drop any URL or `.txt` file of links anywhere on the FalconDM window to batch-queue them. |
| **Replace Expired URL** | Select a paused/failed task → click **Replace Expired URL** in the Inspector → resume from existing bytes. |
| **FalconDM Bridge (`:9666`)** | `GET /ping`, `GET /tasks`, `POST /download` (`127.0.0.1:9666` & `127.0.0.1:15151` compatibility). |
| **Aria2 JSON-RPC (`:6800`)** | `POST http://127.0.0.1:6800/jsonrpc` (`aria2.addUri`, `getVersion`, `tellActive`, `pause`, `unpause`, `remove`). |

---

## 🏗️ Architecture

```mermaid
flowchart LR
    subgraph Inputs["Inputs & Integrations"]
        EXT["Browser Extension\n(Shadow DOM + Page-Title)"]
        UI["Spatial Glass UI\n(Tauri v2 + React)"]
        RPC["Local Bridges & Aria2 RPC\n(:9666 / :15151 / :6800)"]
    end

    subgraph Core["FalconDM Rust Engine"]
        RES["Host & Link Resolvers\n(GitHub/HF Mirrors, Cloud, arXiv, Legacy)"]
        MGR["DownloadManager\n(Queue, Scheduler, Speed Cap, Clipboard)"]
        HTTP["32-Stream HTTP Engine\n(tokio + Exponential Backoff Retries)"]
        MEDIA["Universal Media Grabber\n(Bundled yt-dlp + Auto FFmpeg)"]
    end

    subgraph Output["Disk & Post-Processing"]
        DISK["Zero-Copy Sparse Disk I/O\n(Pre-Check Disk Space)"]
        POST["SHA-256/MD5 Matcher • Auto-Unzip\nFFmpeg Converter • Power Actions"]
    end

    EXT --> RPC
    RPC --> MGR
    UI --> MGR
    MGR --> RES
    RES --> HTTP
    MGR --> MEDIA
    HTTP --> DISK
    MEDIA --> DISK
    DISK --> POST
```

---

## 🛠️ Development

### Prerequisites
- **Rust** (`stable`, `x86_64-pc-windows-gnu` or `msvc`)
- **Node.js 20+** & **pnpm**
- **Inno Setup 6** *(optional, for compiling `FalconDM-Setup-v3.3.0.exe`)*

### Build & Test

```powershell
# 1. Clone & install UI dependencies
git clone https://github.com/rakib015/FalconDM.git
cd FalconDM
pnpm --dir ui install

# 2. Typecheck & build React UI
pnpm --dir ui build

# 3. Run Rust & Python test suites
cargo test --manifest-path src-tauri/Cargo.toml --features tauri/custom-protocol --lib
python -m unittest test_features.py

# 4. Compile release binary
cargo build --manifest-path src-tauri/Cargo.toml --release --features tauri/custom-protocol
```

<details>
<summary><strong>📁 Project Structure (Click to expand)</strong></summary>

```text
FalconDM/
├── src-tauri/                  # Rust core (tokio HTTP engine, Aria2 RPC, yt-dlp/ffmpeg bootstrapper, updater)
├── ui/                         # React + TypeScript Spatial Glass frontend
├── browser_extension/          # Manifest V3 extension (Shadow DOM grabber + page-title auto-folder)
├── assets/                     # Logo, icons, and UI preview
├── test_features.py            # 39-test Python verification suite
└── setup.iss                   # Inno Setup 6 installer (bundles WebView2Loader.dll & yt-dlp.exe)
```

</details>

---

## ❓ FAQ

<details>
<summary><strong>Why did Brave / Chrome remove the unpacked extension after closing the browser?</strong></summary>

Chromium browsers only keep unpacked extensions across restarts when **Developer mode** remains **ON** and the extension is loaded from a permanent extracted folder (never drag-and-drop a `.zip` file). Run **`install_extension.bat`**, turn **Developer mode ON**, load `C:\Users\<You>\AppData\Local\Programs\FalconDM\browser_extension`, and keep Developer mode enabled.
</details>

<details>
<summary><strong>Does FalconDM work on a clean Windows PC without Python, yt-dlp, or FFmpeg?</strong></summary>

Yes. `FalconDM-Setup-v3.3.0.exe` bundles `WebView2Loader.dll`, standalone `yt-dlp.exe`, `ffmpeg.exe`, and `aria2c.exe` right out of the box (and automatically self-heals or repairs all three into `%LOCALAPPDATA%\FalconDM\bin\` if missing or blocked by antivirus), plus installs Microsoft Edge WebView2 Runtime if absent on older Windows 10 PCs.
</details>

<details>
<summary><strong>How do I keep FalconDM running quietly in the background with minimal RAM?</strong></summary>

Keep **Minimize to Tray** enabled. Closing the main window or popup destroys the WebView2 UI process completely and parks only the native Rust engine (`~5–15 MB RAM`) in the Windows System Tray with `:9666`, `:15151`, and Aria2 `:6800` active for instant browser interception.
</details>

---

## 👤 Author

<div align="center">
  <a href="https://github.com/rakib015">
    <img src="assets/github_avatar.png" alt="MOTAVAI" width="72" style="border-radius: 50%;"/>
  </a>
  <h3>MOTAVAI</h3>
  <p>
    <a href="https://github.com/rakib015"><strong>github.com/rakib015</strong></a>
  </p>
  <p>If FalconDM saves you time, consider giving the repository a ⭐ on <a href="https://github.com/rakib015/FalconDM">GitHub</a>.</p>
</div>
