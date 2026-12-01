<div align="center">
  <img src="assets/logo.png" alt="FalconDM Logo" width="160"/>
  <h1>FalconDM</h1>
  <p><strong>High-Speed Multi-Threaded Download Accelerator, Universal Media Grabber & Multi-Protocol Engine</strong></p>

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
    <img src="https://img.shields.io/badge/Platform-Windows%20%7C%20Linux%20%7C%20macOS-0ea5e9?style=for-the-badge" alt="Platform"/>
    <img src="https://img.shields.io/badge/Python-3.10%2B-3776ab?style=for-the-badge&logo=python&logoColor=white" alt="Python 3.10+"/>
  </p>

  <p>
    <a href="#-download--install">Download</a> •
    <a href="#-why-falcondm">Comparison</a> •
    <a href="#-key-features">Features</a> •
    <a href="#-browser-extension-setup">Browser Extension</a> •
    <a href="#-cli--automation">CLI</a> •
    <a href="#-architecture--development">Development</a>
  </p>
</div>

<br/>

**FalconDM** is a free, open-source, high-speed download accelerator built to match and surpass commercial tools like **Internet Download Manager (IDM)** while offering modern UX inspired by **AB Download Manager** and **Gopeed**. It combines a **32-connection zero-copy HTTP engine**, **1,000+ site video/audio grabber**, **BitTorrent & Magnet client**, **GitHub/HuggingFace mirror acceleration**, and **built-in auto-updates** in a sleek, customizable dark interface.

<div align="center">
  <img src="assets/ui_preview.png" alt="FalconDM Desktop Interface" width="92%"/>
</div>

---

## ⬇️ Download & Install

