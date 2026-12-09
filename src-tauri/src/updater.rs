use crate::models::UpdateInfo;
use std::fs::File;
use std::io::Write;
use std::process::Command;

const GITHUB_LATEST_API: &str = "https://api.github.com/repos/rakib015/FalconDM/releases/latest";

fn parse_ver(s: &str) -> Vec<u32> {
    s.trim_start_matches(|c: char| !c.is_ascii_digit())
        .split('.')
        .filter_map(|p| p.chars().take_while(|c| c.is_ascii_digit()).collect::<String>().parse::<u32>().ok())
        .collect()
}

pub fn is_newer(latest: &str, current: &str) -> bool {
    let mut l = parse_ver(latest);
    let mut c = parse_ver(current);
    let max_len = l.len().max(c.len());
    l.resize(max_len, 0);
    c.resize(max_len, 0);
    l > c
}

pub async fn check_for_updates() -> UpdateInfo {
    let current = env!("CARGO_PKG_VERSION").to_string();
    let client = reqwest::Client::builder()
        .user_agent("FalconDM-v3-Updater")
        .build()
        .unwrap_or_else(|_| reqwest::Client::new());

    match client
        .get(GITHUB_LATEST_API)
        .header("Accept", "application/vnd.github.v3+json")
        .send()
        .await
    {
        Ok(resp) if resp.status().is_success() => {
            if let Ok(json) = resp.json::<serde_json::Value>().await {
                let tag = json["tag_name"].as_str().unwrap_or("").trim_start_matches(['v', 'V']).to_string();
                let mut inst_url = String::new();
                let mut inst_name = String::new();
                let mut inst_size = 0u64;

                if let Some(assets) = json["assets"].as_array() {
                    for a in assets {
                        let name = a["name"].as_str().unwrap_or("");
                        if name.to_lowercase().ends_with(".exe") {
                            inst_url = a["browser_download_url"].as_str().unwrap_or("").to_string();
                            inst_name = name.to_string();
                            inst_size = a["size"].as_u64().unwrap_or(0);
                            if name.to_lowercase().contains("setup") {
                                break;
                            }
                        }
                    }
                }

                return UpdateInfo {
                    has_update: is_newer(&tag, &current),
                    current_version: current,
                    latest_version: tag.clone(),
                    release_name: json["name"].as_str().unwrap_or(&format!("FalconDM v{}", tag)).to_string(),
                    release_notes: json["body"].as_str().unwrap_or("").to_string(),
                    html_url: json["html_url"].as_str().unwrap_or("https://github.com/rakib015/FalconDM/releases").to_string(),
                    installer_url: inst_url,
                    installer_name: inst_name,
                    installer_size: inst_size,
                    error: String::new(),
                };
            }
        }
        Ok(resp) => {
            return UpdateInfo {
                has_update: false,
                current_version: current,
                latest_version: String::new(),
                release_name: String::new(),
                release_notes: String::new(),
                html_url: String::new(),
                installer_url: String::new(),
                installer_name: String::new(),
                installer_size: 0,
                error: format!("GitHub API HTTP {}", resp.status()),
            };
        }
        Err(e) => {
            return UpdateInfo {
                has_update: false,
                current_version: current,
                latest_version: String::new(),
                release_name: String::new(),
                release_notes: String::new(),
                html_url: String::new(),
                installer_url: String::new(),
                installer_name: String::new(),
                installer_size: 0,
                error: e.to_string(),
            };
        }
    }

    UpdateInfo {
        has_update: false,
        current_version: current,
        latest_version: String::new(),
        release_name: String::new(),
        release_notes: String::new(),
        html_url: String::new(),
        installer_url: String::new(),
        installer_name: String::new(),
        installer_size: 0,
        error: "Failed to parse release payload".to_string(),
    }
}

pub async fn download_and_install(url: String, filename: String) -> Result<(), String> {
    let client = reqwest::Client::builder()
        .user_agent("FalconDM-v3-Updater")
        .timeout(std::time::Duration::from_secs(120))
        .build()
        .map_err(|e| e.to_string())?;
    let resp = client
        .get(&url)
        .send()
        .await
        .map_err(|e| e.to_string())?;
    if !resp.status().is_success() {
        return Err(format!("Updater download failed with HTTP {}", resp.status()));
    }
    let bytes = resp
        .bytes()
        .await
        .map_err(|e| e.to_string())?;

    let safe_name = std::path::Path::new(&filename)
        .file_name()
        .and_then(|n| n.to_str())
        .filter(|n| !n.is_empty())
        .unwrap_or("FalconDM-Update.exe");
    let path = std::env::temp_dir().join(safe_name);
    let mut f = File::create(&path).map_err(|e| e.to_string())?;
    f.write_all(&bytes).map_err(|e| e.to_string())?;

    Command::new(&path)
        .args(["/S"])
        .spawn()
        .map_err(|e| e.to_string())?;

    Ok(())
}
