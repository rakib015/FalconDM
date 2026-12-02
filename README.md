<div align="center">
  <img src="assets/logo.png" alt="FalconDM Logo" width="160"/>
  <h1>FalconDM v3.0 — Fluent Glass</h1>
  <p><strong>Native Rust + Tauri v2 Multi-Threaded Download Accelerator &amp; Universal Media Grabber</strong></p>
  <p>Zero-copy <code>tokio</code> 32-stream HTTP engine, Windows 11 Mica/Acrylic Fluent Glass UI, 1,000+ site media extraction, and global edge mirror acceleration.</p>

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
    <img src="https://img.shields.io/badge/UI-Fluent%20Glass%20(Mica)-0ea5e9?style=for-the-badge" alt="Fluent Glass"/>
    <img src="https://img.shields.io/badge/Platform-Windows%2010%20%2F%2011-0078D4?style=for-the-badge&logo=windows&logoColor=white" alt="Windows 10 / 11"/>
    <a href="https://github.com/rakib015">
      <img src="https://img.shields.io/badge/Author-MOTAVAI-8b5cf6?style=for-the-badge" alt="Author MOTAVAI"/>
    </a>
  </p>

  <p>
    <a href="#-installation">Installation</a> •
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
  <img src="assets/ui_preview.png" alt="FalconDM v3.0 Fluent Glass Dashboard" width="92%"/>
</div>

---

## ⬇️ Installation

Choose the package that fits your setup:

