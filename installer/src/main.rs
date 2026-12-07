#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

use std::os::windows::process::CommandExt;
use std::{env, fs, path::{Path, PathBuf}, process::{Command, Stdio}, time::Duration};

use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use tauri::Emitter;

// Tauri'nin ürettiği NSIS paketi; scripts/build-installer.mjs payload/ klasörüne koyar.
static PAYLOAD: &[u8] = include_bytes!("../payload/app-setup.exe");

const PRODUCT_DIR: &str = "İndirme Yöneticisi";

// Uygulamanın video araçlarını aradığı yerle aynı (`<uygulama verisi>/tools`).
// Sabitlenmiş araç sürümleri, adresleri ve SHA-256 özetleri (`scripts/update-tools.mjs` üretir).
const TOOLS_JSON: &str = include_str!("../../tools.json");

#[derive(Deserialize)]
struct Pinned {
    url: Option<String>,
    urls: Option<Vec<String>>,
    sha256: String,
    size: u64,
}

#[derive(Deserialize)]
struct Manifest {
    ytdlp: Pinned,
    ffmpeg: Pinned,
}

fn manifest() -> Manifest {
    serde_json::from_str(TOOLS_JSON).expect("tools.json geçersiz")
}

fn tools_dir() -> PathBuf {
    PathBuf::from(env::var("APPDATA").unwrap_or_default()).join("com.ik.downloadmanager").join("tools")
}

#[derive(Serialize, Debug, PartialEq)]
struct Missing {
    ffmpeg: bool,
    ytdlp: bool,
}

fn missing_in(dir: &Path) -> Missing {
    Missing { ffmpeg: !dir.join("ffmpeg.exe").is_file(), ytdlp: !dir.join("yt-dlp.exe").is_file() }
}

/// Hangi video araçları eksik; kurucu ekranı buna göre bilgilendirir.
#[tauri::command]
fn tools_missing() -> Missing {
    missing_in(&tools_dir())
}

fn find_file(dir: &Path, name: &str) -> Option<PathBuf> {
    for e in fs::read_dir(dir).ok()?.flatten() {
        let p = e.path();
        if p.is_dir() {
            if let Some(f) = find_file(&p, name) {
                return Some(f);
            }
        } else if p.file_name().is_some_and(|n| n == name) {
            return Some(p);
        }
    }
    None
}

/// Konsol penceresi açmayan `curl.exe` (Windows 10/11 ile gelir).
fn curl() -> Command {
    let mut c = Command::new("curl.exe");
    c.creation_flags(0x0800_0000); // CREATE_NO_WINDOW
    c
}

/// Dosyanın SHA-256 özeti (küçük harfli onaltılık).
fn sha256_of(path: &Path) -> Result<String, String> {
    let mut f = fs::File::open(path).map_err(|e| e.to_string())?;
    let mut h = Sha256::new();
    std::io::copy(&mut f, &mut h).map_err(|e| e.to_string())?;
    Ok(h.finalize().iter().map(|b| format!("{b:02x}")).collect())
}

/// Adresi dosyaya indirir; indirilen bayt sayısı `on_size` ile bildirilir. SHA-256 özeti
/// `sha256` ile eşleşmezse dosya silinir ve hata döner; eşleşmeyen dosya asla yerine konmaz.
fn download(url: &str, dest: &Path, sha256: &str, on_size: &dyn Fn(u64)) -> Result<(), String> {
    let tmp = dest.with_extension("tmp");
    let _ = fs::remove_file(&tmp);
    let mut child = curl()
        .args(["-L", "--fail", "--silent", "--show-error", "--connect-timeout", "20", "--max-time", "900", "-o"])
        .arg(&tmp)
        .arg(url)
        .stdout(Stdio::null())
        .stderr(Stdio::piped())
        .spawn()
        .map_err(|e| format!("curl başlatılamadı: {e}"))?;
    loop {
        if let Some(st) = child.try_wait().map_err(|e| e.to_string())? {
            if st.success() {
                let actual = sha256_of(&tmp);
                if actual.as_ref().is_ok_and(|a| a.eq_ignore_ascii_case(sha256)) {
                    return fs::rename(&tmp, dest).map_err(|e| e.to_string());
                }
                let _ = fs::remove_file(&tmp);
                return Err(actual.err().unwrap_or_else(|| "Doğrulama başarısız: dosya beklenen özetle eşleşmiyor".to_string()));
            }
            let mut err = String::new();
            if let Some(mut s) = child.stderr.take() {
                let _ = std::io::Read::read_to_string(&mut s, &mut err);
            }
            let _ = fs::remove_file(&tmp);
            let host = url.split("://").nth(1).and_then(|r| r.split('/').next()).unwrap_or(url);
            return Err(format!("{host}: {}", err.trim().lines().last().unwrap_or("indirme başarısız")));
        }
        on_size(fs::metadata(&tmp).map(|m| m.len()).unwrap_or(0));
        std::thread::sleep(Duration::from_millis(250));
    }
}

