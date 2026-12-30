//! Actualiza el launcher al abrirlo
//! latest.json tiene la versión y el sha512 de el instalador

use std::collections::BTreeMap;
use std::path::PathBuf;
use std::time::Duration;

use semver::Version;
use serde::{Deserialize, Serialize};
use tauri::ipc::Channel;
use tauri::{AppHandle, Manager};
use tokio_util::sync::CancellationToken;

use crate::error::{AppError, AppResult};
use crate::net::{Expected, Size, download_verified};
use crate::signature::{verify_minisign, verify_mldsa};
use crate::state::AppState;

const MLDSA_CONTEXT: &[u8] = b"infernum-updates-v1";
const CHECK_TIMEOUT: Duration = Duration::from_secs(8);

pub struct Source {
    pub url: String,
    pub public_key: String,
    pub mldsa_key: String,
}

#[derive(Deserialize)]
struct Signed {
    manifest: String,
    minisign: String,
    mldsa: String,
}

#[derive(Debug, Deserialize)]
struct Manifest {
    #[serde(deserialize_with = "version")]
    version: Version,
    files: BTreeMap<String, File>,
}

fn version<'de, D: serde::Deserializer<'de>>(de: D) -> Result<Version, D::Error> {
    String::deserialize(de)?
        .parse()
        .map_err(serde::de::Error::custom)
}

#[derive(Debug, Clone, PartialEq, Deserialize)]
struct File {
    url: String,
    size: u64,
    sha512: String,
}

#[derive(Debug, Clone, PartialEq)]
enum Install {
    Nsis,
    AppImage(PathBuf),
    /// .deb, .rpm y arch los actualiza el usuario
    Manual,
}

impl Install {
    fn current() -> Self {
        if cfg!(windows) {
            return Self::Nsis;
        }
        Self::linux(
            std::env::var_os("APPIMAGE").map(PathBuf::from),
            std::env::var_os("APPDIR").map(PathBuf::from),
            std::env::current_exe().ok(),
        )
    }

    fn linux(image: Option<PathBuf>, dir: Option<PathBuf>, exe: Option<PathBuf>) -> Self {
        match (image, dir, exe) {
            (Some(image), Some(dir), Some(exe))
                if !dir.as_os_str().is_empty()
                    && exe.starts_with(dir.canonicalize().unwrap_or(dir.clone())) =>
            {
                Self::AppImage(image)
            }
            _ => Self::Manual,
        }
    }

    fn key(&self) -> Option<&'static str> {
        match self {
            Self::Nsis => Some("windows-x86_64-nsis"),
            Self::AppImage(_) => Some("linux-x86_64-appimage"),
            Self::Manual => None,
        }
    }
}

#[derive(Debug, Clone)]
struct Update {
    version: Version,
    file: Option<File>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(tag = "state", rename_all = "camelCase")]
pub enum Status {
    Checking,
    Downloading { version: String, percent: u64 },
    Installing { version: String },
    Manual { version: String },
}

fn parse(bytes: &[u8], source: &Source) -> AppResult<Manifest> {
    let signed: Signed = serde_json::from_slice(bytes)?;
    let manifest = signed.manifest.as_bytes();
    verify_minisign(manifest, &signed.minisign, &source.public_key)
        .and_then(|()| verify_mldsa(manifest, MLDSA_CONTEXT, &signed.mldsa, &source.mldsa_key))
        .map_err(|err| AppError::new("update_signature", format!("latest.json: {err}")))?;
    Ok(serde_json::from_slice(manifest)?)
}

fn newer(mut manifest: Manifest, current: &Version, install: &Install) -> Option<Update> {
    (manifest.version > *current).then(|| Update {
        file: install.key().and_then(|key| manifest.files.remove(key)),
        version: manifest.version,
    })
}

async fn check(source: &Source, install: &Install) -> AppResult<Option<Update>> {
    let fetch = crate::net::fetch_bytes(&source.url, 256 * 1024);
    let bytes = tokio::time::timeout(CHECK_TIMEOUT, fetch)
        .await
        .map_err(|_| AppError::network("update check timed out"))??;
    let current = Version::parse(env!("CARGO_PKG_VERSION")).expect("package version");
    Ok(newer(parse(&bytes, source)?, &current, install))
}

