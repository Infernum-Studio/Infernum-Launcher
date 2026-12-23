//! Tiempo jugado en cada evento y las estadísticas por evento y día (UTC)
//!
//! Se cuenta mientras el juego está abierto. Los días terminados se envían,
//! como mucho una vez al día, al abrir el launcher

use std::collections::BTreeMap;
use std::path::PathBuf;
use std::time::Duration;

use chrono::{DateTime, NaiveDate, TimeDelta, Utc};
use serde::{Deserialize, Serialize};
use tokio::sync::Mutex;

use crate::paths::Paths;

pub const TICK: Duration = Duration::from_secs(60);
const KEEP_DAYS: TimeDelta = TimeDelta::days(60);
const MAX_ENTRIES: usize = 30;

static LOCK: Mutex<()> = Mutex::const_new(());

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
struct Session {
    event_id: String,
    started: u64,
    counted_until: DateTime<Utc>,
}

#[derive(Debug, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
struct Playtime {
    install_id: Option<uuid::Uuid>,
    last_attempt: Option<NaiveDate>,
    totals: BTreeMap<String, i64>,
    days: BTreeMap<NaiveDate, BTreeMap<String, i64>>,
    session: Option<Session>,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
struct Entry {
    date: NaiveDate,
    event_id: String,
    minutes: i64,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
struct Report {
    install_id: uuid::Uuid,
    days: Vec<Entry>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Count {
    Running,
    End,
}

impl Playtime {
    fn count(&mut self, event_id: &str, started: u64, when: Count, now: DateTime<Utc>) {
        let same = self
            .session
            .take()
            .filter(|s| s.event_id == event_id && s.started.abs_diff(started) <= 2);
        if let Some(session) = same {
            let from = session.counted_until;
            let seconds = (now - from).num_seconds().max(0);
            *self.totals.entry(event_id.to_string()).or_default() += seconds;
            self.credit(event_id, from, now);
        }
        if when != Count::End {
            self.session = Some(Session {
                event_id: event_id.to_string(),
                started,
                counted_until: now,
            });
        }
    }

    fn credit(&mut self, event_id: &str, mut from: DateTime<Utc>, to: DateTime<Utc>) {
        while from < to {
            let day = from.date_naive();
            let midnight = (day + TimeDelta::days(1))
                .and_time(chrono::NaiveTime::MIN)
                .and_utc();
            let until = to.min(midnight);
            *self
                .days
                .entry(day)
                .or_default()
                .entry(event_id.to_string())
                .or_default() += (until - from).num_seconds();
            from = until;
        }
    }

    fn take_report(&mut self, today: NaiveDate) -> Option<Report> {
        self.days.retain(|day, _| *day >= today - KEEP_DAYS);
        if self.last_attempt == Some(today) {
            return None;
        }
        let days: Vec<Entry> = self
            .days
            .range(..today)
            .flat_map(|(date, events)| events.iter().map(move |(id, secs)| (date, id, secs)))
            .map(|(date, id, secs)| Entry {
                date: *date,
                event_id: id.clone(),
                minutes: ((secs + 30) / 60).min(1440),
            })
            .filter(|e| e.minutes > 0)
            .take(MAX_ENTRIES)
            .collect();
        if days.is_empty() {
            return None;
        }
        self.last_attempt = Some(today);
        Some(Report {
            install_id: *self.install_id.get_or_insert_with(uuid::Uuid::new_v4),
            days,
        })
    }

    fn forget_sent(&mut self, sent: &[Entry]) {
        for entry in sent {
            if let Some(events) = self.days.get_mut(&entry.date) {
                events.remove(&entry.event_id);
            }
        }
        self.days.retain(|_, events| !events.is_empty());
    }

    async fn load(paths: &Paths) -> Self {
        match tokio::fs::read(file(paths)).await {
            Ok(bytes) => serde_json::from_slice(&bytes).unwrap_or_default(),
            Err(_) => Self::default(),
        }
    }