| Method | Target | Download / Command |
|---|---|---|
| **Windows Installer** *(Recommended)* | Windows 10 / 11 (64-bit) | [**`FalconDM-Setup-v3.0.0.exe`**](https://github.com/rakib015/FalconDM/releases/latest) |
| **Chromium Extension** | Chrome, Edge, Brave, Opera, Vivaldi, Arc | [**`FalconDM-Chrome-WebStore-v3.0.0.zip`**](https://github.com/rakib015/FalconDM/releases/latest) |
| **Firefox Add-on** | Mozilla Firefox | [**`FalconDM-Firefox-AMO-v3.0.0.zip`**](https://github.com/rakib015/FalconDM/releases/latest) |
| **From Source** | Windows 10 / 11 (Rust + Node.js / pnpm) | `git clone https://github.com/rakib015/FalconDM.git` |

> **Built-In Auto-Updater:** FalconDM automatically checks GitHub Releases on startup (or anytime via the **Check for Updates** button in the top bar) and installs new releases in-place.

---

## 📊 Comparison

| Feature | Internet Download Manager (IDM) | FalconDM v3.0 |
|---|---|---|
| **Cost & License** | $24.95 Paid Trialware | **100% Free & Open Source** |
| **Core Runtime** | Legacy C++ (Windows-only) | **Native Rust (`tokio` + `reqwest`) + Tauri v2** |
| **Multi-Threaded Engine** | Up to 32 Connections | **Up to 32 Concurrent Byte-Range Streams** |
| **Disk Assembly** | Post-download merge step | **Zero-Copy Sparse Offset Writes (Instant)** |
| **Video & Audio Grabber** | Basic stream capture | **1,000+ Sites (`yt-dlp` + `ffmpeg`, MP4 / 320k MP3)** |
| **GitHub & AI Model Mirrors** | Not supported | **Built-in `gh-proxy`, `ghfast`, & `hf-mirror` Failover** |
| **Browser Integration** | Proprietary extension | **Shadow DOM Grabber + Local Bridge (`:9666` / `:15151`)** |
| **Integrity Verification** | Not supported | **Built-in SHA-256 & MD5 Checksum Verifier** |
| **Desktop Interface** | Legacy Windows XP/7 UI | **Windows 11 Fluent Glass (Mica/Acrylic), Dark/Light Mode, Slide-Over Inspector** |

---

## ✨ Core Capabilities

<table>
  <tr>
    <td width="50%" valign="top">
      <h3>⚡ Turbo Multi-Threaded Engine</h3>
      <ul>
        <li><strong>32-Stream Segmentation:</strong> Splits resumable files into concurrent byte-range streams with automatic fallback for single-stream hosts.</li>
        <li><strong>Zero-Lock Disk I/O:</strong> Writes directly to pre-allocated byte offsets without thread lock contention.</li>
        <li><strong>Auto-Speed Optimizer:</strong> Probes TTFB latency and file size to scale thread counts automatically.</li>
        <li><strong>Resilient Stream Recovery:</strong> Handles unknown-size streams, <code>HEAD</code>-to-<code>GET</code> range fallback, and automatic TLS certificate recovery for media streams.</li>
      </ul>
    </td>
    <td width="50%" valign="top">
      <h3>🎬 Universal Media &amp; Link Grabber</h3>
      <ul>
        <li><strong>1,000+ Platforms:</strong> Grab MP4 video (Best Quality / 1080p / 720p) or extract 320kbps MP3 audio from YouTube, Facebook Reels, Instagram, TikTok, X, and more.</li>
        <li><strong>Shadow DOM Video Overlay:</strong> Host-isolated browser button with active-media detection, quality picker, and drag repositioning.</li>
        <li><strong>Smart Batch &amp; Link Extractor:</strong> Expand <code>[01-20]</code> ranges or extract &amp; deduplicate URLs from any pasted text block.</li>
        <li><strong>Automatic Media Probe:</strong> Inspects title, duration, uploader, and available formats before starting the download.</li>
      </ul>
    </td>
  </tr>
  <tr>
    <td width="50%" valign="top">
      <h3>☁️ Cloud, Research &amp; Legacy Resolvers</h3>
      <ul>
        <li><strong>GitHub &amp; HuggingFace Mirrors:</strong> Accelerates releases, raw assets, and AI models via edge mirrors with automatic direct fallback.</li>
        <li><strong>Direct Cloud Extraction:</strong> Bypasses confirmation screens for Google Drive, Dropbox, MediaFire, and PixelDrain.</li>
        <li><strong>arXiv Paper Resolver:</strong> Resolves paper links to cleanly named, download-ready PDFs.</li>
        <li><strong>Legacy Link Decoders:</strong> Natively unpacks <code>thunder://</code>, <code>flashget://</code>, and <code>qqdl://</code> URLs.</li>
      </ul>
    </td>
    <td width="50%" valign="top">
      <h3>🛡️ Fluent Glass UX &amp; Security</h3>
      <ul>
        <li><strong>Windows 11 Fluent Glass:</strong> Native Mica/Acrylic translucency with instant Dark Glass and Light Glass switching.</li>
        <li><strong>Slide-Over Task Inspector:</strong> Inspect task details, inline multi-segment progress, Copy URL, Open File, and Open Folder.</li>
        <li><strong>Queue &amp; Tray Controls:</strong> Bulk Pause/Resume, category &amp; status filtering, and Windows System Tray background operation.</li>
        <li><strong>Integrity &amp; Updates:</strong> Real-time SHA-256 / MD5 verification and one-click GitHub Releases auto-updater.</li>
      </ul>
    </td>
  </tr>
</table>

<details>
<summary><strong>🔌 Local Bridge &amp; Tray Highlights (Click to expand)</strong></summary>

- **Universal Local Bridge**: Exposes REST endpoints on `127.0.0.1:9666` (FalconDM Bridge) and `127.0.0.1:15151` (AB DM compatibility) for seamless browser extension handoff.
- **Native System Tray**: Minimize to the Windows System Tray with Show/Hide, Pause All, and Resume All actions while keeping browser interception active.

</details>

---

## 🏗️ Architecture

```mermaid
flowchart LR
    subgraph Sources["Inputs & Integrations"]
        EXT["Browser Extension\n(Shadow DOM Grabber)"]
        UI["Fluent Glass UI\n(Tauri v2 + React)"]
        BRIDGE["Local HTTP Bridge\n(:9666 / :15151)"]
    end

    subgraph Core["FalconDM Rust Core"]
        RES["Host & Link Resolvers\n(GitHub/HF Mirrors, GDrive, arXiv, Legacy)"]
        SCHED["DownloadManager\n(Queue, State & Auto-Speed Optimizer)"]
        HTTP["32-Stream HTTP Engine\n(tokio + reqwest + Range Fallback)"]
        MEDIA["Universal Media Grabber\n(yt-dlp + ffmpeg + SSL Recovery)"]
    end

    subgraph Output["Output & Verification"]
        DISK["Zero-Copy Sparse Disk I/O"]
        SEC["SHA-256 / MD5\nChecksum Verifier"]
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

1. Run **`install_extension.bat`** (included in the FalconDM installation folder) to register the Native Messaging Host and copy the extension path.
2. Open **`chrome://extensions`** (or `edge://extensions` / `brave://extensions`).
3. Toggle **Developer mode** **ON** (top-right) — **keep Developer mode ON** so your browser retains the unpacked extension after restarting.
4. Click **Load unpacked** (top-left), select `C:\Users\<You>\AppData\Local\Programs\FalconDM\browser_extension`, and press **Enter**.

> **Browser Tips:** Hold **`Alt` + Click** on any download link to bypass FalconDM and use your browser's native downloader. Drag the floating video grabber button anywhere on a player to reposition it.

---

## 🛠️ Development & Building

### Prerequisites
- **Rust** (stable toolchain, e.g. `x86_64-pc-windows-gnu` or `msvc`)
- **Node.js 20+** & **pnpm**
- **yt-dlp** & **ffmpeg** on `PATH` (for media stream grabbing)
- **Inno Setup 6** *(optional, for building the Windows installer)*

### Build Commands

```powershell
# 1. Clone the repository & install frontend dependencies
git clone https://github.com/rakib015/FalconDM.git
cd FalconDM
pnpm --dir ui install

# 2. Build the React frontend & compile the Rust + Tauri v2 release binary
pnpm --dir ui build
cargo build --manifest-path src-tauri/Cargo.toml --release --features tauri/custom-protocol

# 3. Run in development mode
cargo tauri dev
```

<details>
<summary><strong>📁 Project Structure</strong></summary>

```text
FalconDM/
├── src-tauri/                  # Rust core (tokio HTTP engine, yt-dlp media grabber, bridge, updater)
├── ui/                         # React + Vite + TypeScript Fluent Glass frontend
├── browser_extension/          # Manifest V3 extension (Shadow DOM grabber + sniffer popup)
├── assets/                     # Logo, icons, and UI preview
└── setup.iss                   # Inno Setup 6 Windows installer script
```

</details>

---

## ❓ FAQ

<details>
<summary><strong>Why did Chrome remove the extension after I closed the browser?</strong></summary>

Chrome requires **Developer mode** to stay **ON** for unpacked extensions, and requires loading from an **extracted permanent folder** (never drag-and-drop a `.zip` file directly onto `chrome://extensions`). Load `C:\Users\<You>\AppData\Local\Programs\FalconDM\browser_extension` via **Load unpacked** and leave Developer mode enabled.
</details>

<details>
<summary><strong>How do I keep FalconDM running in the background?</strong></summary>

Enable **Minimize to Tray** in Settings. Closing the main window keeps FalconDM running quietly in the Windows System Tray with `:9666` / `:15151` browser interception active.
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
