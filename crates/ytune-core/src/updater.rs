// Update check / install, same contract as YTune Lite (tauri-plugin-updater): a `latest.json` on a
// GitHub release, an NSIS installer signed with minisign (the format `tauri signer` / `cargo packager
// signer` produce). Flow: check -> "Versão X disponível" -> on the user's click download to %TEMP%,
// verify the signature against the public key compiled in, run the installer in passive mode, quit.
//
// latest.json:
//   { "version": "0.2.0", "notes": "...", "pub_date": "...",
//     "platforms": { "windows-x86_64": { "url": "https://.../ytune-lite_0.2.0_x64-setup.exe",
//                                         "signature": "<conteúdo do .sig>" } } }
//
// The public key is NOT in the source: set YTUNE_UPDATER_PUBKEY at build time (base64 text of the
// minisign .pub file, exactly what goes into Tauri's "pubkey"). Without it, checking works but
// installing is refused. Private keys never live in this repo.
use crate::i18n::{tr, trf};
use serde_json::Value;
use std::io::Read;
use std::path::PathBuf;

pub const DEFAULT_URL: &str =
    "https://github.com/NetoTTT/YTune/releases/download/lite-updater/latest.json";

#[derive(Clone, Debug)]
pub struct Update {
    pub version: String,
    pub notes: String,
    pub url: String,
    pub signature: String,
}

#[derive(Clone, Debug, PartialEq)]
pub struct ReleaseAsset {
    pub version: String,
    pub url: String,
    pub digest: String,
    pub name: String,
}

pub fn platform_asset_name(version: &str) -> String {
    let platform = if cfg!(all(target_os = "macos", target_arch = "x86_64")) {
        "macos-x86_64"
    } else if cfg!(all(target_os = "macos", target_arch = "aarch64")) {
        "macos-aarch64"
    } else if cfg!(all(target_os = "linux", target_arch = "x86_64")) {
        "linux-x86_64"
    } else {
        "unsupported"
    };
    format!("ytmuse-v{version}-{platform}")
}

pub fn parse_release(j: &Value, local: &str) -> Result<Option<ReleaseAsset>, String> {
    let version = j["tag_name"]
        .as_str()
        .unwrap_or_default()
        .trim_start_matches('v')
        .to_string();
    if version.is_empty() || !is_newer(&version, local) {
        return Ok(None);
    }
    let name = platform_asset_name(&version);
    let asset = j["assets"]
        .as_array()
        .and_then(|a| a.iter().find(|a| a["name"].as_str() == Some(name.as_str())))
        .ok_or_else(|| tr("build ytmuse incompatível com este sistema"))?;
    let url = asset["browser_download_url"]
        .as_str()
        .filter(|u| u.starts_with("https://"))
        .ok_or_else(|| tr("URL de atualização ausente ou insegura"))?
        .to_string();
    let digest = asset["digest"]
        .as_str()
        .filter(|d| {
            d.strip_prefix("sha256:")
                .is_some_and(|h| h.len() == 64 && h.chars().all(|c| c.is_ascii_hexdigit()))
        })
        .ok_or_else(|| tr("SHA-256 da atualização ausente ou inválido"))?
        .to_string();
    Ok(Some(ReleaseAsset {
        version,
        url,
        digest,
        name,
    }))
}

pub fn latest_release(agent: &ureq::Agent, local: &str) -> Result<Option<ReleaseAsset>, String> {
    let mut r = agent
        .get("https://api.github.com/repos/qintmb/ytmuse/releases/latest")
        .header("Accept", "application/vnd.github+json")
        .header("User-Agent", "ytmuse-update-check")
        .call()
        .map_err(|e| trf("falha ao buscar atualização: {}", &[&e.to_string()]))?;
    let j: Value = r
        .body_mut()
        .read_json()
        .map_err(|e| trf("resposta de atualização inválida: {}", &[&e.to_string()]))?;
    parse_release(&j, local)
}

