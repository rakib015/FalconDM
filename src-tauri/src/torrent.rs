use crate::models::{TorrentFileEntry, TorrentProbeResult};
use serde_json::{json, Value};
use std::collections::HashSet;
use std::net::TcpListener;
use std::path::Path;
use std::process::Stdio;
use std::time::Duration;
use tokio::process::{Child, Command};
use uuid::Uuid;

#[derive(Debug, Clone, PartialEq)]
pub enum BVal {
    Int(i64),
    Bytes(Vec<u8>),
    List(Vec<BVal>),
    Dict(Vec<(Vec<u8>, BVal)>),
}

impl BVal {
    pub fn dict_get(&self, key: &[u8]) -> Option<&BVal> {
        match self {
            BVal::Dict(entries) => entries.iter().find(|(k, _)| k.as_slice() == key).map(|(_, v)| v),
            _ => None,
        }
    }

    pub fn as_str(&self) -> Option<String> {
        match self {
            BVal::Bytes(b) => Some(String::from_utf8_lossy(b).to_string()),
            _ => None,
        }
    }

    pub fn as_i64(&self) -> Option<i64> {
        match self {
            BVal::Int(n) => Some(*n),
            _ => None,
        }
    }

    pub fn as_list(&self) -> Option<&[BVal]> {
        match self {
            BVal::List(l) => Some(l.as_slice()),
            _ => None,
        }
    }
}

fn decode_bencode_at(data: &[u8], pos: &mut usize, depth: usize) -> Result<BVal, String> {
    if depth > 64 {
        return Err("Bencode nesting limit exceeded".to_string());
    }
    if *pos >= data.len() {
        return Err("Unexpected end of bencode stream".to_string());
    }

    match data[*pos] {
        b'i' => {
            *pos += 1;
            let start = *pos;
            while *pos < data.len() && data[*pos] != b'e' {
                *pos += 1;
            }
            if *pos >= data.len() {
                return Err("Unterminated bencode integer".to_string());
            }
            let raw = std::str::from_utf8(&data[start..*pos]).map_err(|_| "Invalid UTF-8 integer")?;
            let val = raw.parse::<i64>().map_err(|_| format!("Invalid integer: {}", raw))?;
            *pos += 1;
            Ok(BVal::Int(val))
        }
        b'l' => {
            *pos += 1;
            let mut items = Vec::new();
            while *pos < data.len() && data[*pos] != b'e' {
                items.push(decode_bencode_at(data, pos, depth + 1)?);
            }
            if *pos >= data.len() {
                return Err("Unterminated bencode list".to_string());
            }
            *pos += 1;
            Ok(BVal::List(items))
        }
        b'd' => {
            *pos += 1;
            let mut entries = Vec::new();
            while *pos < data.len() && data[*pos] != b'e' {
                let key = match decode_bencode_at(data, pos, depth + 1)? {
                    BVal::Bytes(b) => b,
                    _ => return Err("Bencode dictionary key must be a byte string".to_string()),
                };
                let val = decode_bencode_at(data, pos, depth + 1)?;
                entries.push((key, val));
            }
            if *pos >= data.len() {
                return Err("Unterminated bencode dictionary".to_string());
            }
            *pos += 1;
            Ok(BVal::Dict(entries))
        }
        b'0'..=b'9' => {
            let start = *pos;
            while *pos < data.len() && data[*pos].is_ascii_digit() {
                *pos += 1;
            }
            if *pos >= data.len() || data[*pos] != b':' {
                return Err("Invalid bencode string length".to_string());
            }
            let len_str = std::str::from_utf8(&data[start..*pos]).map_err(|_| "Invalid UTF-8 length")?;
            let len = len_str.parse::<usize>().map_err(|_| "Invalid string length")?;
            *pos += 1;
            let end = pos.checked_add(len).ok_or_else(|| "Bencode string length overflow".to_string())?;
            if end > data.len() {
                return Err("Truncated bencode byte string".to_string());
            }
            let bytes = data[*pos..end].to_vec();
            *pos = end;
            Ok(BVal::Bytes(bytes))
        }
        other => Err(format!("Unexpected bencode byte: 0x{:02x}", other)),
    }
}

pub fn decode_bencode(data: &[u8]) -> Result<BVal, String> {
    if data.is_empty() {
        return Err("Empty torrent data".to_string());
    }
    let mut pos = 0;
    decode_bencode_at(data, &mut pos, 0)
}

