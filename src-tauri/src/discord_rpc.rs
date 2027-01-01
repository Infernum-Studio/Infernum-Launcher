use std::io;
use std::time::Duration;

use serde_json::{Value, json};
use tokio::io::{AsyncRead, AsyncReadExt, AsyncWrite, AsyncWriteExt};
use tokio::sync::watch;

use crate::mod_status::Place;
use crate::state::AppState;

const RETRY: Duration = Duration::from_secs(60);
const HANDSHAKE_TIMEOUT: Duration = Duration::from_secs(10);
const MAX_FRAME: usize = 64 * 1024;

const OP_HANDSHAKE: u32 = 0;
const OP_FRAME: u32 = 1;
const OP_CLOSE: u32 = 2;
const OP_PING: u32 = 3;
const OP_PONG: u32 = 4;

#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub enum Presence {
    #[default]
    Off,
    Idle,
    Playing {
        name: String,
        image: Option<String>,
        text: Option<String>,
        since: u64,
        place: Option<Place>,
    },
}

impl Presence {
    fn activity(&self) -> Value {
        match self {
            Self::Off => Value::Null,
            Self::Idle => json!({
                "details": "En el launcher",
                "assets": { "large_image": "launcher" },
            }),
            Self::Playing {
                name,
                image,
                text,
                since,
                place,
            } => {
                let mut activity = json!({ "name": name, "timestamps": { "start": since } });
                if let Some(place) = place {
                    activity["details"] = json!(match place {
                        Place::Menu => "En el menú",
                        Place::Server => "En el servidor",
                    });
                }
                if let Some(image) = image {
                    activity["assets"] = json!({ "large_image": image });
                    if let Some(text) = text {
                        activity["assets"]["large_text"] = json!(text);
                    }
                }
                activity
            }
        }
    }
}

pub async fn refresh(state: &AppState) {
    let presence = if !state.settings.read().await.discord_rpc {
        Presence::Off
    } else if let Some(running) = state.running() {
        let event = crate::events::get(&state.paths, &running.event_id)
            .await
            .ok();
        let name = event
            .as_ref()
            .and_then(|e| e.name.get("es").or_else(|| e.name.values().next()).cloned());
        let discord = event.map(|e| e.discord).unwrap_or_default();
        Presence::Playing {
            name: name.unwrap_or_else(|| running.event_id.clone()),
            image: discord.large_image,
            text: discord.large_text,
            since: running.handle.started_at(),
            place: running.place,
        }
    } else {
        Presence::Idle
    };
    state.presence.send_if_modified(|current| {
        let changed = *current != presence;
        *current = presence;
        changed
    });
}

pub async fn run(mut presence: watch::Receiver<Presence>) {
    loop {
        if presence.wait_for(|p| *p != Presence::Off).await.is_err() {
            return;
        }
        if let Some(io) = connect().await {
            match session(io, &mut presence).await {
                Ok(()) => continue,
                Err(err) => log::debug!("discord rpc: {err}"),
            }
        }
        tokio::select! {
            _ = tokio::time::sleep(RETRY) => {}
            _ = presence.changed() => {}
        }
    }
}

#[cfg(unix)]
fn socket_paths(dirs: &[std::path::PathBuf]) -> Vec<std::path::PathBuf> {
    const APPS: &[&str] = &[
        "",
        "app/com.discordapp.Discord",
        "snap.discord",
        ".flatpak/dev.vencord.Vesktop/xdg-run",
    ];
    dirs.iter()
        .flat_map(|dir| APPS.iter().map(move |app| dir.join(app)))
        .flat_map(|dir| (0..10).map(move |n| dir.join(format!("discord-ipc-{n}"))))
        .collect()
}

#[cfg(unix)]
async fn connect() -> Option<tokio::net::UnixStream> {
    let mut dirs: Vec<std::path::PathBuf> = ["XDG_RUNTIME_DIR", "TMPDIR"]
        .iter()
        .filter_map(std::env::var_os)
        .map(Into::into)
        .collect();
    dirs.push("/tmp".into());
    for path in socket_paths(&dirs) {
        if let Ok(stream) = tokio::net::UnixStream::connect(&path).await {
            return Some(stream);
        }
    }
    None
}

