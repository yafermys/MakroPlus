//! Release check: reads the latest stable GitHub release on every start.
//! Nothing is downloaded or installed until the user chooses to install.
use crate::i18n::{t, ts};
use parking_lot::Mutex;
use serde_json::{json, Value};

const API: &str = "https://api.github.com/repos/yafermys/MakroPlus/releases/latest";
pub const RELEASES: &str = "https://github.com/yafermys/MakroPlus/releases";

#[derive(Clone, Debug)]
pub struct Available {
    pub tag: String,
    pub url: String,
    pub notes: String,
    /// Windows lite ZIP and its SHA-256 file, when the release has them.
    pub asset: Option<(String, String)>,
}

#[derive(Clone, Debug, Default)]
pub struct Status {
    pub checking: bool,
    pub available: Option<Available>,
    pub message: String,
}

static STATUS: Mutex<Option<Status>> = Mutex::new(None);

pub fn status() -> Status {
    STATUS.lock().clone().unwrap_or_default()
}

fn set(f: impl FnOnce(&mut Status)) {
    let mut g = STATUS.lock();
    let s = g.get_or_insert_with(Status::default);
    f(s);
}

/// "v3.1.0-beta.2" → ([3,1,0,0], "beta.2")
fn parse(v: &str) -> Option<([u32; 4], String)> {
    let v = v.trim().trim_start_matches(['v', 'V']);
    let (core, pre) = match v.split_once('-') {
        Some((c, p)) => (c, p.to_string()),
        None => (v, String::new()),
    };
    let mut n = [0u32; 4];
    for (i, part) in core.split('.').enumerate() {
        if i >= 4 {
            return None;
        }
        n[i] = part.parse().ok()?;
    }
    Some((n, pre))
}

pub fn newer(remote: &str, local: &str) -> bool {
    match (parse(remote), parse(local)) {
        (Some((a, ap)), Some((b, bp))) => a > b || (a == b && !bp.is_empty() && ap.is_empty()),
        _ => false,
    }
}

pub fn enabled(st: &crate::model::State) -> bool {
    st.updates.get("Enabled").and_then(|v| v.as_bool()).unwrap_or(true)
}

pub fn set_enabled(st: &mut crate::model::State, on: bool) {
    if !st.updates.is_object() {
        st.updates = json!({});
    }
    st.updates["Enabled"] = json!(on);
}

#[cfg(not(feature = "net"))]
fn fetch() -> Result<Option<Available>, String> {
    Err("no network support".into())
}

#[cfg(feature = "net")]
fn fetch() -> Result<Option<Available>, String> {
    let resp = crate::llm::agent(std::time::Duration::from_secs(20))
        .get(API)
        .set("User-Agent", "MakroPlus-update-check")
        .set("Accept", "application/vnd.github+json")
        .call();
    let body: Value = match resp {
        Ok(r) => r.into_json().map_err(|e| e.to_string())?,
        Err(ureq::Error::Status(404, _)) => return Ok(None),
        Err(ureq::Error::Status(code, _)) => return Err(format!("HTTP {code}")),
        Err(e) => return Err(e.to_string()),
    };
    if body["draft"].as_bool().unwrap_or(false) || body["prerelease"].as_bool().unwrap_or(false) {
        return Ok(None);
    }
    let tag = body["tag_name"].as_str().unwrap_or("").to_string();
    if tag.is_empty() || !newer(&tag, env!("CARGO_PKG_VERSION")) {
        return Ok(None);
    }
    let url = body["html_url"].as_str().filter(|u| u.starts_with("https://github.com/")).unwrap_or(RELEASES).to_string();
    let asset = pick_asset(&body, &tag);
    Ok(Some(Available { tag, url, notes: crate::model::short(body["body"].as_str().unwrap_or(""), 400), asset }))
}