pub fn enabled() -> bool {
    crate::config::update_source().is_some()
}

type Check = tauri::async_runtime::JoinHandle<AppResult<Option<Update>>>;

static EARLY_CHECK: std::sync::Mutex<Option<Check>> = std::sync::Mutex::new(None);

pub fn open_splash(app: &AppHandle) -> tauri::Result<()> {
    if let Some(source) = crate::config::update_source() {
        let task = async move { check(&source, &Install::current()).await };
        *EARLY_CHECK.lock().expect("check lock") = Some(tauri::async_runtime::spawn(task));
    }
    let url = tauri::WebviewUrl::App("splash.html".into());
    tauri::WebviewWindowBuilder::new(app, "splash", url)
        .title("Infernum Launcher")
        .inner_size(360.0, 400.0)
        .resizable(false)
        .maximizable(false)
        .decorations(false)
        .center()
        .build()?;
    Ok(())
}

fn finish(app: &AppHandle) -> AppResult<()> {
    crate::open_main(app).map_err(|err| AppError::new("internal", err.to_string()))?;
    if let Some(splash) = app.get_webview_window("splash") {
        let _ = splash.destroy();
    }
    Ok(())
}

static PENDING: tokio::sync::Mutex<Option<Update>> = tokio::sync::Mutex::const_new(None);

#[tauri::command]
pub async fn update_run(app: AppHandle, on_status: Channel<Status>) -> AppResult<()> {
    let mut pending = PENDING.lock().await;
    let install = Install::current();
    if pending.is_none() {
        let Some(source) = crate::config::update_source() else {
            return finish(&app);
        };
        let _ = on_status.send(Status::Checking);
        let _ = tokio::fs::remove_dir_all(app.state::<AppState>().paths.updates_dir()).await;
        if let Install::AppImage(image) = &install
            && let Ok(image) = tokio::fs::canonicalize(image).await
        {
            let _ = tokio::fs::remove_dir_all(download_dir(&image)).await;
        }
        let early = EARLY_CHECK.lock().expect("check lock").take();
        let result = match early {
            Some(task) => task
                .await
                .unwrap_or_else(|err| Err(AppError::new("internal", err.to_string()))),
            None => check(&source, &install).await,
        };
        *pending = result
            .inspect_err(|err| log::warn!("update check failed: {err}"))
            .unwrap_or_default();
    }
    let Some(update) = pending.clone() else {
        return finish(&app);
    };
    let version = update.version.to_string();
    let Some(file) = update.file else {
        log::info!("version {version} has to be installed by hand");
        let _ = on_status.send(Status::Manual { version });
        return Ok(());
    };
    log::info!("updating to {version}");
    let result = apply(&app, &install, &version, &file, &on_status).await;
    result.inspect_err(|err| log::error!("update to {version} failed: {err}"))
}

#[derive(Serialize)]
pub struct Available {
    version: String,
    manual: bool,
}

#[tauri::command]
pub async fn update_check() -> AppResult<Option<Available>> {
    let source = crate::config::update_source()
        .ok_or_else(|| AppError::new("updates_disabled", "this build has no update keys"))?;
    let update = check(&source, &Install::current()).await?;
    Ok(update.map(|u| Available {
        version: u.version.to_string(),
        manual: u.file.is_none(),
    }))
}

#[tauri::command]
pub fn update_restart(app: AppHandle) -> AppResult<()> {
    let state = app.state::<AppState>();
    let launching = state.launch_lock.try_lock().is_err();
    if launching || state.running().is_some() {
        return Err(AppError::new("already_running", "the game is open"));
    }
    app.request_restart();
    Ok(())
}