    async fn save(&self, paths: &Paths) {
        let result = match serde_json::to_vec(self) {
            Ok(bytes) => crate::paths::write_atomic(&file(paths), &bytes).await,
            Err(err) => Err(err.into()),
        };
        if let Err(err) = result {
            log::warn!("no se pudo guardar el tiempo de juego: {err}");
        }
    }
}

fn file(paths: &Paths) -> PathBuf {
    paths.root.join("playtime.json")
}

pub async fn count(paths: &Paths, event_id: &str, started: u64, when: Count) {
    let _guard = LOCK.lock().await;
    let mut playtime = Playtime::load(paths).await;
    playtime.count(event_id, started, when, Utc::now());
    playtime.save(paths).await;
}

pub async fn totals(paths: &Paths) -> BTreeMap<String, i64> {
    let _guard = LOCK.lock().await;
    let totals = Playtime::load(paths).await.totals;
    totals.into_iter().map(|(id, s)| (id, s / 60)).collect()
}

pub async fn send(paths: &Paths) {
    let base = crate::config::api_base_url();
    if base.starts_with("https://") {
        send_to(paths, &base, Utc::now().date_naive()).await;
    }
}

async fn send_to(paths: &Paths, base: &str, today: NaiveDate) {
    let report = {
        let _guard = LOCK.lock().await;
        let mut playtime = Playtime::load(paths).await;
        let Some(report) = playtime.take_report(today) else {
            return;
        };
        playtime.save(paths).await;
        report
    };
    let result = crate::net::CLIENT
        .post(format!("{}/v1/stats/playtime", base.trim_end_matches('/')))
        .timeout(Duration::from_secs(30))
        .json(&report)
        .send()
        .await;
    match result.map(|r| r.status()) {
        Ok(status) if status.is_success() || matches!(status.as_u16(), 400 | 413) => {
            log::info!("playtime sent: {status}");
            let _guard = LOCK.lock().await;
            let mut playtime = Playtime::load(paths).await;
            if playtime.install_id == Some(report.install_id) {
                playtime.forget_sent(&report.days);
                playtime.save(paths).await;
            }
        }
        Ok(status) => log::warn!("playtime answered {status}"),
        Err(err) => log::warn!("playtime not sent: {err}"),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn at(text: &str) -> DateTime<Utc> {
        text.parse().unwrap()
    }

    fn day(text: &str) -> NaiveDate {
        text.parse().unwrap()
    }

    #[test]
    fn splits_a_session_at_midnight() {
        let mut p = Playtime::default();
        p.count("hc", 100, Count::Running, at("2026-12-21T23:58:00Z"));
        p.count("hc", 100, Count::Running, at("2026-12-22T00:01:00Z"));
        p.count("hc", 100, Count::End, at("2026-12-22T00:02:00Z"));
        assert_eq!(p.days[&day("2026-12-21")]["hc"], 120);
        assert_eq!(p.days[&day("2026-12-22")]["hc"], 120);
        assert!(p.session.is_none());
    }

    #[test]
    fn counts_the_whole_gap_of_the_same_game() {
        let mut p = Playtime::default();
        p.count("hc", 100, Count::Running, at("2026-12-22T01:00:00Z"));
        p.count("hc", 101, Count::Running, at("2026-12-22T15:00:00Z"));
        assert_eq!(p.days[&day("2026-12-22")]["hc"], 14 * 3600);
        p.count("hc", 900, Count::Running, at("2026-12-22T16:00:00Z"));
        assert_eq!(p.days[&day("2026-12-22")]["hc"], 14 * 3600, "otra partida");
        p.count("hc", 900, Count::Running, at("2026-12-22T15:00:00Z"));
        assert_eq!(
            p.days[&day("2026-12-22")]["hc"],
            14 * 3600,
            "reloj atrasado"
        );
    }

    fn with_days(days: &[(&str, i64)]) -> Playtime {
        let mut p = Playtime::default();
        for (date, secs) in days {
            p.days
                .insert(day(date), BTreeMap::from([("hc".into(), *secs)]));
        }
        p
    }

    #[test]
    fn reports_only_finished_days_once_a_day() {
        let today = day("2026-12-22");
        let mut p = with_days(&[
            ("2026-09-01", 600),
            ("2026-12-20", 10),
            ("2026-12-21", 90),
            ("2026-12-22", 600),
        ]);
        let report = p.take_report(today).unwrap();
        assert_eq!(
            report.days,
            [Entry {
                date: day("2026-12-21"),
                event_id: "hc".into(),
                minutes: 2
            }]
        );
        assert!(p.take_report(today).is_none());
        let again = p.take_report(day("2026-12-23")).unwrap();
        assert_eq!(again.days.len(), 2, "un envío fallido se repite");
        assert_eq!(again.install_id, report.install_id);
        p.forget_sent(&again.days);
        assert!(p.take_report(day("2026-12-24")).is_none());
    }

    #[test]
    fn a_long_backlog_is_sent_in_parts() {
        let mut p = Playtime::default();
        for i in 1..=40 {
            let date = day("2026-12-22") - TimeDelta::days(i);
            p.days.insert(date, BTreeMap::from([("hc".into(), 60)]));
        }
        let first = p.take_report(day("2026-12-22")).unwrap();
        assert_eq!(first.days.len(), MAX_ENTRIES);
        p.forget_sent(&first.days);
        assert_eq!(p.take_report(day("2026-12-23")).unwrap().days.len(), 10);
    }

    async fn answer(status: &str) -> (String, tokio::task::JoinHandle<String>) {
        use tokio::io::{AsyncReadExt, AsyncWriteExt};
        let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let base = format!("http://{}", listener.local_addr().unwrap());
        let reply = format!("HTTP/1.1 {status}\r\nContent-Length: 0\r\nConnection: close\r\n\r\n");
        let server = tokio::spawn(async move {
            let (mut s, _) = listener.accept().await.unwrap();
            let mut request = Vec::new();
            while !request.ends_with(b"]}") {
                assert_ne!(s.read_buf(&mut request).await.unwrap(), 0);
            }
            s.write_all(reply.as_bytes()).await.unwrap();
            String::from_utf8(request).unwrap()
        });
        (base, server)
    }

    #[tokio::test]
    async fn keeps_the_days_until_the_api_accepts_them() {
        let dir = tempfile::tempdir().unwrap();
        let paths = Paths::new(dir.path().to_path_buf());
        with_days(&[("2026-12-21", 3600)]).save(&paths).await;

        let (base, server) = answer("503 Service Unavailable").await;
        send_to(&paths, &base, day("2026-12-22")).await;
        server.await.unwrap();
        assert_eq!(Playtime::load(&paths).await.days.len(), 1);

        let (base, server) = answer("204 No Content").await;
        send_to(&paths, &base, day("2026-12-23")).await;
        let request = server.await.unwrap();
        assert!(request.starts_with("POST /v1/stats/playtime "), "{request}");
        assert!(
            request.ends_with(r#""days":[{"date":"2026-12-21","eventId":"hc","minutes":60}]}"#),
            "{request}"
        );
        assert!(Playtime::load(&paths).await.days.is_empty());
    }

    #[tokio::test]
    async fn the_total_stays_after_sending() {
        let dir = tempfile::tempdir().unwrap();
        let paths = Paths::new(dir.path().to_path_buf());
        let mut p = Playtime::default();
        p.count("hc", 100, Count::Running, at("2026-12-21T10:00:00Z"));
        p.count("hc", 100, Count::Running, at("2026-12-21T10:01:30Z"));
        let report = p.take_report(day("2026-12-22")).unwrap();
        p.forget_sent(&report.days);
        p.save(&paths).await;
        assert_eq!(totals(&paths).await["hc"], 1);
    }
}