#[cfg(windows)]
async fn connect() -> Option<tokio::net::windows::named_pipe::NamedPipeClient> {
    (0..10).find_map(|n| {
        tokio::net::windows::named_pipe::ClientOptions::new()
            .open(format!(r"\\?\pipe\discord-ipc-{n}"))
            .ok()
    })
}

async fn write_frame(io: &mut (impl AsyncWrite + Unpin), op: u32, body: &[u8]) -> io::Result<()> {
    let mut frame = Vec::with_capacity(8 + body.len());
    frame.extend_from_slice(&op.to_le_bytes());
    frame.extend_from_slice(&(body.len() as u32).to_le_bytes());
    frame.extend_from_slice(body);
    io.write_all(&frame).await?;
    io.flush().await
}

fn take_frame(buf: &mut Vec<u8>) -> io::Result<Option<(u32, Vec<u8>)>> {
    let Some((header, rest)) = buf.split_first_chunk::<8>() else {
        return Ok(None);
    };
    let op = u32::from_le_bytes([header[0], header[1], header[2], header[3]]);
    let len = u32::from_le_bytes([header[4], header[5], header[6], header[7]]) as usize;
    if len > MAX_FRAME {
        return Err(io::Error::other("frame too large"));
    }
    if rest.len() < len {
        return Ok(None);
    }
    let body = rest[..len].to_vec();
    buf.drain(..8 + len);
    Ok(Some((op, body)))
}

async fn send_activity(io: &mut (impl AsyncWrite + Unpin), presence: &Presence) -> io::Result<()> {
    let command = json!({
        "cmd": "SET_ACTIVITY",
        "args": { "pid": std::process::id(), "activity": presence.activity() },
        "nonce": uuid::Uuid::new_v4().to_string(),
    });
    write_frame(io, OP_FRAME, command.to_string().as_bytes()).await
}

