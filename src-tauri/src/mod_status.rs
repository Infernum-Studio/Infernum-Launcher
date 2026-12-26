//! Lo que el mod del evento escribe en infernum/status.json mientras el juego
//! está abierto (tiempo jugado y si está en menú o servidor)

use std::path::{Path, PathBuf};

use serde::Deserialize;

const MAX_BYTES: u64 = 4096;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Place {
    Menu,
    Server,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ModStatus {
    version: u32,
    pid: u32,
    #[serde(rename = "state")]
    pub place: Place,
    pub total_seconds: Option<u64>,
}

fn file(game_dir: &Path) -> PathBuf {
    game_dir.join("infernum").join("status.json")
}

pub async fn read(game_dir: &Path, pid: Option<u32>) -> Option<ModStatus> {
    use tokio::io::AsyncReadExt;
    let opened = tokio::fs::File::open(file(game_dir)).await.ok()?;
    let mut bytes = Vec::new();
    opened.take(MAX_BYTES).read_to_end(&mut bytes).await.ok()?;
    let status: ModStatus = serde_json::from_slice(&bytes).ok()?;
    (status.version == 1 && pid.is_none_or(|pid| pid == status.pid)).then_some(status)
}

pub async fn clear(game_dir: &Path) {
    let _ = tokio::fs::remove_file(file(game_dir)).await;
}

#[cfg(test)]
mod tests {
    use super::*;

    async fn write(dir: &Path, text: &str) {
        tokio::fs::create_dir_all(dir.join("infernum"))
            .await
            .unwrap();
        tokio::fs::write(file(dir), text).await.unwrap();
    }

    #[tokio::test]
    async fn reads_what_the_mod_writes() {
        let dir = tempfile::tempdir().unwrap();
        let dir = dir.path();
        assert!(read(dir, None).await.is_none());

        write(
            dir,
            r#"{"version":1,"pid":123,"state":"menu","totalSeconds":null}"#,
        )
        .await;
        let menu = read(dir, Some(123)).await.unwrap();
        assert_eq!((menu.place, menu.total_seconds), (Place::Menu, None));
        assert!(read(dir, Some(124)).await.is_none(), "otra partida");

        write(
            dir,
            r#"{"version":1,"pid":123,"state":"server","totalSeconds":48210}"#,
        )
        .await;
        let server = read(dir, None).await.unwrap();
        assert_eq!(
            (server.place, server.total_seconds),
            (Place::Server, Some(48210))
        );

        for bad in [
            "",
            r#"{"version":2,"pid":123,"state":"menu","totalSeconds":null}"#,
            r#"{"version":1,"pid":123,"state":"menu","totalSeconds":-5}"#,
        ] {
            write(dir, bad).await;
            assert!(read(dir, None).await.is_none(), "{bad}");
        }

        clear(dir).await;
        assert!(!file(dir).exists());
    }
}
