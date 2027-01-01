macro_rules! build_env {
    ($name:literal, $default:expr) => {
        match option_env!($name) {
            Some(value) => value,
            None => $default,
        }
    };
}

pub const CDN_BASE_URL: &str =
    build_env!("INFERNUM_CDN_BASE_URL", "https://infernum-packs.pages.dev");

pub const MSA_ENABLED: bool = match option_env!("INFERNUM_MSA_ENABLED") {
    Some(v) => !matches!(v.as_bytes(), [b'0'] | [b'f', b'a', b'l', b's', b'e']),
    None => true,
};

pub const API_BASE_URL: &str = build_env!(
    "INFERNUM_API_BASE_URL",
    "https://infernum-api.infernumstudiomc.workers.dev"
);

pub const DISCORD_INVITE_URL: &str = "https://discord.gg/RZuNWDvDQg";
pub const TWITTER_URL: &str = "https://x.com/Infernum_Studio";

pub const SUPPORTED_SCHEMA_VERSION: u32 = 1;

pub const APP_IDENTIFIER: &str = "studio.infernum.launcher";

pub const EVENTS_PUBLIC_KEY: &str = build_env!(
    "INFERNUM_EVENTS_PUBKEY",
    "dW50cnVzdGVkIGNvbW1lbnQ6IG1pbmlzaWduIHB1YmxpYyBrZXk6IDhCQUM3OTAxNkUzMzkwMEQKUldRTmtETnVBWG1zaS9FQ1VrUnN6UmhUQ2lvampwQlV6OW9jUjdYMXVJazIyeHJtRzJmdnV3aEgK"
);

pub const EVENTS_MLDSA_PUBLIC_KEY: &str = build_env!(
    "INFERNUM_EVENTS_MLDSA_PUBKEY",
    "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"
);

const _: () = assert!(
    cfg!(debug_assertions) || !EVENTS_PUBLIC_KEY.is_empty(),
    "se necesita la clave pública para una release de events.json: \
     usa EVENTS_PUBLIC_KEY en config.rs o compila con INFERNUM_EVENTS_PUBKEY"
);

const _: () = assert!(
    cfg!(debug_assertions) || !EVENTS_MLDSA_PUBLIC_KEY.is_empty(),
    "se necesita la clave ML-DSA para una release de events.json: \
     usa EVENTS_MLDSA_PUBLIC_KEY en config.rs o compila con INFERNUM_EVENTS_MLDSA_PUBKEY"
);

pub const UPDATES_PUBLIC_KEY: &str = include_str!("../keys/updates.pub");
pub const UPDATES_MLDSA_PUBLIC_KEY: &str = include_str!("../keys/updates.mldsa.pub");

const _: () = assert!(
    UPDATES_PUBLIC_KEY.is_empty() == UPDATES_MLDSA_PUBLIC_KEY.is_empty(),
    "falta una de las dos claves de src-tauri/keys"
);

pub const DOWNLOADS_URL: &str =
    "https://github.com/Infernum-Studio/Infernum-Launcher/releases/latest";

pub fn update_source() -> Option<crate::updater::Source> {
    let url = if cfg!(debug_assertions) {
        std::env::var("INFERNUM_UPDATE_URL").ok()?
    } else {
        format!("{DOWNLOADS_URL}/download/latest.json")
    };
    let key = |var: &str, built_in: &str| {
        std::env::var(var)
            .ok()
            .filter(|_| cfg!(debug_assertions))
            .unwrap_or_else(|| built_in.to_string())
    };
    let source = crate::updater::Source {
        url,
        public_key: key("INFERNUM_UPDATES_PUBKEY", UPDATES_PUBLIC_KEY),
        mldsa_key: key("INFERNUM_UPDATES_MLDSA_PUBKEY", UPDATES_MLDSA_PUBLIC_KEY),
    };
    (!source.public_key.is_empty()).then_some(source)
}

pub fn events_url() -> String {
    if cfg!(debug_assertions)
        && let Ok(url) = std::env::var("INFERNUM_EVENTS_URL")
    {
        return url;
    }
    format!("{}/events.json", CDN_BASE_URL.trim_end_matches('/'))
}

pub fn events_public_key() -> String {
    if cfg!(debug_assertions)
        && let Ok(key) = std::env::var("INFERNUM_EVENTS_PUBKEY")
    {
        return key;
    }
    EVENTS_PUBLIC_KEY.to_string()
}

pub fn events_mldsa_public_key() -> String {
    if cfg!(debug_assertions)
        && let Ok(key) = std::env::var("INFERNUM_EVENTS_MLDSA_PUBKEY")
    {
        return key;
    }
    EVENTS_MLDSA_PUBLIC_KEY.to_string()
}

pub fn api_base_url() -> String {
    if cfg!(debug_assertions)
        && let Ok(url) = std::env::var("INFERNUM_API_URL")
    {
        return url;
    }
    API_BASE_URL.to_string()
}

pub fn user_agent() -> String {
    format!(
        "infernum-launcher/{} ({})",
        env!("CARGO_PKG_VERSION"),
        std::env::consts::OS
    )
}
