//! Tiempo jugado por cada cuenta en cada evento, medido por un mod en el servidor.
//! Aquí solo se guarda los datos que da el mod para mostarlos

use std::collections::BTreeMap;
use std::path::PathBuf;

use serde::{Deserialize, Serialize};
use tokio::sync::Mutex;

use crate::paths::Paths;

const VERSION: u32 = 2;

pub type Totals = BTreeMap<String, BTreeMap<String, u64>>;

static LOCK: Mutex<()> = Mutex::const_new(());

#[derive(Debug, Default, Serialize, Deserialize)]
struct Playtime {
    version: u32,
    totals: Totals,
}

fn file(paths: &Paths) -> PathBuf {
    paths.root.join("playtime.json")
}

async fn load(paths: &Paths) -> Totals {
    let Ok(bytes) = tokio::fs::read(file(paths)).await else {
        return Totals::new();
    };
    serde_json::from_slice::<Playtime>(&bytes)
        .ok()
        .filter(|p| p.version == VERSION)
        .map(|p| p.totals)
        .unwrap_or_default()
}

/// Devuelve si el tiempo total ha cambiado
pub async fn set(paths: &Paths, account_id: &str, event_id: &str, seconds: u64) -> bool {
    let _guard = LOCK.lock().await;
    let mut totals = load(paths).await;
    let account = totals.entry(account_id.to_string()).or_default();
    if account.insert(event_id.to_string(), seconds) == Some(seconds) {
        return false;
    }
    let saved = Playtime {
        version: VERSION,
        totals,
    };
    let result = match serde_json::to_vec(&saved) {
        Ok(bytes) => crate::paths::write_atomic(&file(paths), &bytes).await,
        Err(err) => Err(err.into()),
    };
    if let Err(err) = result {
        log::warn!("no se pudo guardar el tiempo de juego: {err}");
    }
    true
}

pub async fn totals(paths: &Paths) -> Totals {
    let _guard = LOCK.lock().await;
    let mut totals = load(paths).await;
    for seconds in totals.values_mut().flat_map(|events| events.values_mut()) {
        *seconds /= 60;
    }
    totals
}

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test]
    async fn drops_the_old_measurements_and_keeps_each_account_apart() {
        let dir = tempfile::tempdir().unwrap();
        let paths = Paths::new(dir.path().to_path_buf());
        let old = r#"{"installId":null,"lastAttempt":null,"totals":{"hc":9000},"days":{},"session":null}"#;
        tokio::fs::write(file(&paths), old).await.unwrap();
        assert!(totals(&paths).await.is_empty());

        assert!(set(&paths, "ana", "hc", 150).await);
        assert!(!set(&paths, "ana", "hc", 150).await);
        assert!(set(&paths, "ana", "other", 60).await);
        assert!(set(&paths, "leo", "hc", 600).await);
        assert_eq!(
            serde_json::to_value(totals(&paths).await).unwrap(),
            serde_json::json!({ "ana": { "hc": 2, "other": 1 }, "leo": { "hc": 10 } })
        );
    }
}
