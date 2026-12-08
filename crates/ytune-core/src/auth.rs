use std::collections::HashMap;
use std::path::{Path, PathBuf};

pub fn parse_cookie_header(raw: &str) -> Result<HashMap<String, String>, String> {
    let mut cookies = HashMap::new();
    for part in raw.split(';').map(str::trim).filter(|part| !part.is_empty()) {
        let (name, value) = part.split_once('=').ok_or_else(|| "cookie entry missing '='".to_string())?;
        let name = name.trim();
        if name.is_empty() {
            return Err("cookie name is empty".into());
        }
        cookies.insert(name.to_string(), value.trim().to_string());
    }
    Ok(cookies)
}

pub fn cookie_path() -> PathBuf {
    #[cfg(target_os = "macos")]
    {
        if let Some(home) = std::env::var_os("HOME") {
            return PathBuf::from(home).join("Library/Application Support/ytmuse/cookie.txt");
        }
    }
    crate::paths::data_dir().join("cookie.txt")
}

pub fn read_cookie_file(path: &Path) -> Result<HashMap<String, String>, String> {
    let raw = std::fs::read_to_string(path).map_err(|e| format!("{}: {e}", path.display()))?;
    parse_cookie_header(&raw)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_cookie_header_and_keeps_last_duplicate() {
        let cookies = parse_cookie_header("SID=old; SAPISID=one; SID=new;").unwrap();
        assert_eq!(cookies.get("SID").map(String::as_str), Some("new"));
        assert_eq!(cookies.get("SAPISID").map(String::as_str), Some("one"));
    }

    #[test]
    fn rejects_cookie_without_separator() {
        assert_eq!(parse_cookie_header("SID"), Err("cookie entry missing '='".into()));
    }
}