pub fn parse_torrent_bytes(bytes: &[u8]) -> Result<TorrentProbeResult, String> {
    let root = decode_bencode(bytes)?;
    let info = root
        .dict_get(b"info")
        .ok_or_else(|| "Missing 'info' dictionary in .torrent file".to_string())?;

    let name = info
        .dict_get(b"name.utf-8")
        .and_then(|v| v.as_str())
        .or_else(|| info.dict_get(b"name").and_then(|v| v.as_str()))
        .unwrap_or_else(|| "Torrent Download".to_string());

    let mut trackers = Vec::new();
    let mut seen_tr = HashSet::new();
    if let Some(ann) = root.dict_get(b"announce").and_then(|v| v.as_str()) {
        let tr = ann.trim().to_string();
        if !tr.is_empty() && seen_tr.insert(tr.clone()) {
            trackers.push(tr);
        }
    }
    if let Some(tiers) = root.dict_get(b"announce-list").and_then(|v| v.as_list()) {
        for tier in tiers {
            if let Some(urls) = tier.as_list() {
                for u in urls {
                    if let Some(s) = u.as_str() {
                        let tr = s.trim().to_string();
                        if !tr.is_empty() && seen_tr.insert(tr.clone()) {
                            trackers.push(tr);
                        }
                    }
                }
            }
        }
    }

    let mut files = Vec::new();
    let mut total_size: u64 = 0;

    if let Some(file_list) = info.dict_get(b"files").and_then(|v| v.as_list()) {
        for (idx, item) in file_list.iter().enumerate() {
            let size = item
                .dict_get(b"length")
                .and_then(|v| v.as_i64())
                .map(|n| n.max(0) as u64)
                .unwrap_or(0);
            let parts = item
                .dict_get(b"path.utf-8")
                .and_then(|v| v.as_list())
                .or_else(|| item.dict_get(b"path").and_then(|v| v.as_list()))
                .map(|list| {
                    list.iter()
                        .filter_map(|p| p.as_str())
                        .collect::<Vec<_>>()
                        .join("/")
                })
                .unwrap_or_else(|| format!("file_{}", idx + 1));
            total_size = total_size.saturating_add(size);
            files.push(TorrentFileEntry {
                index: idx + 1,
                path: parts,
                size,
            });
        }
    } else if let Some(len) = info.dict_get(b"length").and_then(|v| v.as_i64()) {
        let size = len.max(0) as u64;
        total_size = size;
        files.push(TorrentFileEntry {
            index: 1,
            path: name.clone(),
            size,
        });
    } else {
        return Err("Invalid torrent info: neither 'files' nor 'length' present".to_string());
    }

    let is_multi_file = files.len() > 1;
    Ok(TorrentProbeResult {
        name,
        info_hash: String::new(),
        total_size,
        files,
        trackers,
        is_multi_file,
        torrent_path: None,
        error: String::new(),
    })
}

pub fn parse_magnet_uri(uri: &str) -> TorrentProbeResult {
    let mut name = String::new();
    let mut info_hash = String::new();
    let mut trackers = Vec::new();
    let mut seen_tr = HashSet::new();

    if let Ok(parsed) = url::Url::parse(uri.trim()) {
        for (k, v) in parsed.query_pairs() {
            match k.as_ref() {
                "dn" if name.is_empty() => {
                    let cleaned = v.trim().to_string();
                    if !cleaned.is_empty() {
                        name = cleaned;
                    }
                }
                "xt" if info_hash.is_empty() => {
                    let lower = v.to_lowercase();
                    if let Some(rest) = lower.strip_prefix("urn:btih:") {
                        info_hash = rest.trim().to_string();
                    } else if let Some(rest) = lower.strip_prefix("urn:btmh:1220") {
                        info_hash = rest.trim().to_string();
                    }
                }
                "tr" => {
                    let tr = v.trim().to_string();
                    if !tr.is_empty() && seen_tr.insert(tr.clone()) {
                        trackers.push(tr);
                    }
                }
                _ => {}
            }
        }
    }

    if name.is_empty() {
        name = if !info_hash.is_empty() {
            format!("Magnet ({})", info_hash.chars().take(12).collect::<String>())
        } else {
            "Magnet Download".to_string()
        };
    }

    TorrentProbeResult {
        name,
        info_hash,
        total_size: 0,
        files: Vec::new(),
        trackers,
        is_multi_file: false,
        torrent_path: None,
        error: String::new(),
    }
}