pub fn verify_digest(data: &[u8], digest: &str) -> Result<(), String> {
    use sha2::{Digest, Sha256};
    let expected = digest
        .strip_prefix("sha256:")
        .filter(|h| h.len() == 64 && h.chars().all(|c| c.is_ascii_hexdigit()))
        .ok_or_else(|| tr("SHA-256 inválido"))?;
    let actual = hex::encode(Sha256::digest(data));
    if actual.eq_ignore_ascii_case(expected) {
        Ok(())
    } else {
        Err(tr("a assinatura SHA-256 da atualização não confere"))
    }
}

#[cfg(unix)]
pub fn download_and_schedule(
    agent: &ureq::Agent,
    update: &ReleaseAsset,
    target: &std::path::Path,
) -> Result<(), String> {
    let mut r = agent
        .get(&update.url)
        .call()
        .map_err(|e| trf("falha no download: {}", &[&e.to_string()]))?;
    let mut data = Vec::new();
    r.body_mut()
        .with_config()
        .limit(200 << 20)
        .reader()
        .read_to_end(&mut data)
        .map_err(|e| trf("falha no download: {}", &[&e.to_string()]))?;
    verify_digest(&data, &update.digest)?;
    let dir = std::env::temp_dir().join(format!(
        "ytmuse-update-{}-{}",
        update.version,
        std::process::id()
    ));
    std::fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
    let path = dir.join(&update.name);
    std::fs::write(&path, data).map_err(|e| e.to_string())?;
    use std::os::unix::fs::PermissionsExt;
    std::fs::set_permissions(&path, std::fs::Permissions::from_mode(0o755))
        .map_err(|e| e.to_string())?;
    let exe = std::env::current_exe().map_err(|e| e.to_string())?;
    std::process::Command::new(exe)
        .arg("--apply-update")
        .arg(&path)
        .arg(target)
        .spawn()
        .map_err(|e| e.to_string())?;
    Ok(())
}

#[cfg(not(unix))]
pub fn download_and_schedule(
    _agent: &ureq::Agent,
    _update: &ReleaseAsset,
    _target: &std::path::Path,
) -> Result<(), String> {
    Err(tr("atualização automática não disponível neste sistema"))
}

#[cfg(unix)]
pub fn apply_update_args(args: &[String]) -> Option<Result<(), String>> {
    if args.get(1).map(String::as_str) != Some("--apply-update") {
        return None;
    }
    let source = args.get(2).map(std::path::PathBuf::from);
    let target = args.get(3).map(std::path::PathBuf::from);
    Some(match (source, target) {
        (Some(source), Some(target)) => (|| -> Result<(), String> {
            std::thread::sleep(std::time::Duration::from_millis(750));
            let staged = target.with_extension(format!("new-{}", std::process::id()));
            std::fs::copy(&source, &staged).map_err(|e| e.to_string())?;
            std::fs::rename(&staged, &target).map_err(|e| e.to_string())?;
            std::process::Command::new(&target)
                .spawn()
                .map(|_| ())
                .map_err(|e| e.to_string())
        })(),
        _ => Err(tr("argumentos de atualização inválidos")),
    })
}

#[cfg(not(unix))]
pub fn apply_update_args(_args: &[String]) -> Option<Result<(), String>> {
    None
}

/// "v1.2.3-beta" -> (1, 2, 3, is_release). Missing parts count as 0.
fn parse_ver(v: &str) -> (u64, u64, u64, bool) {
    let v = v.trim().trim_start_matches(['v', 'V']);
    let (core, pre) = match v.split_once(['-', '+']) {
        Some((c, p)) => (c, !p.is_empty()),
        None => (v, false),
    };
    let mut it = core
        .split('.')
        .map(|x| x.trim().parse::<u64>().unwrap_or(0));
    (
        it.next().unwrap_or(0),
        it.next().unwrap_or(0),
        it.next().unwrap_or(0),
        !pre,
    )
}

pub fn is_newer(remote: &str, local: &str) -> bool {
    parse_ver(remote) > parse_ver(local)
}