/// Check in the background; `notify` shows a tray notification for a new version.
pub fn check_async(notify: bool) {
    if status().checking {
        return;
    }
    set(|s| {
        s.checking = true;
        s.message = t("Checking for updates…", "Güncellemeler denetleniyor…").into();
    });
    crate::send_ui(crate::UiEvent::UpdateChecked);
    std::thread::spawn(move || {
        let r = fetch();
        let now = chrono::Local::now().format("%Y-%m-%d %H:%M").to_string();
        let mut tray = None;
        {
            let mut st = crate::app_state().lock();
            if !st.updates.is_object() {
                st.updates = json!({"Enabled": true});
            }
            st.updates["LastCheckedUtc"] = json!(chrono::Utc::now().to_rfc3339());
            st.updates["LastCheckSucceeded"] = json!(r.is_ok());
            match &r {
                Ok(Some(a)) => {
                    st.updates["AvailableTag"] = json!(a.tag);
                    if notify && st.updates.get("LastNotifiedVersion").and_then(|v| v.as_str()) != Some(a.tag.as_str()) {
                        st.updates["LastNotifiedVersion"] = json!(a.tag);
                        tray = Some(a.tag.clone());
                    }
                }
                Ok(None) => {
                    if let Some(o) = st.updates.as_object_mut() {
                        o.remove("AvailableTag");
                    }
                }
                Err(_) => {}
            }
        }
        crate::request_save();
        set(|s| {
            s.checking = false;
            match r {
                Ok(Some(a)) => {
                    s.message = ts(format!("Makro+ {} is available ({now}).", a.tag), format!("Makro+ {} yayımlandı ({now}).", a.tag));
                    s.available = Some(a);
                }
                Ok(None) => {
                    s.available = None;
                    s.message = ts(format!("You have the latest version ({now})."), format!("En güncel sürümü kullanıyorsunuz ({now})."));
                }
                Err(e) => s.message = ts(format!("Update check failed: {e}"), format!("Güncelleme denetlenemedi: {e}")),
            }
        });
        if let Some(tag) = tray {
            crate::shell::notify("Makro+", &ts(format!("Makro+ {tag} is available. Open Makro+ to download it."), format!("Makro+ {tag} yayımlandı. İndirmek için Makro+'ı açın.")));
        }
        crate::send_ui(crate::UiEvent::UpdateChecked);
    });
}

#[cfg(test)]
mod tests {
    #[test]
    fn versions() {
        assert!(super::newer("v3.1.0", "3.0.0"));
        assert!(super::newer("3.0.1", "3.0.0"));
        assert!(!super::newer("v2.8.0", "3.0.0"));
        assert!(!super::newer("v3.0.0", "3.0.0"));
        assert!(super::newer("3.0.0", "3.0.0-beta.1"));
        assert!(!super::newer("3.0.0-beta.2", "3.0.0"));
        assert!(!super::newer("garbage", "3.0.0"));
    }
}

const DOWNLOADS: &str = "https://github.com/yafermys/MakroPlus/releases/download/";

/// The Windows lite ZIP of a release and its `.sha256` file.
pub fn pick_asset(release: &Value, tag: &str) -> Option<(String, String)> {
    let version = tag.trim_start_matches(['v', 'V']);
    let zip = format!("MakroPlus-{version}-win-x64-lite.zip");
    let url_of = |name: &str| -> Option<String> {
        release["assets"].as_array()?.iter().find(|a| a["name"].as_str() == Some(name)).and_then(|a| a["browser_download_url"].as_str()).filter(|u| u.starts_with(DOWNLOADS)).map(String::from)
    };
    Some((url_of(&zip)?, url_of(&format!("{zip}.sha256"))?))
}

/// First word of a `.sha256` file, when it is a SHA-256 hex digest.
pub fn parse_sha256(text: &str) -> Option<String> {
    let h = text.split_whitespace().next()?.trim_start_matches('\u{feff}').to_lowercase();
    (h.len() == 64 && h.chars().all(|c| c.is_ascii_hexdigit())).then_some(h)
}

#[cfg(all(windows, feature = "net"))]
fn download(url: &str, limit: u64) -> Result<Vec<u8>, String> {
    use std::io::Read;
    let mut b = ureq::AgentBuilder::new().timeout(std::time::Duration::from_secs(300)).redirects(5);
    if let Ok(tls) = native_tls::TlsConnector::new() {
        b = b.tls_connector(std::sync::Arc::new(tls));
    }
    let resp = b.build().get(url).set("User-Agent", "MakroPlus-updater").call().map_err(|e| e.to_string())?;
    let mut data = Vec::new();
    resp.into_reader().take(limit + 1).read_to_end(&mut data).map_err(|e| e.to_string())?;
    if data.len() as u64 > limit {
        return Err("download too large".into());
    }
    Ok(data)
}

