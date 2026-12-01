import os
import re
import sys
import time
import tempfile
import subprocess
import threading
from dataclasses import dataclass
from typing import Optional, Callable, Tuple
import requests

GITHUB_LATEST_RELEASE_API = "https://api.github.com/repos/rakib015/FalconDM/releases/latest"
GITHUB_RELEASES_PAGE = "https://github.com/rakib015/FalconDM/releases"
USER_AGENT = "FalconDM-AutoUpdater/2.8"


@dataclass
class UpdateInfo:
    has_update: bool = False
    current_version: str = ""
    latest_version: str = ""
    release_name: str = ""
    release_notes: str = ""
    html_url: str = GITHUB_RELEASES_PAGE
    installer_url: str = ""
    installer_name: str = ""
    installer_size: int = 0
    error: str = ""


def parse_version(ver_str: str) -> Tuple[int, ...]:
    """Parses semantic version strings like 'v2.8.3' or '2.10.1' into comparable integer tuples."""
    if not ver_str:
        return (0,)
    nums = re.findall(r"\d+", str(ver_str))
    if not nums:
        return (0,)
    return tuple(int(n) for n in nums)


def is_newer_version(latest: str, current: str) -> bool:
    """Returns True if latest version tuple is strictly greater than current version tuple."""
    l_tup = parse_version(latest)
    c_tup = parse_version(current)
    max_len = max(len(l_tup), len(c_tup))
    l_pad = l_tup + (0,) * (max_len - len(l_tup))
    c_pad = c_tup + (0,) * (max_len - len(c_tup))
    return l_pad > c_pad


def select_installer_asset(assets: list) -> Tuple[str, str, int]:
    """Selects the Windows Setup .exe asset from a GitHub Release assets list."""
    if not assets:
        return "", "", 0
    for asset in assets:
        name = str(asset.get("name", ""))
        if name.lower().endswith(".exe") and "setup" in name.lower():
            return (
                str(asset.get("browser_download_url", "")),
                name,
                int(asset.get("size", 0) or 0),
            )
    for asset in assets:
        name = str(asset.get("name", ""))
        if name.lower().endswith(".exe"):
            return (
                str(asset.get("browser_download_url", "")),
                name,
                int(asset.get("size", 0) or 0),
            )
    return "", "", 0


def parse_release_payload(data: dict, current_version: str) -> UpdateInfo:
    """Converts a GitHub Release JSON payload into an UpdateInfo object."""
    tag = str(data.get("tag_name", "")).strip()
    clean_latest = tag.lstrip("vV")
    clean_current = str(current_version).lstrip("vV")
    inst_url, inst_name, inst_size = select_installer_asset(data.get("assets", []) or [])
    return UpdateInfo(
        has_update=is_newer_version(clean_latest, clean_current),
        current_version=clean_current,
        latest_version=clean_latest,
        release_name=str(data.get("name") or f"FalconDM v{clean_latest}"),
        release_notes=str(data.get("body") or "Bug fixes and performance improvements."),
        html_url=str(data.get("html_url") or GITHUB_RELEASES_PAGE),
        installer_url=inst_url,
        installer_name=inst_name,
        installer_size=inst_size,
    )


def check_for_updates(current_version: Optional[str] = None, timeout: int = 8) -> UpdateInfo:
    """Queries GitHub Releases API to check if a newer FalconDM version is available."""
    if not current_version:
        try:
            from core import __version__
            current_version = __version__
        except Exception:
            current_version = "2.8.3"

    try:
        resp = requests.get(
            GITHUB_LATEST_RELEASE_API,
            headers={
                "Accept": "application/vnd.github.v3+json",
                "User-Agent": USER_AGENT,
            },
            timeout=timeout,
        )
        if resp.status_code != 200:
            return UpdateInfo(
                current_version=current_version,
                error=f"GitHub API returned HTTP {resp.status_code}",
            )
        return parse_release_payload(resp.json(), current_version)
    except Exception as exc:
        return UpdateInfo(
            current_version=current_version,
            error=str(exc),
        )


def download_update_installer(
    installer_url: str,
    filename: str = "FalconDM-Setup-Update.exe",
    progress_cb: Optional[Callable[[int, int, float], None]] = None,
    cancel_event: Optional[threading.Event] = None,
) -> str:
    """
    Downloads the update installer to the system temp directory with progress reporting
    and automatic GitHub mirror fallback if the primary request fails.
    """
    if not installer_url:
        raise ValueError("No installer download URL provided.")

    safe_name = os.path.basename(filename) or "FalconDM-Setup-Update.exe"
    target_path = os.path.join(tempfile.gettempdir(), safe_name)

    candidate_urls = [installer_url]
    if "github.com/" in installer_url:
        candidate_urls.append(f"https://gh-proxy.com/{installer_url}")
        candidate_urls.append(f"https://ghfast.top/{installer_url}")

    last_err: Optional[Exception] = None
    for url in candidate_urls:
        try:
            with requests.get(
                url,
                stream=True,
                headers={"User-Agent": USER_AGENT},
                timeout=20,
            ) as resp:
                resp.raise_for_status()
                total = int(resp.headers.get("Content-Length", 0) or 0)
                downloaded = 0
                t0 = time.time()
                last_tick = t0
                bytes_since_tick = 0

                with open(target_path, "wb") as f:
                    for chunk in resp.iter_content(chunk_size=65536):
                        if cancel_event and cancel_event.is_set():
                            raise InterruptedError("Update download cancelled.")
                        if not chunk:
                            continue
                        f.write(chunk)
                        downloaded += len(chunk)
                        bytes_since_tick += len(chunk)
                        now = time.time()
                        dt = now - last_tick
                        if progress_cb and (dt >= 0.15 or (total > 0 and downloaded >= total)):
                            speed = bytes_since_tick / max(0.05, dt)
                            progress_cb(downloaded, total, speed)
                            last_tick = now
                            bytes_since_tick = 0
                return target_path
        except InterruptedError:
            if os.path.exists(target_path):
                try:
                    os.remove(target_path)
                except OSError:
                    pass
            raise
        except Exception as exc:
            last_err = exc

    raise RuntimeError(f"Failed to download update installer: {last_err}")


def launch_installer_and_exit(
    installer_path: str,
    silent: bool = True,
    exit_callback: Optional[Callable[[], None]] = None,
) -> None:
    """Launches the downloaded Inno Setup installer and exits FalconDM cleanly."""
    if not installer_path or not os.path.isfile(installer_path):
        raise FileNotFoundError(f"Installer not found: {installer_path}")

    cmd = [installer_path]
    if silent and sys.platform == "win32":
        cmd.extend(["/SILENT", "/CLOSEAPPLICATIONS", "/RESTARTAPPLICATIONS"])

    if sys.platform == "win32":
        subprocess.Popen(cmd, close_fds=True)
    else:
        subprocess.Popen(cmd, start_new_session=True)

    if exit_callback:
        exit_callback()