/// Parses a latest.json body; Some only when it is newer than `local` and has a Windows build.
pub fn parse_latest(j: &Value, local: &str) -> Result<Option<Update>, String> {
    let version = j["version"]
        .as_str()
        .ok_or_else(|| tr("latest.json sem \"version\""))?
        .to_string();
    if !is_newer(&version, local) {
        return Ok(None);
    }
    let p = ["windows-x86_64-nsis", "windows-x86_64"]
        .iter()
        .map(|k| &j["platforms"][*k])
        .find(|p| p.is_object())
        .ok_or_else(|| tr("latest.json sem build para Windows x64"))?;
    let url = p["url"]
        .as_str()
        .filter(|u| u.starts_with("https://") || u.starts_with("http://127.0.0.1"))
        .ok_or_else(|| tr("URL do instalador ausente ou insegura"))?
        .to_string();
    let signature = p["signature"].as_str().unwrap_or("").to_string();
    Ok(Some(Update {
        version,
        notes: j["notes"].as_str().unwrap_or("").to_string(),
        url,
        signature,
    }))
}

/// Reads the feed and compares it with `local` (the running app's version).
pub fn check(agent: &ureq::Agent, url: &str, local: &str) -> Result<Option<Update>, String> {
    let mut r = agent
        .get(url)
        .call()
        .map_err(|e| trf("falha ao buscar {}: {}", &[url, &e.to_string()]))?;
    let j: Value = r
        .body_mut()
        .read_json()
        .map_err(|e| trf("latest.json inválido: {}", &[&e.to_string()]))?;
    parse_latest(&j, local)
}

/// Accepts the key/signature either as the base64 Tauri stores, or as the raw minisign text.
fn unwrap_b64(s: &str) -> Result<String, String> {
    use base64::Engine;
    let s = s.trim();
    if s.starts_with("untrusted comment:") {
        return Ok(s.to_string());
    }
    let raw = base64::engine::general_purpose::STANDARD
        .decode(s)
        .map_err(|e| trf("base64 inválido: {}", &[&e.to_string()]))?;
    String::from_utf8(raw).map_err(|_| tr("texto inválido"))
}

pub fn verify(data: &[u8], signature: &str, pubkey: &str) -> Result<(), String> {
    if pubkey.trim().is_empty() {
        return Err(tr(
            "chave pública do atualizador não configurada neste build",
        ));
    }
    if signature.trim().is_empty() {
        return Err(tr("atualização sem assinatura"));
    }
    let pk_txt = unwrap_b64(pubkey).unwrap_or_else(|_| pubkey.trim().to_string());
    let pk = minisign_verify::PublicKey::decode(&pk_txt)
        .or_else(|_| minisign_verify::PublicKey::from_base64(pk_txt.trim()))
        .map_err(|e| trf("chave pública inválida: {}", &[&e.to_string()]))?;
    let sig = minisign_verify::Signature::decode(&unwrap_b64(signature)?)
        .map_err(|e| trf("assinatura inválida: {}", &[&e.to_string()]))?;
    pk.verify(data, &sig, true)
        .map_err(|_| tr("a assinatura do instalador não confere"))
}

/// Downloads and verifies the installer; returns its path in %TEMP%. Nothing runs on failure.
pub fn download(agent: &ureq::Agent, up: &Update, pubkey: &str) -> Result<PathBuf, String> {
    if pubkey.trim().is_empty() {
        return Err(tr(
            "chave pública do atualizador não configurada neste build",
        ));
    }
    let mut r = agent
        .get(&up.url)
        .call()
        .map_err(|e| trf("falha no download: {}", &[&e.to_string()]))?;
    let mut data = Vec::new();
    r.body_mut()
        .with_config()
        .limit(300 << 20)
        .reader()
        .read_to_end(&mut data)
        .map_err(|e| trf("falha no download: {}", &[&e.to_string()]))?;
    verify(&data, &up.signature, pubkey)?;
    let name = up
        .url
        .rsplit('/')
        .next()
        .filter(|n| n.ends_with(".exe") || n.ends_with(".msi"))
        .unwrap_or("ytune-lite-setup.exe");
    let path = std::env::temp_dir()
        .join(format!("ytune-lite-update-{}", up.version))
        .join(name);
    std::fs::create_dir_all(path.parent().unwrap()).map_err(|e| e.to_string())?;
    std::fs::write(&path, &data).map_err(|e| e.to_string())?;
    Ok(path)
}

