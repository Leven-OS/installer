// SPDX-FileCopyrightText: 2026 Leven OS contributors
// SPDX-License-Identifier: GPL-3.0-or-later
//! Is this offer to download Leven OS really ours, and still valid
use minisign_verify::{PublicKey, Signature};
use serde_json::{json, Value};
use std::io::Read;

/// Set when building; without it there is nothing to trust and nothing to download
const KEY: Option<&str> = option_env!("LEVEN_RELEASE_KEY");

pub fn from_input(mut input: impl Read) -> Result<Value, String> {
    let mut t = String::new();
    input.by_ref().take(1 << 20).read_to_string(&mut t).map_err(|_| "offer")?;
    let v: Value = serde_json::from_str(&t).map_err(|_| "offer")?;
    let now = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_secs()).unwrap_or(u64::MAX);
    verify(KEY.unwrap_or(""), v["offer"].as_str().unwrap_or(""), v["signature"].as_str().unwrap_or(""), now)
}

fn verify(key: &str, offer: &str, signature: &str, now: u64) -> Result<Value, String> {
    let key = PublicKey::from_base64(key).map_err(|_| "key")?;
    let signature = Signature::decode(signature).map_err(|_| "signature")?;
    key.verify(offer.as_bytes(), &signature, false).map_err(|_| "signature")?;
    let v: Value = serde_json::from_str(offer).map_err(|_| "offer")?;
    let t = |k: &str| v[k].as_str().unwrap_or("").to_string();
    // An old offer has a good signature too, without this it could be passed off as today's
    if v["expires"].as_u64().unwrap_or(0) <= now { return Err("expired".into()) }
    if t("product") != "leven-os" || t("architecture") != "x86_64" { return Err("offer".into()) }
    let word = |s: &str, extra: &str| !s.is_empty() && s.len() < 100 && !s.starts_with('.') && s.chars().all(|c| c.is_ascii_alphanumeric() || extra.contains(c));
    let (version, file, sha256, size) = (t("version"), t("file"), t("sha256").to_ascii_lowercase(), v["size"].as_u64().unwrap_or(0));
    if !word(&version, ".-") || !word(&file, ".-_") || !file.ends_with(".iso") { return Err("offer".into()) }
    if sha256.len() != 64 || !sha256.chars().all(|c| c.is_ascii_hexdigit()) || !(1..64 << 30).contains(&size) { return Err("offer".into()) }
    // Big images are published in pieces of this many bytes, named file.001 and on; 0 = one file
    let part = v["part"].as_u64().unwrap_or(0);
    if part != 0 && (part < 1 << 20 || size.div_ceil(part) > 999) { return Err("offer".into()) }
    Ok(json!({ "version": version, "file": file, "sha256": sha256, "size": size, "part": part }))
}

#[cfg(test)]
mod tests {
    use super::*;
    // A key made only for these tests, its secret half was thrown away
    const TEST_KEY: &str = include_str!("../tests/key.txt");
    const OFFER: &str = include_str!("../tests/offer.json");
    const SIGNATURE: &str = include_str!("../tests/offer.json.minisig");

    #[test]
    fn signed_offer_passes() {
        let v = verify(TEST_KEY.trim(), OFFER, SIGNATURE, 1_800_000_000).unwrap();
        assert_eq!((v["file"].as_str(), v["size"].as_u64()), (Some("leven-26.12.iso"), Some(3_509_760_000)));
    }
    #[test]
    fn changed_offer_or_wrong_key_fails() {
        assert_eq!(verify(TEST_KEY.trim(), &OFFER.replace("26.12", "26.13"), SIGNATURE, 0), Err("signature".into()));
        assert_eq!(verify("RWQf6LRCGA9i53mlYecO4IzT51TGPpvWucNSCh1CBM0QTaLn73Y7GFO3", OFFER, SIGNATURE, 0), Err("signature".into()));
        assert_eq!(verify(TEST_KEY.trim(), OFFER, "", 0), Err("signature".into()));
        assert_eq!(verify("", OFFER, SIGNATURE, 0), Err("key".into()));
    }
    #[test]
    fn old_offer_fails() { assert_eq!(verify(TEST_KEY.trim(), OFFER, SIGNATURE, 4_200_000_000), Err("expired".into())) }
}
