use serde::{Deserialize, Serialize};

use crate::error::{AppError, AppResult};
use crate::events::{Event, Localized};
use crate::paths::Paths;

const SCHEMA_VERSION: u32 = 1;
const MAX_BYTES: usize = 2 * 1024 * 1024;

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct NewsItem {
    pub id: String,
    pub date: chrono::NaiveDate,
    pub title: Localized,
    #[serde(default)]
    pub body: Localized,
    pub image: Option<String>,
    /// Muestra una notificación del sistema
    #[serde(default)]
    pub notify: bool,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct NewsFile {
    schema_version: u32,
    items: Vec<NewsItem>,
}

fn parse(bytes: &[u8]) -> AppResult<Vec<NewsItem>> {
    let file: NewsFile = serde_json::from_slice(bytes)?;
    if file.schema_version > SCHEMA_VERSION {
        return Err(AppError::new(
            "launcher_outdated",
            format!(
                "news schema {} is newer than supported",
                file.schema_version
            ),
        ));
    }
    Ok(file.items)
}

pub async fn list(paths: &Paths, event: &Event) -> AppResult<Vec<NewsItem>> {
    let cache = paths.news_cache(&event.id);
    let (Some(url), Some(sha512)) = (&event.news_url, &event.news_sha512) else {
        let _ = tokio::fs::remove_file(&cache).await;
        return Ok(Vec::new());
    };
    let matches = |bytes: &[u8]| crate::net::sha512_hex(bytes).eq_ignore_ascii_case(sha512);
    if let Ok(bytes) = tokio::fs::read(&cache).await
        && matches(&bytes)
    {
        return parse(&bytes);
    }
    let bytes = crate::net::fetch_bytes(url, MAX_BYTES).await?;
    if !matches(&bytes) {
        return Err(AppError::integrity(format!("{url}: hash mismatch")));
    }
    crate::paths::write_atomic(&cache, &bytes).await?;
    parse(&bytes)
}

pub async fn check_link(paths: &Paths, event: &Event, link: &str) -> AppResult<String> {
    let listed = link.starts_with("https://")
        && list(paths, event)
            .await?
            .iter()
            .any(|item| item.body.values().any(|body| body.contains(link)));
    reqwest::Url::parse(link)
        .ok()
        .filter(|url| listed && url.scheme() == "https")
        .map(String::from)
        .ok_or_else(|| AppError::new("invalid_input", "link not in the news"))
}

#[cfg(test)]
mod tests {
    use super::*;

    const NEWS: &str = r#"{"schemaVersion":1,"items":[{"id":"a","date":"2026-12-22","title":{"es":"A"},"body":{"es":"[x](https://discord.gg/x) http://plain.example"}}]}"#;

    fn publish(dir: &std::path::Path, news: Option<(&str, &str)>) -> Event {
        let mut event = serde_json::json!({
            "id": "hc", "status": "live", "packUrl": "", "packSha512": "", "packVersion": "1"
        });
        if let Some((served, signed)) = news {
            let file = dir.join("news.json");
            std::fs::write(&file, served).unwrap();
            event["newsUrl"] = format!("file://{}", file.display()).into();
            event["newsSha512"] = crate::net::sha512_hex(signed.as_bytes()).into();
        }
        serde_json::from_value(event).unwrap()
    }

    #[tokio::test]
    async fn edits_and_deletions_replace_the_cached_news() {
        let dir = tempfile::tempdir().unwrap();
        let paths = Paths::new(dir.path().join("root"));
        let event = publish(dir.path(), Some((NEWS, NEWS)));
        assert_eq!(list(&paths, &event).await.unwrap()[0].id, "a");

        std::fs::remove_file(dir.path().join("news.json")).unwrap();
        assert_eq!(list(&paths, &event).await.unwrap().len(), 1, "sin conexión");

        let edited = NEWS.replace(r#""es":"A""#, r#""es":"B""#);
        let event = publish(dir.path(), Some((&edited, &edited)));
        assert_eq!(list(&paths, &event).await.unwrap()[0].title["es"], "B");

        let event = publish(dir.path(), None);
        assert!(list(&paths, &event).await.unwrap().is_empty());
        assert!(!paths.news_cache("hc").exists());
    }

    #[tokio::test]
    async fn news_must_match_the_signed_hash() {
        let dir = tempfile::tempdir().unwrap();
        let paths = Paths::new(dir.path().join("root"));
        let tampered = NEWS.replace("discord.gg", "evil.example");
        let event = publish(dir.path(), Some((&tampered, NEWS)));
        assert_eq!(
            list(&paths, &event).await.unwrap_err().code,
            "hash_mismatch"
        );
        assert!(!paths.news_cache("hc").exists());
    }

    #[tokio::test]
    async fn only_https_links_from_the_news_open() {
        let dir = tempfile::tempdir().unwrap();
        let paths = Paths::new(dir.path().join("root"));
        let news = NEWS.replace(
            "[x](",
            r#"https://x.com/a|b [q](https://x.com/a\"b) [e](https://es.wikipedia.org/wiki/España) [x]("#,
        );
        let event = publish(dir.path(), Some((&news, &news)));
        for (link, opened) in [
            ("https://discord.gg/x", "https://discord.gg/x"),
            ("https://x.com/a|b", "https://x.com/a|b"),
            ("https://x.com/a\"b", "https://x.com/a%22b"),
            (
                "https://es.wikipedia.org/wiki/España",
                "https://es.wikipedia.org/wiki/Espa%C3%B1a",
            ),
        ] {
            assert_eq!(check_link(&paths, &event, link).await.unwrap(), opened);
        }
        for bad in [
            "https://evil.example",
            "https://",
            "http://plain.example",
            "file:///etc/passwd",
        ] {
            assert!(check_link(&paths, &event, bad).await.is_err(), "{bad}");
        }
    }
}