async fn session(
    mut io: impl AsyncRead + AsyncWrite + Unpin,
    presence: &mut watch::Receiver<Presence>,
) -> io::Result<()> {
    let hello = json!({ "v": 1, "client_id": crate::discord_auth::DISCORD_CLIENT_ID });
    write_frame(&mut io, OP_HANDSHAKE, hello.to_string().as_bytes()).await?;
    let mut buf = Vec::new();
    let mut ready = false;
    let timeout = tokio::time::sleep(HANDSHAKE_TIMEOUT);
    tokio::pin!(timeout);
    loop {
        let mut update = false;
        tokio::select! {
            read = io.read_buf(&mut buf) => {
                if read? == 0 {
                    return Err(io::ErrorKind::UnexpectedEof.into());
                }
            }
            changed = presence.changed(), if ready => {
                changed.map_err(io::Error::other)?;
                update = true;
            }
            _ = &mut timeout, if !ready => return Err(io::ErrorKind::TimedOut.into()),
        }
        while let Some((op, body)) = take_frame(&mut buf)? {
            match op {
                OP_PING => write_frame(&mut io, OP_PONG, &body).await?,
                OP_CLOSE => return Err(io::Error::other(String::from_utf8_lossy(&body))),
                OP_FRAME => {
                    let message: Value = serde_json::from_slice(&body).unwrap_or_default();
                    match message["evt"].as_str() {
                        Some("READY") if !ready => {
                            ready = true;
                            update = true;
                        }
                        Some("ERROR") => {
                            log::warn!("discord rpc: {}", message["data"]["message"])
                        }
                        _ => {}
                    }
                }
                _ => {}
            }
        }
        if update {
            let current = presence.borrow_and_update().clone();
            send_activity(&mut io, &current).await?;
            if current == Presence::Off {
                return Ok(());
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use tokio::io::DuplexStream;

    async fn read_frame(io: &mut DuplexStream) -> (u32, Value) {
        let mut header = [0; 8];
        io.read_exact(&mut header).await.unwrap();
        let op = u32::from_le_bytes(header[..4].try_into().unwrap());
        let len = u32::from_le_bytes(header[4..].try_into().unwrap());
        let mut body = vec![0; len as usize];
        io.read_exact(&mut body).await.unwrap();
        (op, serde_json::from_slice(&body).unwrap())
    }

    fn playing() -> Presence {
        Presence::Playing {
            name: "HellCraft 2".into(),
            image: Some("hc2".into()),
            text: None,
            since: 1_790_000_000,
            place: Some(Place::Server),
        }
    }

    #[tokio::test]
    async fn follows_the_game_until_disabled() {
        let (client, mut discord) = tokio::io::duplex(4096);
        let (tx, mut rx) = watch::channel(Presence::Idle);
        let task = tokio::spawn(async move { session(client, &mut rx).await });

        let (op, hello) = read_frame(&mut discord).await;
        assert_eq!((op, &hello["v"]), (OP_HANDSHAKE, &json!(1)));
        assert_eq!(hello["client_id"], crate::discord_auth::DISCORD_CLIENT_ID);

        // La respuesta llega partida en dos
        let mut ready = Vec::new();
        write_frame(&mut ready, OP_FRAME, br#"{"evt":"READY"}"#)
            .await
            .unwrap();
        discord.write_all(&ready[..5]).await.unwrap();
        tokio::task::yield_now().await;
        discord.write_all(&ready[5..]).await.unwrap();
        let (_, idle) = read_frame(&mut discord).await;
        assert_eq!(idle["cmd"], "SET_ACTIVITY");
        assert_eq!(idle["args"]["activity"]["details"], "En el launcher");
        assert_eq!(
            idle["args"]["activity"]["assets"]["large_image"],
            "launcher"
        );

        write_frame(&mut discord, OP_PING, b"{}").await.unwrap();
        assert_eq!(read_frame(&mut discord).await.0, OP_PONG);

        tx.send(playing()).unwrap();
        let (_, game) = read_frame(&mut discord).await;
        assert_eq!(
            game["args"]["activity"],
            json!({
                "name": "HellCraft 2",
                "details": "En el servidor",
                "timestamps": { "start": 1_790_000_000 },
                "assets": { "large_image": "hc2" },
            })
        );

        tx.send(Presence::Off).unwrap();
        assert!(read_frame(&mut discord).await.1["args"]["activity"].is_null());
        assert!(task.await.unwrap().is_ok());
    }

    #[tokio::test]
    async fn closing_discord_ends_the_session_with_an_error() {
        let (client, mut discord) = tokio::io::duplex(4096);
        let (_tx, mut rx) = watch::channel(Presence::Idle);
        let task = tokio::spawn(async move { session(client, &mut rx).await });
        read_frame(&mut discord).await;
        write_frame(&mut discord, OP_CLOSE, br#"{"code":4000}"#)
            .await
            .unwrap();
        assert!(task.await.unwrap().is_err());

        assert!(take_frame(&mut vec![1, 0, 0, 0, 0xff, 0xff, 0xff, 0xff]).is_err());
    }

    #[cfg(unix)]
    #[test]
    fn looks_in_flatpak_and_snap_folders() {
        let paths = socket_paths(&["/run/user/1000".into(), "/tmp".into()]);
        for expected in [
            "/run/user/1000/discord-ipc-0",
            "/run/user/1000/app/com.discordapp.Discord/discord-ipc-0",
            "/run/user/1000/snap.discord/discord-ipc-9",
            "/run/user/1000/.flatpak/dev.vencord.Vesktop/xdg-run/discord-ipc-0",
            "/tmp/discord-ipc-1",
        ] {
            assert!(
                paths.iter().any(|p| p == std::path::Path::new(expected)),
                "{expected}"
            );
        }
    }
}
