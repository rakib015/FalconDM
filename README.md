<div align="center">
  <img src="assets/logo.png" alt="FalconDM Logo" width="160"/>
  <h1>FalconDM v3.0.4 — Spatial Glass</h1>
  <p><strong>Native Rust + Tauri v2 Multi-Threaded Download Accelerator &amp; Universal Media Grabber</strong></p>
  <p>Zero-copy <code>tokio</code> 32-stream HTTP engine, Antigravity Spatial Glassmorphism UI, Aria2 JSON-RPC (<code>:6800</code>), 1,000+ site media extraction, and zero-setup Windows portability.</p>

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
    <img src="https://img.shields.io/badge/UI-Spatial%20Glass%20(Mica)-0ea5e9?style=for-the-badge" alt="Spatial Glass"/>
    <img src="https://img.shields.io/badge/RPC-Aria2%20%3A6800-06b6d4?style=for-the-badge" alt="Aria2 JSON-RPC"/>
    <img src="https://img.shields.io/badge/Platform-Windows%2010%20%2F%2011-0078D4?style=for-the-badge&logo=windows&logoColor=white" alt="Windows 10 / 11"/>
    <a href="https://github.com/rakib015">
      <img src="https://img.shields.io/badge/Author-MOTAVAI-8b5cf6?style=for-the-badge" alt="Author MOTAVAI"/>
    </a>
  </p>

  <p>
    <a href="#-installation">Installation</a> •
    <a href="#-whats-new-in-v304">What's New</a> •
    <a href="#-comparison">Comparison</a> •
    <a href="#-core-capabilities">Capabilities</a> •
    <a href="#-architecture">Architecture</a> •
    <a href="#-browser-extension">Browser Extension</a> •
    <a href="#-development--building">Development</a> •
    <a href="#-faq">FAQ</a> •
    <a href="#-author">Author</a>
  </p>
</div>

---

<div align="center">
  <img src="assets/ui_preview.png" alt="FalconDM v3.0.4 Spatial Glass Dashboard" width="92%"/>
</div>

---

## ⬇️ Installation

Choose the package that fits your setup:

| Method | Target | Download / Command |
|---|---|---|
| **Windows Installer** *(Recommended)* | Windows 10 / 11 (64-bit) | [**`FalconDM-Setup-v3.0.4.exe`**](https://github.com/rakib015/FalconDM/releases/latest) |
| **Chromium Extension** | Chrome, Edge, Brave, Opera, Vivaldi, Arc | [**`FalconDM-Chrome-WebStore-v3.0.4.zip`**](https://github.com/rakib015/FalconDM/releases/latest) |
| **Firefox Add-on** | Mozilla Firefox | [**`FalconDM-Firefox-AMO-v3.0.4.zip`**](https://github.com/rakib015/FalconDM/releases/latest) |
| **From Source** | Windows 10 / 11 (Rust + Node.js / pnpm) | `git clone https://github.com/rakib015/FalconDM.git` |

> **Zero-Setup Any-PC Portability:** `FalconDM-Setup-v3.0.4.exe` bundles `WebView2Loader.dll` and standalone `yt-dlp.exe`, auto-verifies Microsoft Edge WebView2 Runtime on older Windows 10 PCs, and automatically provisions `ffmpeg.exe` when needed—no Python or manual PATH setup required.
>
> **Built-In Auto-Updater:** FalconDM checks GitHub Releases on startup (or via the **Check for Updates** button) and installs new releases in-place.

---

## 🚀 What's New in v3.0.4

- **Antigravity Spatial Glass UI/UX:** Floating telemetry ribbon with a real-time SVG throughput sparkline, 3D perspective card depth, staggered domino card entrances, 1-click sidebar queue actions (**Resume / Pause / Clear**), inline URL drop bar, and full `prefers-reduced-motion` support.
- **Aria2 JSON-RPC Compatibility (`:6800/jsonrpc`):** Supports `aria2.addUri`, `aria2.getVersion`, `aria2.tellActive`, `aria2.pause`, `aria2.unpause`, and `aria2.remove` alongside the `:9666` and `:15151` browser bridges.
- **Smart Automation Suite:** Clipboard URL Monitor, Daily Download Scheduler (`HH:MM`–`HH:MM`), Bandwidth Speed Limiter, Auto-Extract (`.zip`/`.tar`/`.tar.gz`), Pre-Download Disk Space Guard, and Post-Queue Power Actions (**Shutdown / Sleep / Hibernate**).
- **Resilient Transfers & Media Tools:** Exponential backoff segment retries (`1s`–`8s`), mid-download **Replace Expired URL** without losing progress, page-title subfolder auto-organization, and 1-click **FFmpeg Media Converter** (`MP4`, `MKV`, `MP3`, `WAV`, `GIF`).

---

## 📊 Comparison

| Feature | Internet Download Manager (IDM) | FalconDM v3.0.4 |
|---|---|---|
| **Cost & License** | $24.95 Paid Trialware | **100% Free & Open Source** |
| **Core Runtime** | Legacy C++ (Windows-only) | **Native Rust (`tokio` + `reqwest`) + Tauri v2** |
| **Multi-Threaded Engine** | Up to 32 Connections | **Up to 32 Concurrent Byte-Range Streams + Auto-Retry** |
| **Disk Assembly** | Post-download merge step | **Zero-Copy Sparse Offset Writes (Instant)** |
| **Video & Audio Grabber** | Basic stream capture | **1,000+ Sites (Bundled `yt-dlp` + Self-Healing `ffmpeg`)** |
| **GitHub & AI Model Mirrors** | Not supported | **Built-in `gh-proxy`, `ghfast`, & `hf-mirror` Failover** |
| **RPC & Browser Bridges** | Proprietary extension | **Shadow DOM Grabber + HTTP (`:9666`/`:15151`) + Aria2 RPC (`:6800`)** |
| **Integrity & Conversion** | Not supported | **SHA-256 / MD5 Checksum Matcher + FFmpeg Converter** |
| **Desktop Interface** | Legacy Windows XP/7 UI | **Windows 11 Spatial Glass (Mica/Acrylic), Live Sparkline, Dark/Light** |

---

## ✨ Core Capabilities

<table>
  <tr>
    <td width="50%" valign="top">
      <h3>⚡ Turbo Multi-Threaded Engine</h3>
      <ul>
        <li><strong>32-Stream Segmentation:</strong> Splits resumable files into concurrent byte-range streams with automatic fallback for single-stream hosts.</li>
        <li><strong>Exponential Backoff Retries:</strong> Recovers automatically from transient network drops and <code>408</code>/<code>429</code>/<code>5xx</code> errors without losing byte offsets.</li>
        <li><strong>Mid-Download URL Replacement:</strong> Swap expired CDN or presigned links from the Task Inspector while preserving downloaded segments.</li>
        <li><strong>Queue &amp; Speed Control:</strong> Enforce max concurrent downloads, cap global bandwidth (<code>500 KB/s</code>–<code>10 MB/s</code>), and verify free disk space before allocation.</li>
      </ul>
    </td>
    <td width="50%" valign="top">
      <h3>🎬 Universal Media &amp; Link Grabber</h3>
      <ul>
        <li><strong>1,000+ Platforms Out-of-the-Box:</strong> Bundles standalone <code>yt-dlp.exe</code> and auto-provisions <code>ffmpeg.exe</code> for MP4 video (Best / 1080p / 720p) and 320kbps MP3 audio.</li>
        <li><strong>Built-in FFmpeg Converter:</strong> Transcode completed downloads directly to <code>MP4</code>, <code>MKV</code>, <code>MP3</code>, <code>WAV</code>, or <code>GIF</code> from the Task Inspector.</li>
        <li><strong>Shadow DOM Video Overlay:</strong> Host-isolated browser button with active-media detection, quality picker, and drag repositioning.</li>
        <li><strong>Smart Batch &amp; Drag-and-Drop:</strong> Drop URLs or <code>.txt</code> link lists anywhere onto the window, or expand <code>[01-20]</code> URL patterns.</li>
      </ul>
    </td>
  </tr>
  <tr>
    <td width="50%" valign="top">
      <h3>☁️ Cloud, Research &amp; Legacy Resolvers</h3>
      <ul>
        <li><strong>GitHub &amp; HuggingFace Mirrors:</strong> Accelerates releases, raw assets, and AI models via edge mirrors with automatic direct fallback.</li>
        <li><strong>Direct Cloud Extraction:</strong> Bypasses confirmation screens for Google Drive, Dropbox, MediaFire, and PixelDrain.</li>
        <li><strong>Page-Title Auto-Folders:</strong> Automatically organizes individual browser downloads into clean subfolders named after the source webpage.</li>
        <li><strong>arXiv &amp; Legacy Decoders:</strong> Resolves arXiv PDFs cleanly and unpacks <code>thunder://</code>, <code>flashget://</code>, and <code>qqdl://</code> URLs.</li>
      </ul>
    </td>
    <td width="50%" valign="top">
      <h3>🛡️ Spatial Glass UX &amp; Automation</h3>
      <ul>
        <li><strong>Spatial Telemetry Ribbon:</strong> Real-time SVG throughput sparkline, live queue counters, and 1-line instant URL drop bar.</li>
        <li><strong>Hands-Free Automation:</strong> Clipboard URL Monitor, Daily Download Scheduler, Auto-Extract Archives, and Post-Queue Shutdown/Sleep/Hibernate.</li>
        <li><strong>Custom Proxy &amp; Checksums:</strong> Route HTTP/<code>yt-dlp</code> traffic through HTTP/SOCKS5 proxies and compare expected MD5/SHA-256 hashes.</li>
        <li><strong>Native Tray &amp; Standalone Popups:</strong> Runs silently in the System Tray and opens crisp IDM-style confirmation and progress popups.</li>
      </ul>
    </td>
  </tr>
</table>

<details>
<summary><strong>🔌 Local Bridges, Aria2 RPC &amp; Tray Highlights (Click to expand)</strong></summary>

- **Universal Local Bridges**: Exposes REST endpoints on `127.0.0.1:9666` (FalconDM Bridge) and `127.0.0.1:15151` (AB DM compatibility), plus an **Aria2 JSON-RPC** server on `127.0.0.1:6800/jsonrpc`.
- **Native Messaging Auto-Launch**: `FalconDM.exe` implements Chrome/Firefox `stdio` native messaging directly—no Python runtime needed on end-user PCs.
- **Native System Tray**: Minimize to the Windows System Tray with **Open FalconDM**, **Resume All**, **Pause All**, and **Exit** actions.

</details>

---

## 🏗️ Architecture

```mermaid
flowchart LR
    subgraph Sources["Inputs & Integrations"]
        EXT["Browser Extension\n(Shadow DOM + Page-Title)"]
        UI["Spatial Glass UI\n(Tauri v2 + React)"]
        BRIDGE["Local Bridges & RPC\n(:9666 / :15151 / Aria2 :6800)"]
    end

    subgraph Core["FalconDM Rust Core"]
        RES["Host & Link Resolvers\n(GitHub/HF Mirrors, GDrive, arXiv, Legacy)"]
        SCHED["DownloadManager\n(Concurrency Queue, Scheduler, Limiter)"]
        HTTP["32-Stream HTTP Engine\n(tokio + Exponential Backoff Retries)"]
        MEDIA["Universal Media Grabber\n(Bundled yt-dlp + Auto FFmpeg)"]
    end

    subgraph Output["Output & Automation"]
        DISK["Zero-Copy Sparse Disk I/O\n(Pre-Check Disk Space)"]
        SEC["SHA-256 / MD5 Verifier\nAuto-Unzip & FFmpeg Convert"]
    end

    EXT --> BRIDGE
    BRIDGE --> SCHED
    UI --> SCHED
    SCHED --> RES
    RES --> HTTP
    SCHED --> MEDIA
    HTTP --> DISK
    MEDIA --> DISK
    DISK --> SEC
```

---

## 🧩 Browser Extension

FalconDM includes a free Manifest V3 extension for **Chrome, Edge, Brave, Opera, Vivaldi, Arc, and Firefox**:

1. Run **`install_extension.bat`** (included in the FalconDM installation folder) to register the BOM-free Native Messaging Host and copy the extension path.
2. Open **`chrome://extensions`** (or `edge://extensions` / `brave://extensions`).
3. Toggle **Developer mode** **ON** (top-right) — **keep Developer mode ON** so your browser retains the unpacked extension after restarting.
4. Click **Load unpacked** (top-left), select `C:\Users\<You>\AppData\Local\Programs\FalconDM\browser_extension`, and press **Enter**.

> **Browser Tips:** Hold **`Alt` + Click** on any download link to bypass FalconDM and use your browser's native downloader. Drag the floating video grabber button anywhere on a player to reposition it.

---

## 🛠️ Development & Building

### Prerequisites
- **Rust** (stable toolchain, `x86_64-pc-windows-gnu` or `msvc`)
- **Node.js 20+** & **pnpm**
- **Inno Setup 6** *(optional, for building `FalconDM-Setup-v3.0.4.exe`)*

### Build & Test Commands

```powershell
# 1. Clone the repository & install frontend dependencies
git clone https://github.com/rakib015/FalconDM.git
cd FalconDM
pnpm --dir ui install

# 2. Typecheck & build the React frontend
pnpm --dir ui build

# 3. Run Rust & Python test suites
cargo test --manifest-path src-tauri/Cargo.toml --features tauri/custom-protocol --lib
python -m unittest test_features.py

# 4. Compile the Rust + Tauri v2 release binary
cargo build --manifest-path src-tauri/Cargo.toml --release --features tauri/custom-protocol
```

<details>
<summary><strong>📁 Project Structure</strong></summary>

```text
FalconDM/
├── src-tauri/                  # Rust core (tokio HTTP engine, yt-dlp/ffmpeg bootstrapper, Aria2 RPC, updater)
├── ui/                         # React + TypeScript Spatial Glass frontend
├── browser_extension/          # Manifest V3 extension (Shadow DOM grabber + page-title auto-folder)
├── assets/                     # Logo, icons, and UI preview
├── test_features.py            # 39-test Python verification suite
└── setup.iss                   # Inno Setup 6 Windows installer script (bundles WebView2Loader.dll & yt-dlp.exe)
```

</details>

---

## ❓ FAQ

<details>
<summary><strong>Why did Chrome remove the extension after I closed the browser?</strong></summary>

Chrome requires **Developer mode** to stay **ON** for unpacked extensions, and requires loading from an **extracted permanent folder** (never drag-and-drop a `.zip` file directly onto `chrome://extensions`). Load `C:\Users\<You>\AppData\Local\Programs\FalconDM\browser_extension` via **Load unpacked** and leave Developer mode enabled.
</details>

<details>
<summary><strong>Does FalconDM work on a fresh Windows PC without Python or yt-dlp installed?</strong></summary>

Yes. `FalconDM-Setup-v3.0.4.exe` bundles `WebView2Loader.dll` and standalone `yt-dlp.exe`, checks/installs Microsoft Edge WebView2 Runtime if missing on older Windows 10 systems, and automatically downloads `ffmpeg.exe` into `%LOCALAPPDATA%\FalconDM\bin\` when audio extraction or HD stream merging is needed.
</details>

<details>
<summary><strong>How do I keep FalconDM running in the background?</strong></summary>

Enable **Minimize to Tray** in Preferences. Closing the main window keeps FalconDM running quietly in the Windows System Tray with `:9666`, `:15151`, and Aria2 `:6800` active.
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
