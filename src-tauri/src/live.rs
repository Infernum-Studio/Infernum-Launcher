//! Busca cambios en los eventos cada cierto tiempo y avisa de las noticias importantes

use std::collections::{HashMap, HashSet};
use std::time::Duration;

use tauri::{AppHandle, Emitter, Manager};
use tauri_plugin_notification::NotificationExt;

use crate::events::{self, EventsList, Localized};
use crate::news::{self, NewsItem};
use crate::state::AppState;

const INTERVAL: Duration = Duration::from_secs(60);
const IDLE_TICKS: u32 = 2;

#[derive(Default)]
struct Known(HashMap<String, HashSet<String>>);

impl Known {
    fn take_new(&mut self, event_id: &str, items: Vec<NewsItem>) -> Vec<NewsItem> {
        let first = !self.0.contains_key(event_id);
        let known = self.0.entry(event_id.to_string()).or_default();
        items
            .into_iter()
            .filter(|n| n.notify && known.insert(n.id.clone()) && !first)
            .collect()
    }
}

pub async fn run(app: AppHandle) {
    let paths = app.state::<AppState>().paths.clone();
    app.notification()
        .on_action({
            let app = app.clone();
            move |_| show_window(&app)
        })
        .unwrap_or_else(|err| log::warn!("notification clicks: {err}"));

    let mut known = Known::default();
    if let Ok(list) = events::list(&paths, false).await {
        check_news(&app, &mut known, &list).await;
    }
    let mut ticks = 0;
    loop {
        tokio::time::sleep(INTERVAL).await;
        ticks += 1;
        if ticks < IDLE_TICKS && !focused(&app) {
            continue;
        }
        ticks = 0;
        if let Ok(list) = events::list(&paths, true).await {
            let _ = app.emit("events://updated", &list);
            check_news(&app, &mut known, &list).await;
        }
    }
}

pub fn show_window(app: &AppHandle) {
    if let Some(window) = app.get_webview_window("main") {
        let _ = window.show();
        let _ = window.unminimize();
        let _ = window.set_focus();
    }
}

async fn check_news(app: &AppHandle, known: &mut Known, list: &EventsList) {
    let state = app.state::<AppState>();
    for event in &list.events {
        let Ok(items) = news::list(&state.paths, event).await else {
            continue;
        };
        let new = known.take_new(&event.id, items);
        if new.is_empty() || !state.settings.read().await.news_notifications || focused(app) {
            continue;
        }
        for item in new {
            let shown = app
                .notification()
                .builder()
                .title(text(&item.title).unwrap_or(&item.id))
                .body(text(&event.name).unwrap_or(&event.id))
                .show();
            if let Err(err) = shown {
                log::warn!("news notification: {err}");
            }
        }
    }
}

fn focused(app: &AppHandle) -> bool {
    app.get_webview_window("main")
        .is_some_and(|w| w.is_focused().unwrap_or(false))
}

fn text(text: &Localized) -> Option<&str> {
    text.get("es")
        .or_else(|| text.values().next())
        .map(String::as_str)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn items(list: &[(&str, bool)]) -> Vec<NewsItem> {
        list.iter()
            .map(|(id, notify)| {
                serde_json::from_value(serde_json::json!({
                    "id": id, "date": "2026-12-22", "title": {"es": id}, "notify": notify
                }))
                .unwrap()
            })
            .collect()
    }

    #[test]
    fn only_new_important_news_notify_once() {
        let mut known = Known::default();
        let mut new = |event: &str, list: &[(&str, bool)]| -> Vec<String> {
            let new = known.take_new(event, items(list));
            new.into_iter().map(|n| n.id).collect()
        };
        assert!(new("hc", &[("old", true)]).is_empty(), "al abrir");
        assert_eq!(
            new("hc", &[("b", true), ("a", false), ("old", true)]),
            ["b"]
        );
        assert!(new("hc", &[("b", true), ("a", false)]).is_empty());
        assert_eq!(new("hc", &[("a", true)]), ["a"], "marcada al editarla");
        assert!(new("hc", &[]).is_empty());
        assert!(new("hc", &[("a", true)]).is_empty(), "borrada y restaurada");

        assert!(new("empty", &[]).is_empty());
        assert_eq!(new("empty", &[("first", true)]), ["first"]);
    }
}
