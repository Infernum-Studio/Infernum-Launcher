//! Firmas Ed25519 y ML-DSA-87. Ambas deben ser válidas

use base64::Engine;
use base64::engine::general_purpose::STANDARD;

fn minisign_text(raw: &str) -> Option<String> {
    let text = raw.trim();
    if text.starts_with("untrusted comment:") {
        return Some(text.to_string());
    }
    String::from_utf8(STANDARD.decode(text).ok()?).ok()
}

pub fn verify_minisign(bytes: &[u8], signature: &str, public_key: &str) -> Result<(), String> {
    let key = minisign_text(public_key)
        .and_then(|t| minisign_verify::PublicKey::decode(&t).ok())
        .ok_or("the built-in Ed25519 key is invalid")?;
    let signature = minisign_text(signature)
        .and_then(|t| minisign_verify::Signature::decode(&t).ok())
        .ok_or("not a minisign signature")?;
    key.verify(bytes, &signature, false)
        .map_err(|err| format!("Ed25519 signature: {err}"))
}

pub fn verify_mldsa(
    bytes: &[u8],
    context: &[u8],
    signature: &str,
    public_key: &str,
) -> Result<(), String> {
    use ml_dsa::{EncodedVerifyingKey, MlDsa87, Signature, VerifyingKey};
    let decode = |text: &str| STANDARD.decode(text.trim()).ok();
    let key = decode(public_key)
        .and_then(|raw| EncodedVerifyingKey::<MlDsa87>::try_from(raw.as_slice()).ok())
        .map(|enc| VerifyingKey::<MlDsa87>::decode(&enc))
        .ok_or("the built-in ML-DSA key is invalid")?;
    let signature = decode(signature)
        .and_then(|raw| Signature::<MlDsa87>::try_from(raw.as_slice()).ok())
        .ok_or("not an ML-DSA-87 signature")?;
    if key.verify_with_context(bytes, context, &signature) {
        Ok(())
    } else {
        Err("ML-DSA signature does not match".into())
    }
}
