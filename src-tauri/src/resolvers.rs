use base64::{engine::general_purpose, Engine as _};
use regex::Regex;
use std::collections::HashSet;

#[derive(Debug, Clone)]
pub struct ResolvedLink {
    pub resolved_url: String,
    pub mirrors: Vec<String>,
}

/// Decodes legacy thunder://, flashget://, and qqdl:// base64 wrapped URLs.
pub fn unpack_wrapped_url(input: &str) -> Option<String> {
    let trimmed = input.trim();
    let (scheme, payload) = trimmed.split_once("://")?;
    let scheme_lower = scheme.to_lowercase();
    if !matches!(scheme_lower.as_str(), "thunder" | "flashget" | "qqdl") {
        return None;
    }
    let clean_payload = payload.split('&').next().unwrap_or("").trim_end_matches('/');
    let pad_len = (4 - (clean_payload.len() % 4)) % 4;
    let padded = format!("{}{}", clean_payload, "=".repeat(pad_len));
    let decoded_bytes = general_purpose::STANDARD.decode(padded).ok()?;
    let decoded = String::from_utf8_lossy(&decoded_bytes).to_string();

    let result = match scheme_lower.as_str() {
        "thunder" => {
            let s = decoded.strip_prefix("AA").unwrap_or(&decoded);
            s.strip_suffix("ZZ").unwrap_or(s).to_string()
        }
        "flashget" => {
            let s = decoded.strip_prefix("[FLASHGET]").unwrap_or(&decoded);
            s.strip_suffix("[FLASHGET]").unwrap_or(s).to_string()
        }
        _ => decoded,
    };

    if result.starts_with("http://") || result.starts_with("https://") || result.starts_with("ftp://") {
        Some(result)
    } else {
        None
    }
}

/// Resolves direct URLs and edge mirror lists for GitHub, HuggingFace, Dropbox, and wrapped links.
pub fn resolve_url(raw_url: &str, github_accel: bool, hf_accel: bool) -> ResolvedLink {
    let base = unpack_wrapped_url(raw_url).unwrap_or_else(|| raw_url.trim().to_string());
    let lower = base.to_lowercase();

    // 1. GitHub release/raw/archive mirror acceleration
    if github_accel
        && (lower.starts_with("https://github.com/") || lower.starts_with("https://raw.githubusercontent.com/"))
        && (lower.contains("/releases/download/")
            || lower.contains("/archive/")
            || lower.contains("/raw/")
            || lower.starts_with("https://raw.githubusercontent.com/"))
    {
        return ResolvedLink {
            resolved_url: format!("https://gh-proxy.com/{}", base),
            mirrors: vec![
                format!("https://ghfast.top/{}", base),
                format!("https://ghproxy.net/{}", base),
                base,
            ],
        };
    }

    // 2. HuggingFace mirror acceleration
    if hf_accel && lower.starts_with("https://huggingface.co/") {
        let mirrored = base.replacen("https://huggingface.co/", "https://hf-mirror.com/", 1);
        return ResolvedLink {
            resolved_url: mirrored,
            mirrors: vec![base],
        };
    }

    // 3. Dropbox direct download
    if lower.contains("dropbox.com/") {
        let direct = if base.contains("dl=0") {
            base.replace("dl=0", "dl=1")
        } else if !base.contains("dl=1") {
            if base.contains('?') {
                format!("{}&dl=1", base)
            } else {
                format!("{}?dl=1", base)
            }
        } else {
            base.clone()
        };
        return ResolvedLink {
            resolved_url: direct,
            mirrors: vec![],
        };
    }

    // 4. arXiv abs -> pdf direct
    if lower.contains("arxiv.org/abs/") {
        let pdf_url = base.replace("/abs/", "/pdf/");
        let final_pdf = if pdf_url.ends_with(".pdf") {
            pdf_url
        } else {
            format!("{}.pdf", pdf_url)
        };
        return ResolvedLink {
            resolved_url: final_pdf,
            mirrors: vec![base],
        };
    }

    ResolvedLink {
        resolved_url: base,
        mirrors: vec![],
    }
}

/// Expands numeric ranges like [01-10] in a URL pattern.
pub fn expand_pattern(pattern: &str) -> Vec<String> {
    let re = Regex::new(r"\[(\d+)-(\d+)\]").unwrap();
    if let Some(caps) = re.captures(pattern) {
        let full = caps.get(0).unwrap();
        let start_str = caps.get(1).unwrap().as_str();
        let end_str = caps.get(2).unwrap().as_str();
        if let (Ok(start), Ok(end)) = (start_str.parse::<usize>(), end_str.parse::<usize>()) {
            let width = if start_str.starts_with('0') { start_str.len() } else { 0 };
            let prefix = &pattern[..full.start()];
            let suffix = &pattern[full.end()..];
            let mut out = Vec::new();
            let range: Vec<usize> = if start <= end {
                (start..=end).collect()
            } else {
                (end..=start).rev().collect()
            };
            for n in range.into_iter().take(500) {
                let num_str = if width > 0 {
                    format!("{:0width$}", n, width = width)
                } else {
                    n.to_string()
                };
                out.extend(expand_pattern(&format!("{}{}{}", prefix, num_str, suffix)));
            }
            return out;
        }
    }
    vec![pattern.to_string()]
}

/// Smart Link Extractor: extracts and deduplicates URLs from arbitrary messy text.
pub fn extract_urls_from_text(text: &str, ext_filter: Option<&str>) -> Vec<String> {
    let re = Regex::new(r#"(?i)(?:https?|ftp|thunder|flashget|qqdl)://[^\s<>"'\])]+|magnet:\?xt=urn:[^\s<>"'\])]+"#).unwrap();
    let mut seen = HashSet::new();
    let mut results = Vec::new();

    let exts: Vec<String> = ext_filter
        .unwrap_or("")
        .split(',')
        .map(|s| s.trim().trim_start_matches('.').to_lowercase())
        .filter(|s| !s.is_empty())
        .collect();

    for m in re.find_iter(text) {
        let cleaned = m.as_str().trim_end_matches(|c| matches!(c, '.' | ',' | ';' | ':' | '!' | '?' | ')')).to_string();
        if cleaned.is_empty() || !seen.insert(cleaned.clone()) {
            continue;
        }
        if !exts.is_empty() {
            let path_part = cleaned.split('?').next().unwrap_or("").split('#').next().unwrap_or("").to_lowercase();
            if !exts.iter().any(|e| path_part.ends_with(&format!(".{}", e))) {
                continue;
            }
        }
        results.push(cleaned);
    }
    results
}