async fn apply(
    app: &AppHandle,
    install: &Install,
    version: &str,
    file: &File,
    on_status: &Channel<Status>,
) -> AppResult<()> {
    let mut done = 0;
    let mut shown = None;
    let progress = |bytes: u64| {
        done += bytes;
        let percent = done * 100 / file.size.max(1);
        if shown != Some(percent) {
            shown = Some(percent);
            let _ = on_status.send(Status::Downloading {
                version: version.to_string(),
                percent,
            });
        }
    };
    let installing = || {
        let _ = on_status.send(Status::Installing {
            version: version.to_string(),
        });
    };
    match install {
        Install::Nsis => {
            let dir = app.state::<AppState>().paths.updates_dir();
            let setup = dir.join("infernum-launcher-setup.exe");
            download(file, &setup, progress).await?;
            installing();
            std::process::Command::new(&setup)
                .args(["/P", "/R", "/UPDATE"])
                .spawn()?;
            app.exit(0);
        }
        Install::AppImage(image) => {
            replace_appimage(file, image, progress).await?;
            installing();
            app.request_restart();
        }
        Install::Manual => {}
    }
    Ok(())
}

async fn download(
    file: &File,
    dest: &std::path::Path,
    on_bytes: impl FnMut(u64) + Send,
) -> AppResult<()> {
    download_verified(
        &file.url,
        dest,
        Expected::Sha512(&file.sha512),
        Size::Exact(file.size),
        &CancellationToken::new(),
        on_bytes,
    )
    .await
}

fn download_dir(image: &std::path::Path) -> PathBuf {
    image.with_file_name(".infernum-launcher-update")
}

async fn replace_appimage(
    file: &File,
    image: &std::path::Path,
    on_bytes: impl FnMut(u64) + Send,
) -> AppResult<()> {
    let image = tokio::fs::canonicalize(image).await?;
    let dir = download_dir(&image);
    let result = download_and_swap(file, &image, &dir.join("new.AppImage"), on_bytes).await;
    let _ = tokio::fs::remove_dir_all(&dir).await;
    result
}

