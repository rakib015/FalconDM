<div align="center">
  <img src="assets/logo.png" alt="FalconDM Logo" width="140"/>
  <h1>FalconDM</h1>
  <p><strong>A free, open-source download manager for Windows. It's faster than your browser and handles files, videos, and torrents in one place.</strong></p>
  <p>Think of it as a free <strong>Internet Download Manager (IDM)</strong> alternative, built in Rust.</p>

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
    <img src="https://img.shields.io/badge/Windows-10%20%2F%2011%20(x64)-0078D4?style=for-the-badge&logo=windows&logoColor=white" alt="Windows 10 / 11"/>
    <img src="https://img.shields.io/badge/Price-Free%20Forever-22c55e?style=for-the-badge" alt="Free"/>
  </p>

  <p>
    <a href="https://github.com/rakib015/FalconDM/releases/latest"><strong>⬇️ Download for Windows</strong></a> •
    <a href="#-what-is-falcondm">What is it?</a> •
    <a href="#-get-started-in-3-steps">Get Started</a> •
    <a href="#-what-it-can-do">Features</a> •
    <a href="#-faq">FAQ</a> •
    <a href="#-for-developers">Developers</a>
  </p>
</div>

<div align="center">
  <img src="assets/ui_preview.png" alt="FalconDM dashboard" width="92%"/>
</div>

---

## 🦅 What is FalconDM?

When you download something in your browser, it usually uses **one connection**. That's why big files are slow, and why a failed download often has to start over from zero.

**FalconDM** fixes that. It sits quietly in your Windows System Tray. When you click a download in your browser, FalconDM takes over and:

1. **Splits the file into up to 32 parts** and downloads them at the same time, so it's much faster.
2. **Resumes** if your internet drops, instead of restarting.
3. **Grabs videos and music** from YouTube, Facebook, and 1,000+ other sites, in the quality you choose.
4. **Downloads torrents and magnet links**, with no extra software needed.

It's **100% free**, has **no ads**, and doesn't need an account.

### Who is it for?

- 🎬 **Anyone who saves videos**, such as YouTube, Facebook Reels, playlists, music, and subtitles.
- 📦 **People who download big files**, such as games, software, ISOs, movies, and AI models.
- 🌐 **People with slow or unstable internet** who need fast, resumable downloads.
- 💸 **IDM users** who want the same experience without paying.

---

## 🚀 Get Started in 3 Steps