/// Download the release, check its SHA-256, replace MakroPlus.exe and restart.
#[cfg(all(windows, feature = "net"))]
pub fn install_async(a: Available) {
    let Some((zip_url, sha_url)) = a.asset.clone() else { return };
    set(|s| {
        s.checking = true;
        s.message = ts(format!("Downloading Makro+ {}…", a.tag), format!("Makro+ {} indiriliyor…", a.tag));
    });
    crate::send_ui(crate::UiEvent::UpdateChecked);
    std::thread::spawn(move || {
        let r = (|| -> Result<(), String> {
            let expected = parse_sha256(&String::from_utf8_lossy(&download(&sha_url, 4096)?)).ok_or("invalid .sha256 file")?;
            let data = download(&zip_url, 80 * 1024 * 1024)?;
            let dir = std::env::temp_dir().join(format!("makroplus-update-{}", crate::win::uuid_v4()));
            std::fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
            let zip = dir.join("update.zip");
            std::fs::write(&zip, &data).map_err(|e| e.to_string())?;
            let out = dir.join("files");
            let q = |p: &std::path::Path| p.display().to_string().replace('\'', "''");
            let script = format!("$h=(Get-FileHash -LiteralPath '{}' -Algorithm SHA256).Hash.ToLower(); if($h -ne '{expected}'){{Write-Output \"MISMATCH $h\"; exit 3}}; Expand-Archive -LiteralPath '{}' -DestinationPath '{}' -Force; Write-Output OK", q(&zip), q(&zip), q(&out));
            let (code, text) = crate::actions::run_powershell(&script, &|| false)?;
            if code == 3 {
                return Err(t("The download does not match its SHA-256 checksum; nothing was installed.", "İndirilen dosya SHA-256 özetiyle eşleşmiyor; hiçbir şey kurulmadı.").into());
            }
            if code != 0 || !text.contains("OK") {
                return Err(format!("extract: {}", crate::model::short(&text, 200)));
            }
            let new_exe = std::fs::read_dir(&out).map_err(|e| e.to_string())?.flatten().map(|e| e.path()).find(|p| p.join("MakroPlus.exe").exists()).map(|p| p.join("MakroPlus.exe")).or_else(|| Some(out.join("MakroPlus.exe")).filter(|p| p.exists())).ok_or("MakroPlus.exe not found in the download")?;
            let current = std::env::current_exe().map_err(|e| e.to_string())?;
            let old = current.with_extension("exe.old");
            let _ = std::fs::remove_file(&old);
            // A running exe can be renamed but not overwritten.
            std::fs::rename(&current, &old).map_err(|e| e.to_string())?;
            if let Err(e) = std::fs::copy(&new_exe, &current) {
                let _ = std::fs::rename(&old, &current);
                return Err(e.to_string());
            }
            let _ = std::fs::remove_dir_all(&dir);
            std::process::Command::new(&current).args(["--wait-pid", &std::process::id().to_string()]).spawn().map_err(|e| e.to_string())?;
            Ok(())
        })();
        match r {
            Ok(()) => {
                crate::request_save();
                crate::send_ui(crate::UiEvent::Exit);
            }
            Err(e) => {
                crate::diagnostics::record("update", &e);
                set(|s| {
                    s.checking = false;
                    s.message = ts(format!("Update failed: {e}"), format!("Güncelleme başarısız: {e}"));
                });
                crate::send_ui(crate::UiEvent::UpdateChecked);
            }
        }
    });
}

/// Remove the previous exe left behind by an update.
pub fn clean_old_exe() {
    if let Ok(current) = std::env::current_exe() {
        let _ = std::fs::remove_file(current.with_extension("exe.old"));
    }
}

#[cfg(test)]
mod install_tests {
    #[test]
    fn picks_the_windows_asset() {
        let base = "https://github.com/yafermys/MakroPlus/releases/download/v3.1.0/";
        let release = serde_json::json!({"assets": [
            {"name": "MakroPlus-3.1.0-win-x64.zip", "browser_download_url": format!("{base}MakroPlus-3.1.0-win-x64.zip")},
            {"name": "MakroPlus-3.1.0-win-x64-lite.zip", "browser_download_url": format!("{base}MakroPlus-3.1.0-win-x64-lite.zip")},
            {"name": "MakroPlus-3.1.0-win-x64-lite.zip.sha256", "browser_download_url": format!("{base}MakroPlus-3.1.0-win-x64-lite.zip.sha256")},
        ]});
        let (zip, sha) = super::pick_asset(&release, "v3.1.0").unwrap();
        assert!(zip.ends_with("-lite.zip") && sha.ends_with("-lite.zip.sha256"));
        let foreign = serde_json::json!({"assets": [{"name": "MakroPlus-3.1.0-win-x64-lite.zip", "browser_download_url": "https://example.com/x.zip"}]});
        assert!(super::pick_asset(&foreign, "v3.1.0").is_none());
        let h = "7fcbc02849e2c77f0925dce2e63978b2100fb5f9e42a7e445e0ffd3dc14d2c9d";
        assert_eq!(super::parse_sha256(&format!("{}  MakroPlus.zip", h.to_uppercase())).as_deref(), Some(h));
        assert!(super::parse_sha256("nothing").is_none());
    }
}

/// Whether this build can install `a` itself (Windows, with a verified download).
pub fn can_install(a: &Available) -> bool {
    cfg!(all(windows, feature = "net")) && a.asset.is_some()
}

#[cfg(not(all(windows, feature = "net")))]
pub fn install_async(_a: Available) {}