#[derive(Serialize, Clone)]
struct ToolProgress {
    done: u64,
    total: u64,
    what: &'static str,
}

/// Eksik video araçlarını indirir. İlerleme `tools-progress` olayıyla gelir.
#[tauri::command]
async fn download_tools(app: tauri::AppHandle) -> Result<(), String> {
    tauri::async_runtime::spawn_blocking(move || {
        fetch_tools(&tools_dir(), &|done, total, what| {
            let _ = app.emit("tools-progress", ToolProgress { done, total, what });
        })
    })
    .await
    .map_err(|e| e.to_string())?
}

fn fetch_tools(dir: &Path, report: &dyn Fn(u64, u64, &'static str)) -> Result<(), String> {
    fs::create_dir_all(dir).map_err(|e| e.to_string())?;
    let missing = missing_in(dir);
    let pins = manifest();
    let total = if missing.ytdlp { pins.ytdlp.size } else { 0 } + if missing.ffmpeg { pins.ffmpeg.size } else { 0 };
    let emit = |done: u64, what: &'static str| report(done.min(total), total, what);

    let mut finished = 0;
    if missing.ytdlp {
        download(pins.ytdlp.url.as_deref().unwrap_or_default(), &dir.join("yt-dlp.exe"), &pins.ytdlp.sha256, &|n| emit(n, "yt-dlp")).map_err(|e| format!("yt-dlp indirilemedi ({e})"))?;
        finished += pins.ytdlp.size;
    }
    if missing.ffmpeg {
        let zip = dir.join("ffmpeg.zip");
        let mut errors = Vec::new();
        let mut ok = false;
        for url in pins.ffmpeg.urls.iter().flatten() {
            match download(url, &zip, &pins.ffmpeg.sha256, &|n| emit(finished + n, "ffmpeg")) {
                Ok(()) => {
                    ok = true;
                    break;
                }
                Err(e) => errors.push(e),
            }
        }
        if !ok {
            return Err(format!("ffmpeg indirilemedi ({})", errors.join("; ")));
        }
        let unpacked = dir.join("ffmpeg-unpacked");
        let _ = fs::remove_dir_all(&unpacked);
        fs::create_dir_all(&unpacked).map_err(|e| e.to_string())?;
        let status = Command::new("tar")
            .creation_flags(0x0800_0000)
            .arg("-xf")
            .arg(&zip)
            .arg("-C")
            .arg(&unpacked)
            .status()
            .map_err(|e| format!("ffmpeg arşivi açılamadı: {e}"))?;
        let exe = find_file(&unpacked, "ffmpeg.exe");
        let result = match (status.success(), exe) {
            (true, Some(exe)) => fs::rename(&exe, dir.join("ffmpeg.exe")).map_err(|e| e.to_string()),
            _ => Err("ffmpeg arşivi açılamadı".to_string()),
        };
        let _ = fs::remove_dir_all(&unpacked);
        let _ = fs::remove_file(&zip);
        result?;
    }
    Ok(())
}

fn install_dir() -> PathBuf {
    PathBuf::from(env::var("LOCALAPPDATA").unwrap_or_default()).join(PRODUCT_DIR)
}

#[tauri::command]
async fn install() -> Result<(), String> {
    tauri::async_runtime::spawn_blocking(|| {
        let tmp = env::temp_dir().join("ik-dm-setup.exe");
        fs::write(&tmp, PAYLOAD).map_err(|e| e.to_string())?;
        let status = Command::new(&tmp).arg("/S").status().map_err(|e| e.to_string())?;
        let _ = fs::remove_file(&tmp);
        if status.success() { Ok(()) } else { Err(format!("Kurulum başarısız (kod {:?})", status.code())) }
    })
    .await
    .map_err(|e| e.to_string())?
}

#[tauri::command]
fn launch() -> Result<(), String> {
    let exe = fs::read_dir(install_dir())
        .map_err(|e| e.to_string())?
        .flatten()
        .map(|e| e.path())
        .find(|p| {
            p.extension().is_some_and(|x| x == "exe")
                && !p.file_name().is_some_and(|n| n.to_string_lossy().to_lowercase().starts_with("uninstall"))
        })
        .ok_or("Uygulama bulunamadı")?;
    Command::new(exe).spawn().map_err(|e| e.to_string())?;
    Ok(())
}

// Uygulama içi güncelleyici kurucuyu /P (pasif) ve /R (yeniden başlat) gibi NSIS bayraklarıyla çalıştırır.
#[tauri::command]
fn is_update() -> bool {
    env::args().skip(1).any(|a| matches!(a.to_uppercase().as_str(), "/P" | "/R" | "/UPDATE" | "--UPDATE"))
}

#[tauri::command]
fn quit(app: tauri::AppHandle) {
    app.exit(0);
}

fn main() {
    tauri::Builder::default()
        .invoke_handler(tauri::generate_handler![install, launch, quit, is_update, tools_missing, download_tools])
        .run(tauri::generate_context!())
        .expect("kurulum başlatılamadı");
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn pinned_tools_manifest_is_complete() {
        let m = manifest();
        for p in [&m.ytdlp, &m.ffmpeg] {
            assert_eq!(p.sha256.len(), 64);
            assert!(p.sha256.chars().all(|c| c.is_ascii_hexdigit()));
            assert!(p.size > 1_000_000);
        }
        assert!(m.ytdlp.url.unwrap().starts_with("https://"));
        assert!(m.ffmpeg.urls.unwrap().iter().all(|u| u.starts_with("https://")));
    }

    #[test]
    fn sha256_of_matches_known_digest() {
        let f = env::temp_dir().join("dm-installer-sha.bin");
        fs::write(&f, b"abc").unwrap();
        assert_eq!(sha256_of(&f).unwrap(), "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad");
        let _ = fs::remove_file(&f);
    }

    #[test]
    fn download_rejects_file_with_wrong_digest() {
        let src = env::temp_dir().join("dm-installer-src.bin");
        let dest = env::temp_dir().join("dm-installer-dest.bin");
        let _ = fs::remove_file(&dest);
        fs::write(&src, b"abc").unwrap();
        let url = format!("file:///{}", src.to_string_lossy().replace('\\', "/"));
        let err = download(&url, &dest, &"0".repeat(64), &|_| {}).unwrap_err();
        assert!(err.contains("Doğrulama başarısız"), "{err}");
        assert!(!dest.exists() && !dest.with_extension("tmp").exists());
        let good = "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad";
        download(&url, &dest, good, &|_| {}).unwrap();
        assert_eq!(fs::read(&dest).unwrap(), b"abc");
        let _ = fs::remove_file(&src);
        let _ = fs::remove_file(&dest);
    }

    #[test]
    fn missing_in_reports_each_tool_separately() {
        let dir = env::temp_dir().join("dm-installer-test-tools");
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();
        assert_eq!(missing_in(&dir), Missing { ffmpeg: true, ytdlp: true });
        fs::write(dir.join("yt-dlp.exe"), b"x").unwrap();
        assert_eq!(missing_in(&dir), Missing { ffmpeg: true, ytdlp: false });
        fs::write(dir.join("ffmpeg.exe"), b"x").unwrap();
        assert_eq!(missing_in(&dir), Missing { ffmpeg: false, ytdlp: false });
        let _ = fs::remove_dir_all(&dir);
    }

    /// Gerçek ağ kullanır: `cargo test live_fetch_tools -- --ignored --nocapture`
    #[test]
    #[ignore]
    fn live_fetch_tools() {
        let dir = env::temp_dir().join("dm-installer-live-tools");
        let _ = fs::remove_dir_all(&dir);
        let last = std::cell::Cell::new((0u64, 0u64));
        let t = std::time::Instant::now();
        fetch_tools(&dir, &|d, t, _| last.set((d, t))).unwrap();
        println!("indirme {:?}, son ilerleme {:?}", t.elapsed(), last.get());
        assert_eq!(missing_in(&dir), Missing { ffmpeg: false, ytdlp: false });
        assert!(fs::metadata(dir.join("ffmpeg.exe")).unwrap().len() > 50_000_000);
        assert!(fs::metadata(dir.join("yt-dlp.exe")).unwrap().len() > 10_000_000);
        // Artık hiçbir geçici dosya kalmamalı.
        let left: Vec<_> = fs::read_dir(&dir).unwrap().flatten().map(|e| e.file_name()).collect();
        println!("klasör: {left:?}");
        assert_eq!(left.len(), 2);
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn find_file_searches_nested_folders() {
        let dir = env::temp_dir().join("dm-installer-test-find");
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(dir.join("ffmpeg-9.0.2-essentials_build").join("bin")).unwrap();
        fs::write(dir.join("ffmpeg-9.0.2-essentials_build").join("bin").join("ffmpeg.exe"), b"x").unwrap();
        let found = find_file(&dir, "ffmpeg.exe").unwrap();
        assert_eq!(found.file_name().unwrap(), "ffmpeg.exe");
        assert_eq!(found.parent().unwrap().file_name().unwrap(), "bin");
        assert!(find_file(&dir, "nope.exe").is_none());
        let _ = fs::remove_dir_all(&dir);
    }
}