**1. Install FalconDM**
Download and run **[`FalconDM-Setup-v3.4.0.exe`](https://github.com/rakib015/FalconDM/releases/latest)**. Everything it needs is already included.

**2. Connect your browser (one time only)**
- Open the FalconDM install folder and run **`install_extension.bat`**. It detects Brave, Chrome, or Edge and opens the extensions page for you.
- Turn **Developer mode ON**, click **Load unpacked**, press **Ctrl + V**, then **Enter**.
- Keep Developer mode **ON**, otherwise the browser removes the extension when it restarts.

**3. Download anything**
- Click any download link or button in your browser, and FalconDM pops up and asks where to save it.
- On a video page, use the **FalconDM button** on the video to pick a quality.
- Or paste a link into FalconDM's **Drop & Grab** bar, or drag links or `.txt` lists onto the window.

> 💡 **Tip:** Hold **Alt** while clicking a link if you want the browser to download it normally instead.

---

## ✨ What It Can Do

<table>
  <tr>
    <td width="50%" valign="top">
      <h3>⚡ Faster, more reliable downloads</h3>
      <ul>
        <li><strong>Up to 32 connections per file</strong> to download at full speed.</li>
        <li><strong>Auto-resume and auto-retry</strong> when your internet drops or the server hiccups.</li>
        <li><strong>Replace an expired link</strong> mid-download and keep the progress you already have.</li>
        <li><strong>Checks disk space first</strong>, so big downloads don't fail halfway.</li>
      </ul>
    </td>
    <td width="50%" valign="top">
      <h3>🎬 Videos and music from 1,000+ sites</h3>
      <ul>
        <li>YouTube, Facebook, Instagram, TikTok, X, and many more, powered by <code>yt-dlp</code>.</li>
        <li>Choose quality, or save as <strong>MP4, MKV, MP3, or M4A</strong>.</li>
        <li>Download <strong>whole playlists</strong>, or just the items you pick.</li>
        <li>Save <strong>subtitles</strong>, embed <strong>cover art</strong> and chapters, pick the <strong>audio language</strong>, or <strong>cut a clip</strong> by start and end time.</li>
        <li>Correct filenames in <strong>any language</strong>, including Bangla, Hindi, Arabic, Chinese, and more.</li>
      </ul>
    </td>
  </tr>
  <tr>
    <td width="50%" valign="top">
      <h3>🧲 Torrents and magnet links</h3>
      <ul>
        <li>Open <code>magnet:</code> links and <code>.torrent</code> files directly.</li>
        <li><strong>Choose which files</strong> to download from a torrent.</li>
        <li>See live peers, seeders, and upload speed.</li>
        <li>Set a seeding limit, or stop seeding right after it finishes.</li>
      </ul>
    </td>
    <td width="50%" valign="top">
      <h3>🗂️ Stay organized automatically</h3>
      <ul>
        <li>Files are sorted into <strong>Video, Audio, Programs, Archives, and Documents</strong>.</li>
        <li>Optional <strong>auto-folder by page title</strong> and <strong>auto-extract</strong> for <code>.zip</code> files.</li>
        <li><strong>Queue limits, speed limits, and a scheduler</strong> (for example, download only at night).</li>
        <li>Shut down or sleep the PC <strong>when all downloads finish</strong>.</li>
        <li><strong>Clipboard monitor</strong> picks up links you copy.</li>
      </ul>
    </td>
  </tr>
  <tr>
    <td width="50%" valign="top">
      <h3>☁️ Smart link handling</h3>
      <ul>
        <li>Direct downloads from <strong>Google Drive, Dropbox, MediaFire, PixelDrain, and arXiv</strong>.</li>
        <li>Faster <strong>GitHub and HuggingFace</strong> downloads through mirror servers.</li>
        <li>Proxy support (HTTP and SOCKS5) and per-site rules.</li>
        <li>Verify files with <strong>MD5 or SHA-256</strong> checksums.</li>
      </ul>
    </td>
    <td width="50%" valign="top">
      <h3>🪶 Light and easy to use</h3>
      <ul>
        <li>Runs in the <strong>System Tray using very little RAM</strong> when idle.</li>
        <li>Clean modern design with <strong>Dark and Light</strong> themes.</li>
        <li>Open Settings with the sidebar button, the toolbar, <code>Ctrl+,</code>, or the tray menu.</li>
        <li>Built-in <strong>media converter</strong> (MP4, MKV, MP3, WAV, GIF).</li>
        <li><strong>Web Remote</strong>: control your downloads from your phone on the same Wi-Fi.</li>
      </ul>
    </td>
  </tr>
</table>

---

## 📊 FalconDM vs IDM

| | Internet Download Manager | **FalconDM** |
|---|---|---|
| **Price** | Paid (trial only) | **Free forever** |
| **Open source** | ❌ | ✅ |
| **Multi-connection speed boost** | ✅ | ✅ (up to 32) |
| **Video downloads** | Basic capture | **1,000+ sites, playlists, subtitles, and clips** |
| **Torrents and magnet links** | ❌ | ✅ |
| **GitHub and HuggingFace mirrors** | ❌ | ✅ |
| **Checksum verify and media converter** | ❌ | ✅ |
| **Modern UI with Dark mode** | ❌ | ✅ |

---

## ⬇️ Downloads

| File | What it's for |
|---|---|
| [**`FalconDM-Setup-v3.4.0.exe`**](https://github.com/rakib015/FalconDM/releases/latest) | ✅ **Recommended.** Normal Windows installer. |
| [**`FalconDM-Portable-v3.4.0-x64.zip`**](https://github.com/rakib015/FalconDM/releases/latest) | No installation. Unzip and run, including from a USB drive. |
| [**`FalconDM-Chrome-WebStore-v3.4.0.zip`**](https://github.com/rakib015/FalconDM/releases/latest) | Browser extension for Chrome, Brave, Edge, Opera, Vivaldi, and Arc. |
| [**`FalconDM-Firefox-AMO-v3.4.0.zip`**](https://github.com/rakib015/FalconDM/releases/latest) | Browser extension for Firefox. |

**Requirements:** Windows 10 or 11 (64-bit). You don't need to install Python, FFmpeg, or anything else; it's all bundled.

---

## 🆕 What's New in v3.4.0

- **Automatic login-cookie retry for videos:** When a video requires you to be signed in (such as private or member-only Facebook/Instagram/YouTube clips), FalconDM automatically retries once using the browser session cookies sent by the extension, then immediately deletes the temporary cookie file.
- **Plain-language media errors:** Raw `yt-dlp` errors for sign-in requirements, region blocks, unavailable videos, 403/404 responses, disk space, and connection failures are translated into clear, actionable messages.
- **Automatic `yt-dlp` background updates:** When update checks are enabled, FalconDM quietly checks every 3 days while idle and updates `yt-dlp.exe` automatically so sites like YouTube and Facebook keep working without manual repairs.

See all versions on the [Releases page](https://github.com/rakib015/FalconDM/releases).

---

## ❓ FAQ

<details>
<summary><strong>Is FalconDM really free? Is it safe?</strong></summary>

Yes. It's completely free and open source, with no ads, no account, and no tracking. All of the code is public in this repository, so anyone can check it.
</details>

<details>
<summary><strong>My browser removed the extension after I closed it. Why?</strong></summary>

Chrome, Brave, and Edge only keep manually loaded extensions while **Developer mode is ON**. Run `install_extension.bat` again, turn on Developer mode, load the folder `C:\Users\<You>\AppData\Local\Programs\FalconDM\browser_extension`, and **leave Developer mode on**. Don't load the `.zip` file directly.
</details>

<details>
<summary><strong>I clicked download but FalconDM didn't pop up.</strong></summary>

1. Make sure FalconDM is running (look for the falcon icon in the System Tray).
2. Make sure the FalconDM extension is enabled in your browser.
3. Turn off other download manager extensions (IDM, AB Download Manager, and so on), because they can grab the download first.
</details>

<details>
<summary><strong>Antivirus removed yt-dlp or FFmpeg. What do I do?</strong></summary>

Open **Settings → Media Engine → Repair**. FalconDM re-downloads the missing tools automatically.
</details>

<details>
<summary><strong>Does it slow down my PC?</strong></summary>

No. When the window is closed, FalconDM keeps only its small background engine running in the tray. The interface and the torrent engine start only when you need them.
</details>

---

## 👩‍💻 For Developers

<details>
<summary><strong>Tech stack, architecture, and build instructions (click to expand)</strong></summary>

### Tech stack
- **Core engine:** Rust (`tokio` + `reqwest`). Multi-stream byte-range downloads with retries and direct-offset disk writes.
- **Desktop app:** Tauri v2 with a React and TypeScript UI.
- **Media:** bundled `yt-dlp` and `ffmpeg`. **Torrents:** bundled `aria2c`, started only when needed.
- **Browser extension:** Manifest V3 (Chromium and Firefox).

### How it fits together

```mermaid
flowchart LR
    EXT["Browser Extension"] --> BRIDGE["Local Bridge :9666"]
    UI["Desktop UI (Tauri + React)"] --> MGR
    BRIDGE --> MGR["Download Manager (Rust)"]
    MGR --> HTTP["32-Stream HTTP Engine"]
    MGR --> MEDIA["yt-dlp + FFmpeg"]
    MGR --> TOR["aria2c (Torrents)"]
    HTTP --> DISK["Your Downloads Folder"]
    MEDIA --> DISK
    TOR --> DISK
```

### Local APIs
| Endpoint | Purpose |
|---|---|
| `GET http://127.0.0.1:9666/ping` | Check that FalconDM is running |
| `GET http://127.0.0.1:9666/tasks` | List downloads |
| `POST http://127.0.0.1:9666/download` | Send a URL to FalconDM (`{ "url": "..." }`) |
| `POST http://127.0.0.1:6800/jsonrpc` | Aria2-compatible JSON-RPC (`aria2.addUri`, `tellActive`, `pause`, ...) |

### Build from source
Requirements: **Rust (stable)**, **Node.js 20+** with **pnpm**, and **Inno Setup 6** (only needed to build the installer).

```powershell
git clone https://github.com/rakib015/FalconDM.git
cd FalconDM
pnpm --dir ui install
pnpm --dir ui build

# Tests
cargo test --manifest-path src-tauri/Cargo.toml --lib
python -m unittest test_features.py

# Release build
cargo build --manifest-path src-tauri/Cargo.toml --release --features tauri/custom-protocol
```

### Project structure
```text
FalconDM/
├── src-tauri/          # Rust engine, local bridge, torrent + media integration
├── ui/                 # React + TypeScript desktop interface
├── browser_extension/  # Chrome / Firefox extension
├── assets/             # Logo, icons, screenshots
├── setup.iss           # Windows installer script (Inno Setup)
└── test_features.py    # Python test suite
```

</details>

---

<div align="center">
  <a href="https://github.com/rakib015">
    <img src="assets/github_avatar.png" alt="MOTAVAI" width="72" style="border-radius: 50%;"/>
  </a>
  <h3>Made by MOTAVAI</h3>
  <p><a href="https://github.com/rakib015"><strong>github.com/rakib015</strong></a></p>
  <p>If FalconDM saves you time, please give it a ⭐. It helps other people find it.</p>
</div>