async fn download_and_swap(
    file: &File,
    image: &std::path::Path,
    new: &std::path::Path,
    on_bytes: impl FnMut(u64) + Send,
) -> AppResult<()> {
    download(file, new, on_bytes).await?;
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let mode = tokio::fs::metadata(image).await?.permissions().mode() | 0o100;
        tokio::fs::set_permissions(new, std::fs::Permissions::from_mode(mode)).await?;
    }
    tokio::fs::rename(new, image).await?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    const LATEST: &str = include_str!("testdata/latest.json");
    const KEY: &str = include_str!("testdata/updates.pub");
    const MLDSA_KEY: &str = include_str!("testdata/updates.mldsa.pub");
    const OTHER_MLDSA_KEY: &str = include_str!("testdata/other.mldsa.pub");

    fn source(public_key: &str, mldsa_key: &str) -> Source {
        Source {
            url: String::new(),
            public_key: public_key.into(),
            mldsa_key: mldsa_key.into(),
        }
    }

    fn code(json: &serde_json::Value, source: &Source) -> &'static str {
        parse(json.to_string().as_bytes(), source).unwrap_err().code
    }

    #[test]
    fn reads_what_the_release_tool_signs() {
        let manifest = parse(LATEST.as_bytes(), &source(KEY, MLDSA_KEY)).unwrap();
        assert_eq!(manifest.version, Version::new(1, 2, 3));
        let install = Install::AppImage("/x".into());
        let old = Version::new(1, 2, 2);
        for install in [install, Install::Nsis] {
            let manifest = parse(LATEST.as_bytes(), &source(KEY, MLDSA_KEY)).unwrap();
            let file = newer(manifest, &old, &install).unwrap().file.unwrap();
            assert!(file.url.starts_with("https://github.com/"));
            assert_eq!(file.sha512.len(), 128);
        }
    }

    #[test]
    fn both_signatures_are_required() {
        let good: serde_json::Value = serde_json::from_str(LATEST).unwrap();
        let keys = source(KEY, MLDSA_KEY);
        let manifest = good["manifest"].as_str().unwrap();
        for (field, value) in [
            ("manifest", manifest.replace("1.2.3", "9.9.9")),
            ("minisign", String::new()),
            ("mldsa", String::new()),
        ] {
            let mut edited = good.clone();
            edited[field] = value.into();
            assert_eq!(code(&edited, &keys), "update_signature", "{field}");
        }
        for keys in [
            source(KEY, OTHER_MLDSA_KEY),
            source(KEY, ""),
            source("", MLDSA_KEY),
        ] {
            assert_eq!(code(&good, &keys), "update_signature");
        }
    }

    #[test]
    fn only_newer_versions_update() {
        let update = |current: &str, install: Install| {
            let manifest = parse(LATEST.as_bytes(), &source(KEY, MLDSA_KEY)).unwrap();
            newer(manifest, &Version::parse(current).unwrap(), &install)
        };
        assert!(update("1.2.3", Install::Nsis).is_none());
        assert!(update("1.10.0", Install::Nsis).is_none());
        assert!(update("1.2.2", Install::Nsis).unwrap().file.is_some());
        assert!(update("1.2.2", Install::Manual).unwrap().file.is_none());
    }

    #[test]
    fn ignores_the_appimage_of_another_app() {
        let linux = |image: Option<&str>, dir: Option<&str>, exe: &str| {
            Install::linux(image.map(Into::into), dir.map(Into::into), Some(exe.into()))
        };
        let mount = Some("/tmp/.mount_InfeX/");
        let image = Some("/home/a/Infernum.AppImage");
        assert_eq!(
            linux(image, mount, "/tmp/.mount_InfeX/usr/bin/infernum-launcher"),
            Install::AppImage("/home/a/Infernum.AppImage".into())
        );
        let exe = "/usr/bin/infernum-launcher";
        assert_eq!(linux(image, mount, exe), Install::Manual);
        assert_eq!(linux(image, Some(""), exe), Install::Manual);
        assert_eq!(linux(None, None, exe), Install::Manual);
    }

    #[cfg(unix)]
    #[test]
    fn finds_the_appimage_through_a_linked_temp_folder() {
        let dir = tempfile::tempdir().unwrap();
        let real = dir.path().canonicalize().unwrap().join("real");
        std::fs::create_dir_all(real.join(".mount_x")).unwrap();
        let link = dir.path().join("link");
        std::os::unix::fs::symlink(&real, &link).unwrap();
        let install = Install::linux(
            Some("/home/a/app.AppImage".into()),
            Some(link.join(".mount_x")),
            Some(real.join(".mount_x/usr/bin/infernum-launcher")),
        );
        assert_eq!(install, Install::AppImage("/home/a/app.AppImage".into()));
    }

    #[cfg(unix)]
    #[tokio::test]
    async fn the_appimage_is_replaced_only_by_the_signed_file() {
        use std::os::unix::fs::PermissionsExt;
        let dir = tempfile::tempdir().unwrap();
        let image = dir.path().join("app.AppImage");
        std::fs::write(&image, b"old").unwrap();
        std::fs::set_permissions(&image, std::fs::Permissions::from_mode(0o755)).unwrap();
        let src = tempfile::NamedTempFile::new().unwrap();
        std::fs::write(src.path(), b"new").unwrap();
        let mut file = File {
            url: format!("file://{}", src.path().display()),
            size: 3,
            sha512: crate::net::sha512_hex(b"evil"),
        };

        assert!(replace_appimage(&file, &image, |_| {}).await.is_err());
        assert_eq!(std::fs::read(&image).unwrap(), b"old");
        assert!(!download_dir(&image).exists());

        file.sha512 = crate::net::sha512_hex(b"new");
        replace_appimage(&file, &image, |_| {}).await.unwrap();
        assert_eq!(std::fs::read(&image).unwrap(), b"new");
        let mode = std::fs::metadata(&image).unwrap().permissions().mode();
        assert_eq!(mode & 0o777, 0o755);
        assert_eq!(std::fs::read_dir(dir.path()).unwrap().count(), 1);
    }
}