pub fn format_select_file_arg(selected: &[usize]) -> Option<String> {
    let mut unique: Vec<usize> = selected.iter().copied().filter(|&n| n > 0).collect();
    if unique.is_empty() {
        return None;
    }
    unique.sort_unstable();
    unique.dedup();
    Some(
        unique
            .into_iter()
            .map(|n| n.to_string())
            .collect::<Vec<_>>()
            .join(","),
    )
}

fn find_free_rpc_port(start: u16) -> u16 {
    for port in start..start.saturating_add(100) {
        if TcpListener::bind(("127.0.0.1", port)).is_ok() {
            return port;
        }
    }
    start
}

pub struct Aria2Daemon {
    pub child: Child,
    pub port: u16,
    pub secret: String,
}

impl Aria2Daemon {
    pub async fn spawn_on_demand(
        aria2c_bin: &Path,
        data_dir: &Path,
        client: &reqwest::Client,
    ) -> Result<Self, String> {
        let port = find_free_rpc_port(16800);
        let secret = Uuid::new_v4().simple().to_string();
        let dht_file = data_dir.join("dht.dat");
        if let Some(parent) = dht_file.parent() {
            let _ = std::fs::create_dir_all(parent);
        }

        let mut cmd = Command::new(aria2c_bin);
        cmd.args([
            "--enable-rpc=true",
            &format!("--rpc-listen-port={}", port),
            "--rpc-listen-all=false",
            &format!("--rpc-secret={}", secret),
            "--enable-dht=true",
            "--enable-peer-exchange=true",
            "--bt-enable-lpd=true",
            "--follow-torrent=true",
            "--file-allocation=trunc",
            "--allow-overwrite=true",
            "--summary-interval=0",
            "--console-log-level=warn",
            &format!("--dht-file-path={}", dht_file.to_string_lossy()),
        ])
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null());

        #[cfg(windows)]
        {
            const CREATE_NO_WINDOW: u32 = 0x08000000;
            cmd.creation_flags(CREATE_NO_WINDOW);
        }

        let child = cmd
            .spawn()
            .map_err(|e| format!("Failed to start aria2c.exe: {}", e))?;

        let mut daemon = Self {
            child,
            port,
            secret,
        };

        for _ in 0..25 {
            if let Ok(Some(status)) = daemon.child.try_wait() {
                return Err(format!("aria2c exited early with status {}", status));
            }
            if daemon.rpc_call(client, "aria2.getVersion", json!([])).await.is_ok() {
                return Ok(daemon);
            }
            tokio::time::sleep(Duration::from_millis(200)).await;
        }

