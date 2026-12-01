<div align="center">
  <img src="assets/logo.png" alt="FalconDM Logo" width="150"/>
  <h1>FalconDM</h1>
  <p><strong>Free, Open-Source, Multi-Threaded Download Accelerator &amp; Universal Media Grabber</strong></p>
  <p>Built to match and surpass commercial download managers with a 32-stream zero-copy engine, 1,000+ site media extraction, BitTorrent/Magnet support, and a modern customizable dark UI.</p>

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
    <img src="https://img.shields.io/badge/Tests-39%2F39%20Passing-10b981?style=for-the-badge" alt="Tests Passing"/>
    <img src="https://img.shields.io/badge/Platform-Windows%20%7C%20Linux%20%7C%20macOS-0ea5e9?style=for-the-badge" alt="Platform"/>
    <img src="https://img.shields.io/badge/Python-3.10%2B-3776ab?style=for-the-badge&logo=python&logoColor=white" alt="Python 3.10+"/>
  </p>

  <p>
    <a href="#-installation">Installation</a> •
    <a href="#-comparison">Comparison</a> •
    <a href="#-core-capabilities">Capabilities</a> •
    <a href="#-architecture">Architecture</a> •
    <a href="#-browser-extension">Browser Extension</a> •
    <a href="#-cli--automation">CLI</a> •
    <a href="#-faq">FAQ</a>
  </p>
</div>

---

<div align="center">
  <img src="assets/ui_preview.png" alt="FalconDM Desktop Dashboard" width="92%"/>
</div>

---

## ⬇️ Installation

Choose the option that fits your workflow:

| Method | Target | Download / Command |
|---|---|---|
| **Windows Installer** *(Recommended)* | Windows 10 / 11 (64-bit) | [**`FalconDM-Setup-v2.8.4.exe`**](https://github.com/rakib015/FalconDM/releases/latest) |
| **Chromium Extension** | Chrome, Edge, Brave, Opera, Vivaldi, Arc | [**`FalconDM-Chrome-WebStore-v2.8.4.zip`**](https://github.com/rakib015/FalconDM/releases/latest) |
| **Firefox Add-on** | Mozilla Firefox | [**`FalconDM-Firefox-AMO-v2.8.4.zip`**](https://github.com/rakib015/FalconDM/releases/latest) |
| **From Source** | Windows, Linux, macOS (Python 3.10+) | `git clone https://github.com/rakib015/FalconDM.git` |

> **Automatic Updates:** FalconDM checks GitHub Releases automatically on startup (or anytime via **Tools → Check for Updates...**) and applies updates in-place with one click.

---

## 📊 Comparison

| Feature | Internet Download Manager (IDM) | FalconDM |
|---|---|---|
| **Cost & License** | $24.95 Paid Trialware | **100% Free & Open Source** |
| **Multi-Threaded Engine** | Up to 32 Connections | **Up to 32 Connections + Dynamic Segment Splitting** |
| **Disk Assembly** | Post-download merge step | **Zero-Copy Sparse Offset Writes (Instant)** |
| **Video & Audio Grabber** | Basic stream capture | **1,000+ Sites (4K/60fps MP4, 320k MP3, FLAC, `.srt`)** |
| **GitHub & AI Model Mirrors** | Not supported | **Built-in `gh-proxy`, `ghfast`, & `hf-mirror` Failover** |
| **BitTorrent & Magnet** | Not supported | **Full DHT / PEX / Tier-1 Tracker Engine** |
| **Browser Integration** | Proprietary extension | **Shadow DOM Grabber + Local Bridge (`:9666`) + aria2 RPC (`:6800`)** |
| **Integrity & Security** | Not supported | **Real-Time SHA-256 / MD5 Verifier + Windows Defender Scan** |
| **Desktop Interface** | Legacy Windows XP/7 UI | **7 Accent Themes, 3-Tab Task Inspector, Multi-Select, Live HUD** |

---

## ✨ Core Capabilities

<table>
  <tr>
    <td width="50%" valign="top">
      <h3>⚡ Turbo Multi-Threaded Engine</h3>
      <ul>
        <li><strong>32-Stream Segmentation:</strong> Splits files into concurrent byte ranges and dynamically halves the slowest chunk when other threads finish early.</li>
        <li><strong>Zero-Lock Disk I/O:</strong> Writes directly to pre-allocated byte offsets without thread lock contention.</li>
        <li><strong>Auto-Speed Optimizer:</strong> Probes TTFB latency to scale thread counts (<code>8</code> / <code>16</code> / <code>32</code>) to your connection.</li>
        <li><strong>Stall Auto-Kick:</strong> Detects hung CDN sockets (0 KB/s for 8s) and reconnects seamlessly.</li>
      </ul>
    </td>
    <td width="50%" valign="top">
      <h3>🎬 Universal Media &amp; Site Grabber</h3>
      <ul>
        <li><strong>1,000+ Platforms:</strong> Grab 4K/60fps MP4, 1080p, or extract MP3/FLAC &amp; <code>.srt</code> subtitles from YouTube, Facebook Reels, Instagram, TikTok, X, and Reddit.</li>
        <li><strong>Shadow DOM Video Overlay:</strong> Host-isolated browser button with active-media scoring, quality picker, and drag repositioning.</li>
        <li><strong>Recursive Site Crawler:</strong> Multi-depth crawler with concurrent <code>HEAD</code> size probing and wildcard filters.</li>
        <li><strong>Smart Link Extractor:</strong> Expand <code>[01-20]</code> ranges or extract &amp; deduplicate URLs from any pasted text block.</li>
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
      <h3>🛡️ Modern UX &amp; Security Suite</h3>
      <ul>
        <li><strong>7 Built-In Themes:</strong> Cyberpunk Cyan, AB Violet, Emerald Matrix, Sunset Orange, Vaporwave Violet, Crimson Turbo, Midnight Slate.</li>
        <li><strong>3-Tab Task Inspector:</strong> View Task Details, Live Speed Curve, and Connection Chunks inline.</li>
        <li><strong>Multi-Select Queue Control:</strong> Bulk Start, Pause, Delete (<code>Ctrl+A</code> / <code>Ctrl+Click</code>), and priority reordering.</li>
        <li><strong>Security &amp; Automation:</strong> Auto SHA-256/MD5 verification, Windows Defender scan, archive auto-unpacker, and sleep prevention.</li>
      </ul>
    </td>
  </tr>
</table>

<details>
<summary><strong>🔌 Additional Power Features (Click to expand)</strong></summary>

- **Universal JSON-RPC & Compatibility**: Exposes endpoints on `:9666` (FalconDM Bridge & Web Remote), `:15151` (AB DM compatibility), and `:6800` (aria2 / Motrix JSON-RPC).
- **Web Remote Dashboard**: Control downloads from your phone or LAN browser at `http://127.0.0.1:9666/remote`.
- **Click'n'Load v2 & cURL Export**: Decrypts `/flash/addcrypted2` links and exports any download as a ready-to-run `curl` command with headers/cookies.
- **RFC 5854 Metalink Support**: Import `.meta4` / `.metalink` files with automatic multi-mirror pooling and hash checks.
- **Notifications & Bots**: Desktop toast alerts, Discord/Telegram webhooks, and an interactive Telegram Remote Bot.
- **Low-Spec Tray Mode**: Launch with `run_falcon_light.bat` or `python main.py --tray` (~15–20 MB RAM, `0.0%` idle CPU).

</details>

---

## 🏗️ Architecture

```mermaid
flowchart LR
    subgraph Sources["Inputs & Integrations"]
        EXT["Browser Extension\n(Shadow DOM Grabber)"]
        CLIP["Clipboard Sniffer"]
        WEB["Web Remote / aria2 RPC\n(:9666 / :6800 / :15151)"]
        GUI["Desktop UI & CLI\n(CustomTkinter)"]
    end

    subgraph Core["FalconDM Core Engine"]
        RES["Host & Link Resolvers\n(GitHub/HF Mirrors, GDrive, arXiv, Legacy)"]
        MEDIA["Media & Torrent Engines\n(yt-dlp, DHT/PEX, Site Crawler)"]
        SCHED["Queue Scheduler & Auto-Speed Optimizer"]
        HTTP["32-Stream HTTP Engine\n(Dynamic Splitter + Stall Auto-Kick)"]
    end

    subgraph Output["Output & Verification"]
        DISK["Zero-Copy Sparse Disk I/O"]
        SEC["SHA-256 / MD5 Verifier\n& Windows Defender Scan"]
    end

    EXT --> WEB
    WEB --> SCHED
    CLIP --> SCHED
    GUI --> SCHED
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

1. Run **`install_extension.bat`** (or open **Tools → Browser Extension Setup** inside FalconDM) to register the Native Messaging Host and copy the extension path.
2. Open **`chrome://extensions`** (or `edge://extensions` / `brave://extensions`).
3. Toggle **Developer mode** **ON** (top-right) — **keep Developer mode ON** so your browser retains the unpacked extension after closing.
4. Click **Load unpacked** (top-left), select the permanent `browser_extension` folder (e.g. `C:\Users\<You>\AppData\Local\Programs\FalconDM\browser_extension`), and press **Enter**.

> **Shortcuts in Browser:** Hold **`Alt` + Click** on any link to bypass FalconDM and download natively. Drag the floating video download button anywhere on the player to reposition it.

---

## ⌨️ Keyboard Shortcuts

| Shortcut | Action | Shortcut | Action |
|---|---|---|---|
| `Ctrl + N` | New Download | `Space` | Quick Look Preview |
| `Ctrl + V` | Paste Clipboard URL | `Delete` | Remove Selected Task(s) |
| `Ctrl + F` | Focus Search Bar | `Alt + Up / Down` | Move Task in Queue |
| `Ctrl + A` | Select All Tasks | `Ctrl + G` | Toggle Mirror Acceleration |

---

## 💻 CLI & Automation

```powershell
# Multi-threaded download (16 connections)
python main.py download "https://example.com/archive.zip" -c 16 -o C:\Downloads

# List active & completed tasks
python main.py list

# Recursive site grabber (depth 2)
python main.py site-grab "https://example.com/files/" -d 2

# Verify file checksum
python main.py hash path\to\file.iso
```

---

## 🛠️ Development & Testing

```powershell
# 1. Clone & install dependencies
git clone https://github.com/rakib015/FalconDM.git
cd FalconDM
pip install -r requirements.txt

# 2. Launch FalconDM
python main.py

# 3. Run the automated test suite (39 tests)
python -m unittest test_features.py
```

<details>
<summary><strong>📁 Project Structure & Build Commands</strong></summary>

```text
FalconDM/
├── main.py                     # Application entry point (GUI & CLI)
├── core/                       # Engine, state, resolvers, media, torrent, bridge, updater
├── gui/                        # CustomTkinter dashboard, floating monitor, dialogs, toasts
├── browser_extension/          # Manifest V3 extension (Shadow DOM grabber + sniffer popup)
├── build_falcondm.spec         # PyInstaller build specification
├── setup.iss                   # Inno Setup 6 Windows installer script
└── test_features.py            # Automated unit test suite
```

**Build Windows Installer & Extension Packages:**
```powershell
python build_extension_packages.py
python -m PyInstaller --clean --noconfirm build_falcondm.spec
# Compile setup.iss using Inno Setup 6 (ISCC.exe)
```

</details>

---

## ❓ FAQ

<details>
<summary><strong>Why did Chrome remove the extension after I closed the browser?</strong></summary>

Chrome requires **Developer mode** to stay **ON** for unpacked extensions, and requires loading from an **extracted permanent folder** (never drag-and-drop the `.zip` file directly onto `chrome://extensions`). Load `C:\Users\<You>\AppData\Local\Programs\FalconDM\browser_extension` via **Load unpacked** and leave Developer mode enabled.
</details>

<details>
<summary><strong>How do I run FalconDM in ultra-lightweight background mode?</strong></summary>

Double-click `run_falcon_light.bat` or run `python main.py --tray`. FalconDM will run in the Windows System Tray using ~15–20 MB RAM and 0.0% idle CPU while keeping browser interception active.
</details>

---

<div align="center">
  <p>If FalconDM saves you time, consider giving the repository a ⭐ on <a href="https://github.com/rakib015/FalconDM">GitHub</a>.</p>
</div>