| Package | Platform / Browser | Link |
|---|---|---|
| **Windows Setup Installer** | Windows 10 / 11 (64-bit) | [**Download `FalconDM-Setup-v2.8.4.exe`**](https://github.com/rakib015/FalconDM/releases/latest) |
| **Chromium Extension** | Chrome, Edge, Brave, Opera, Arc | [**Download `FalconDM-Chrome-WebStore-v2.8.4.zip`**](https://github.com/rakib015/FalconDM/releases/latest) |
| **Firefox Add-on** | Mozilla Firefox | [**Download `FalconDM-Firefox-AMO-v2.8.4.zip`**](https://github.com/rakib015/FalconDM/releases/latest) |
| **Source Code** | Windows / Linux / macOS | `git clone https://github.com/rakib015/FalconDM.git` |

> **Built-in Auto-Updater:** Starting in **v2.8.4**, FalconDM automatically checks GitHub Releases for new versions on startup (or via **Tools → Check for Updates...**) and updates itself with one click.

---

## 🌟 Why FalconDM?

| Capability | Internet Download Manager (IDM) | FalconDM |
|---|---|---|
| **Price & License** | $24.95 Paid Trialware | **100% Free & Open Source** |
| **Multi-Threaded Engine** | Up to 32 Connections | **Up to 32 Connections + Dynamic Segment Splitting** |
| **File Assembly** | Slow post-download disk merge | **Zero-Copy Sparse Pre-Allocation (Instant)** |
| **Video & Media Grabber** | Basic browser stream capture | **1,000+ Sites (4K/60fps, MP4, MP3, FLAC, `.srt` Subtitles)** |
| **GitHub & AI Model Mirrors** | None | **Built-in `gh-proxy`, `ghfast`, & `hf-mirror` Acceleration** |
| **BitTorrent & Magnet** | Not supported | **Full DHT / PEX / Tier-1 Tracker Swarm Engine** |
| **Browser Integration** | Proprietary extension | **Shadow DOM Grabber + Local Bridge (`:9666`) + aria2 RPC (`:6800`)** |
| **Security & Integrity** | None | **Auto SHA-256 / MD5 Verifier + Windows Defender Scan** |
| **Modern UI & Themes** | Legacy Windows XP/7 look | **7 Themes, 3-Tab Task Inspector, Multi-Select, Live Speed HUD** |

---

## 🚀 Key Features

### ⚡ Turbo Multi-Threaded Engine
- **32-Stream Dynamic Segmentation**: Slices files into up to 32 concurrent byte streams and dynamically splits the slowest remaining chunk in half when faster threads finish early.
- **Zero-Lock Disk I/O**: Worker threads write directly to independent byte offsets without lock contention, saturating gigabit connections.
- **Auto-Speed Optimizer**: Measures server TTFB latency during probe and automatically scales thread count (`8` / `16` / `32`) to match the bandwidth-delay product.
- **Stall Auto-Kick & Failover**: Detects hung CDN sockets (0 KB/s for 8s), restarts stalled streams transparently, and fails over across backup mirrors automatically.
- **Bit-Exact Resume**: Saves segment offsets continuously to `downloads.json` for zero-byte-loss pause and resume.

### 🎬 Universal Media & Site Grabber
- **1,000+ Platforms**: Download 4K/60fps MP4, 1080p, or extract 320kbps MP3 / FLAC / `.srt` subtitles from YouTube, Facebook Reels, Instagram, TikTok, X/Twitter, Reddit, Vimeo, Twitch, and more.
- **Shadow DOM Floating Video Overlay**: Encapsulated browser button (`falcondm-media-overlay`) with weighted active-media scoring, quality dropdown, drag repositioning, and zero CSS interference on modern SPAs.
- **Recursive Site Crawler**: Multi-depth web crawler with concurrent HTTP `HEAD` size probing, wildcard filtering (`*.pdf`, `episode*.mkv`), and CSS/script asset extraction.
- **Smart Batch & Link Extractor**: Expand bracket ranges (`part[01-20].rar`, `img_[a-z].jpg`) or paste messy text/HTML to extract, deduplicate, and filter all downloadable URLs automatically.

### ☁️ Cloud, Research & Legacy Protocol Resolvers
- **GitHub & HuggingFace Acceleration**: Routes GitHub releases, raw files, and HuggingFace models/datasets through global edge mirrors (`gh-proxy.com`, `ghfast.top`, `ghproxy.net`, `hf-mirror.com`) with automatic direct fallback.
- **Direct Cloud Bypass**: Resolves direct links for **Google Drive** (confirmation bypass), **Dropbox**, **MediaFire**, and **PixelDrain**.
- **arXiv Research Papers**: Extracts paper metadata and resolves directly to cleanly named PDFs.
- **Legacy Link Decoders**: Natively unpacks `thunder://`, `flashget://`, and `qqdl://` URLs.
- **BitTorrent, Magnet & Metalink**: Built-in torrent engine with DHT/PEX and RFC 5854 `.meta4` / `.metalink` multi-mirror support.

### 🌐 Browser Integration, Remote & Automation
- **Local Webhook & RPC Bridge**: Runs on `127.0.0.1:9666` (Web Remote & Extension), `127.0.0.1:15151` (AB DM compatibility), and `127.0.0.1:6800` (aria2 / Motrix JSON-RPC).
- **Web Remote Dashboard**: Monitor and control downloads from any phone or browser on your LAN at `http://127.0.0.1:9666/remote`.
- **Click'n'Load v2 & cURL Export**: Handles `/flash/addcrypted2` decryption and 1-click **Copy as cURL** with cookies/headers.
- **Notifications & Bots**: Desktop toast alerts, Discord/Telegram webhooks, and interactive Telegram Remote Bot.

### 🎨 Modern UX & Security Suite
- **7 Built-in Accent Themes**: Switch live between *Cyberpunk Cyan*, *AB Violet*, *Emerald Matrix*, *Sunset Orange*, *Vaporwave Violet*, *Crimson Turbo*, and *Midnight Slate*.
- **3-Tab Task Inspector Drawer**: Inspect **Task Details**, **Live Speed Curve**, and **Connection Chunks** directly from the main window.
- **Multi-Select & Queue Priorities**: Select multiple tasks (`Ctrl+A`, `Ctrl+Click`, `Shift+Click`) for bulk Start/Pause/Delete, reorder queues (`Alt+Up`/`Alt+Down`), and assign priorities.
- **Security & Post-Processing**: Real-time SHA-256/MD5 checksum verification, 1-click Windows Defender scan (`MpCmdRun.exe`), archive auto-unpacking (`.zip`, `.rar`, `.7z`), and Windows sleep prevention during active downloads.

---

## 🧩 Browser Extension Setup

FalconDM includes a free Manifest V3 extension for **Chrome, Edge, Brave, Opera, Vivaldi, Arc, and Firefox** (no store fee required):

1. Run `install_extension.bat` (or open **Tools → Browser Extension Setup** inside FalconDM) to register the Native Messaging Host and copy the extension path.
2. Open **`chrome://extensions`** (or `edge://extensions` / `brave://extensions`).
3. Enable **Developer mode** (top-right toggle) — **keep Developer mode ON** so Chrome keeps the unpacked extension active after restarting.
4. Click **Load unpacked**, select the `browser_extension` folder (e.g. `C:\Users\<You>\AppData\Local\Programs\FalconDM\browser_extension`), and press **Enter**.

> **Tip:** Hold **`Alt` + Click** on any download link in your browser to bypass FalconDM and use the browser's native downloader.

---

## ⌨️ Keyboard Shortcuts

| Shortcut | Action |
|---|---|
| `Ctrl + N` | Open **New Download** dialog |
| `Ctrl + V` | Paste clipboard URL directly into **New Download** |
| `Ctrl + F` | Focus **Search** bar |
| `Ctrl + A` | Select all visible downloads |
| `Space` | **Quick Look** preview on completed download |
| `Delete` | Remove selected download(s) |
| `Alt + Up` / `Alt + Down` | Move task up / down in queue |
| `Ctrl + Q` | Open **Quick Look** |
| `Ctrl + G` | Toggle **GitHub & HuggingFace Mirror Acceleration** |
| `F5` | Refresh download table |

---

## 💻 CLI & Low-Spec Mode

### Headless CLI (`core/cli.py`)
```powershell
# Multi-threaded download
python main.py download "https://example.com/archive.zip" -c 16 -o C:\Downloads

# List tasks
python main.py list

# Recursive site grabber
python main.py site-grab "https://example.com/files/" -d 2

# Verify file hash
python main.py hash path\to\file.iso
```

### 🪶 Ultra-Lightweight Tray Mode (~15–20 MB RAM)
Launch via `run_falcon_light.bat` or `python main.py --tray` to run silently in the System Tray with `0.0%` idle CPU while keeping the browser bridge (`:9666`) active.

---

## 🛠️ Architecture & Development

```text
FalconDM/
├── main.py                     # Application entry point (GUI & CLI router)
├── core/
│   ├── engine.py               # 32-stream HTTP engine, dynamic splitter, zero-copy I/O
│   ├── state_manager.py        # Persistence, categories, priorities & routing rules
│   ├── host_resolvers.py       # GitHub/HF mirrors, GDrive, arXiv, thunder/flashget/qqdl
│   ├── media_grabber.py        # yt-dlp integration (4K/60fps, MP3, subtitles)
│   ├── browser_bridge.py       # HTTP webhook (:9666), AB DM (:15151), aria2 RPC (:6800)
│   ├── updater.py              # GitHub Releases auto-updater & silent installer runner
│   ├── torrent_engine.py       # BitTorrent & Magnet swarm downloader
│   ├── batch_manager.py        # Pattern expansion & Smart Link Extractor
│   ├── site_grabber.py         # Multi-depth recursive crawler
│   └── ...                     # Security, hasher, scheduler, notifications, webhooks
├── gui/
│   ├── app.py                  # Main CustomTkinter dashboard & 3-tab inspector
│   ├── download_window.py      # Floating per-download monitor & thread matrix
│   ├── dialogs.py              # Add URL, Settings, Updater, Quick Look & tools modals
│   └── notifications_ui.py     # Desktop toast notifications
├── browser_extension/          # Manifest V3 Chrome/Edge/Firefox extension (Shadow DOM)
└── test_features.py            # Automated unit test suite (39 tests)
```

### Run From Source
```powershell
git clone https://github.com/rakib015/FalconDM.git
cd FalconDM
pip install -r requirements.txt
python main.py
```

### Run Test Suite
```powershell
python -m unittest test_features.py
```

### Build Windows Executable & Installer
```powershell
python build_extension_packages.py
python -m PyInstaller --clean --noconfirm build_falcondm.spec
# Then compile setup.iss with Inno Setup 6 (ISCC.exe)
```

---

<div align="center">
  <p>Built for speed, freedom, and modern desktop UX.</p>
  <p>If you find FalconDM useful, please consider giving it a ⭐ on <a href="https://github.com/rakib015/FalconDM">GitHub</a>!</p>
</div>