        let _ = daemon.child.kill().await;
        Err("Timed out waiting for aria2c RPC server to respond".to_string())
    }

    pub async fn rpc_call(
        &self,
        client: &reqwest::Client,
        method: &str,
        params: Value,
    ) -> Result<Value, String> {
        let mut rpc_params = vec![json!(format!("token:{}", self.secret))];
        if let Some(arr) = params.as_array() {
            rpc_params.extend(arr.iter().cloned());
        } else {
            rpc_params.push(params);
        }
        let body = json!({
            "jsonrpc": "2.0",
            "id": "falcondm",
            "method": method,
            "params": rpc_params,
        });
        let endpoint = format!("http://127.0.0.1:{}/jsonrpc", self.port);
        let resp = client
            .post(&endpoint)
            .json(&body)
            .timeout(Duration::from_secs(6))
            .send()
            .await
            .map_err(|e| format!("aria2 RPC connection error: {}", e))?;

        let status = resp.status();
        let val: Value = resp
            .json()
            .await
            .map_err(|e| format!("aria2 RPC invalid JSON ({}): {}", status, e))?;

        if let Some(err) = val.get("error") {
            if !err.is_null() {
                let msg = err["message"].as_str().unwrap_or("aria2 RPC error");
                return Err(msg.to_string());
            }
        }
        Ok(val["result"].clone())
    }

    pub async fn shutdown(&mut self, client: &reqwest::Client) {
        let _ = tokio::time::timeout(
            Duration::from_secs(1),
            self.rpc_call(client, "aria2.forceShutdown", json!([])),
        )
        .await;
        let _ = self.child.kill().await;
        let _ = tokio::time::timeout(Duration::from_secs(1), self.child.wait()).await;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn b_str(s: &str) -> Vec<u8> {
        format!("{}:{}", s.len(), s).into_bytes()
    }

    #[test]
    fn test_parse_single_file_torrent() {
        let mut raw = Vec::new();
        raw.extend_from_slice(b"d");
        raw.extend_from_slice(&b_str("announce"));
        raw.extend_from_slice(&b_str("udp://tracker.example.org:6969/announce"));
        raw.extend_from_slice(&b_str("info"));
        raw.extend_from_slice(b"d");
        raw.extend_from_slice(&b_str("length"));
        raw.extend_from_slice(b"i1048576e");
        raw.extend_from_slice(&b_str("name"));
        raw.extend_from_slice(&b_str("ubuntu-mini.iso"));
        raw.extend_from_slice(b"ee");

        let parsed = parse_torrent_bytes(&raw).expect("single torrent should parse");
        assert_eq!(parsed.name, "ubuntu-mini.iso");
        assert_eq!(parsed.total_size, 1_048_576);
        assert!(!parsed.is_multi_file);
        assert_eq!(parsed.files.len(), 1);
        assert_eq!(parsed.files[0].index, 1);
        assert_eq!(parsed.files[0].path, "ubuntu-mini.iso");
        assert_eq!(parsed.trackers, vec!["udp://tracker.example.org:6969/announce"]);
    }

    #[test]
    fn test_parse_multi_file_torrent() {
        let mut raw = Vec::new();
        raw.extend_from_slice(b"d");
        raw.extend_from_slice(&b_str("announce-list"));
        raw.extend_from_slice(b"ll");
        raw.extend_from_slice(&b_str("https://t1.org/ann"));
        raw.extend_from_slice(b"el");
        raw.extend_from_slice(&b_str("udp://t2.org:80"));
        raw.extend_from_slice(b"ee");
        raw.extend_from_slice(&b_str("info"));
        raw.extend_from_slice(b"d");
        raw.extend_from_slice(&b_str("files"));
        raw.extend_from_slice(b"ld");
        raw.extend_from_slice(&b_str("length"));
        raw.extend_from_slice(b"i1000e");
        raw.extend_from_slice(&b_str("path"));
        raw.extend_from_slice(b"l");
        raw.extend_from_slice(&b_str("docs"));
        raw.extend_from_slice(&b_str("readme.txt"));
        raw.extend_from_slice(b"ee");
        raw.extend_from_slice(b"d");
        raw.extend_from_slice(&b_str("length"));
        raw.extend_from_slice(b"i2500e");
        raw.extend_from_slice(&b_str("path"));
        raw.extend_from_slice(b"l");
        raw.extend_from_slice(&b_str("video.mp4"));
        raw.extend_from_slice(b"ee");
        raw.extend_from_slice(b"e");
        raw.extend_from_slice(&b_str("name"));
        raw.extend_from_slice(&b_str("SamplePack"));
        raw.extend_from_slice(b"ee");

        let parsed = parse_torrent_bytes(&raw).expect("multi torrent should parse");
        assert_eq!(parsed.name, "SamplePack");
        assert_eq!(parsed.total_size, 3500);
        assert!(parsed.is_multi_file);
        assert_eq!(parsed.files.len(), 2);
        assert_eq!(parsed.files[0].index, 1);
        assert_eq!(parsed.files[0].path, "docs/readme.txt");
        assert_eq!(parsed.files[1].index, 2);
        assert_eq!(parsed.files[1].path, "video.mp4");
        assert_eq!(parsed.trackers.len(), 2);
    }

    #[test]
    fn test_invalid_bencode_rejected() {
        assert!(parse_torrent_bytes(b"").is_err());
        assert!(parse_torrent_bytes(b"d4:infod4:name3:abc").is_err());
        assert!(parse_torrent_bytes(b"d4:name3:abce").is_err());
        assert!(parse_torrent_bytes(b"d4:info5:helloeee").is_err());
    }

    #[test]
    fn test_parse_magnet_uri() {
        let uri = "magnet:?xt=urn:btih:0123456789ABCDEF0123456789ABCDEF01234567&dn=Big%20Buck%20Bunny&tr=udp%3A%2F%2Ftracker.opentrackr.org%3A1337%2Fannounce&tr=https%3A%2F%2Ft.example.org%2Fann";
        let res = parse_magnet_uri(uri);
        assert_eq!(res.name, "Big Buck Bunny");
        assert_eq!(res.info_hash, "0123456789abcdef0123456789abcdef01234567");
        assert_eq!(res.trackers.len(), 2);
        assert!(res.error.is_empty());
    }

    #[test]
    fn test_format_select_file_arg() {
        assert_eq!(format_select_file_arg(&[]), None);
        assert_eq!(format_select_file_arg(&[0]), None);
        assert_eq!(format_select_file_arg(&[3, 1, 3, 2, 0]), Some("1,2,3".to_string()));
    }
}