/// Starts the verified installer in passive mode (progress only, no questions). The caller quits.
pub fn launch(path: &std::path::Path) -> Result<(), String> {
    let mut c = std::process::Command::new(path);
    if path.extension().map(|e| e == "msi").unwrap_or(false) {
        c = std::process::Command::new("msiexec");
        c.arg("/i").arg(path).arg("/passive");
    } else {
        c.arg("/P");
    }
    c.spawn().map(|_| ()).map_err(|e| {
        trf(
            "não foi possível iniciar o instalador: {}",
            &[&e.to_string()],
        )
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn versions() {
        assert!(is_newer("0.2.0", "0.1.0"));
        assert!(is_newer("v0.1.1", "0.1.0"));
        assert!(!is_newer("0.1.0", "0.1.0"));
        assert!(!is_newer("0.1.0-beta", "0.1.0"));
        assert!(is_newer("0.1.0", "0.1.0-beta"));
        assert!(!is_newer("0.0.9", "0.1.0"));
    }

    #[test]
    fn latest() {
        let j = json!({ "version": "9.9.9", "notes": "Teste", "platforms": { "windows-x86_64": { "url": "https://exemplo.invalid/a.exe", "signature": "x" } } });
        let u = parse_latest(&j, "0.1.0").unwrap().unwrap();
        assert_eq!(u.version, "9.9.9");
        assert!(
            parse_latest(&json!({ "version": "0.0.1", "platforms": {} }), "0.1.0")
                .unwrap()
                .is_none()
        );
        assert!(parse_latest(&json!({ "version": "9.0.0", "platforms": {} }), "0.1.0").is_err());
        let bad = json!({ "version": "9.0.0", "platforms": { "windows-x86_64": { "url": "http://exemplo.invalid/a.exe" } } });
        assert!(parse_latest(&bad, "0.1.0").is_err());
    }

    #[test]
    fn selects_current_platform_asset() {
        let name = platform_asset_name("9.9.9");
        let j = json!({
            "tag_name": "v9.9.9",
            "assets": [{
                "name": name,
                "browser_download_url": "https://github.com/qintmb/ytmuse/releases/download/v9.9.9/asset",
                "digest": "sha256:aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa"
            }]
        });
        let u = parse_release(&j, "0.1.0").unwrap().unwrap();
        assert_eq!(u.version, "9.9.9");
        assert_eq!(u.name, name);
    }

    #[test]
    fn rejects_release_without_sha256_digest() {
        let j = json!({
            "tag_name": "v9.9.9",
            "assets": [{
                "name": platform_asset_name("9.9.9"),
                "browser_download_url": "https://github.com/qintmb/ytmuse/releases/download/v9.9.9/asset"
            }]
        });
        assert!(parse_release(&j, "0.1.0").is_err());
    }

    #[test]
    fn rejects_download_digest_mismatch() {
        assert!(verify_digest(
            b"ytmuse",
            "sha256:aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa"
        )
        .is_err());
    }

    #[test]
    fn verify_refuses() {
        assert!(verify(b"abc", "x", "").is_err());
        assert!(verify(b"abc", "", "dW50cnVzdGVkIGNvbW1lbnQ6IHgK").is_err());
    }

    // Official minisign-verify test vector (public data, no private key involved).
    #[test]
    fn verify_vector() {
        let pk = "RWQf6LRCGA9i53mlYecO4IzT51TGPpvWucNSCh1CBM0QTaLn73Y7GFO3";
        let sig = "untrusted comment: signature from minisign secret key\nRUQf6LRCGA9i559r3g7V1qNyJDApGip8MfqcadIgT9CuhV3EMhHoN1mGTkUidF/z7SrlQgXdy8ofjb7bNJJylDOocrCo8KLzZwo=\ntrusted comment: timestamp:1633700835\tfile:test\tprehashed\nwLMDjy9FLAuxZ3q4NlEvkgtyhrr0gtTu6KC4KBJdITbbOeAi1zBIYo0v4iTgt8jJpIidRJnp94ABQkJAgAooBQ==\n";
        assert!(verify(b"test", sig, pk).is_ok());
        assert!(verify(b"tesT", sig, pk).is_err());
    }
}
