//! Busca cambios en los eventos cada cierto tiempo y avisa de las noticias importantes

use std::collections::{HashMap, HashSet};
use std::time::Duration;

use tauri::{AppHandle, Emitter, Manager};
use tauri_plugin_notification::NotificationExt;
use tokio::sync::watch;
use tokio::time::Instant;

use crate::events::{self, EventsList, Localized};
use crate::news::{self, NewsItem};
use crate::state::AppState;

const FOCUSED: Duration = Duration::from_secs(60);
const UNFOCUSED: Duration = Duration::from_secs(2 * 60);
const MAINTENANCE: Duration = Duration::from_secs(60 * 60);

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
    let state = app.state::<AppState>();
    let mut focus = state.focus.subscribe();
    let mut checked = Instant::now();
    let mut maintained = checked;
    loop {
        next_check(&mut focus, checked).await;
        checked = Instant::now();
        if maintained.elapsed() >= MAINTENANCE
            && let Some(core) = theseus::State::get_if_initialized()
        {
            maintained = checked;
            tauri::async_runtime::spawn(async move { core.maintain().await });
        }
        match events::list(&paths, true).await {
            Ok(list) => {
                let _ = app.emit("events://updated", &list);
                check_news(&app, &mut known, &list).await;
            }
            Err(err) if err.code == "launcher_outdated" => {
                let _ = app.emit("events://outdated", &err);
            }
            Err(_) => {}
        }
    }
}

async fn next_check(focus: &mut watch::Receiver<bool>, checked: Instant) {
    loop {
        let interval = if *focus.borrow_and_update() {
            FOCUSED
        } else {
            UNFOCUSED
        };
        tokio::select! {
            _ = tokio::time::sleep_until(checked + interval) => return,
            Ok(()) = focus.changed() => {}
        }
    }
}

pub fn show_window(app: &AppHandle) {
    let window = app.get_webview_window("main");
    if let Some(window) = window.or_else(|| app.get_webview_window("splash")) {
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
        if new.is_empty()
            || !state.settings.read().await.news_notifications
            || *state.focus.borrow()
        {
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

    #[tokio::test]
    async fn waits_less_with_focus_and_checks_when_it_returns() {
        let (tx, mut focus) = watch::channel(false);
        let ago = |secs| Instant::now() - Duration::from_secs(secs);
        let mut due = async |checked| {
            tokio::time::timeout(Duration::from_millis(50), next_check(&mut focus, checked))
                .await
                .is_ok()
        };
        assert!(!due(ago(90)).await);
        assert!(due(ago(120)).await);
        tx.send_replace(true);
        assert!(due(ago(90)).await);
        assert!(!due(ago(30)).await);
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
