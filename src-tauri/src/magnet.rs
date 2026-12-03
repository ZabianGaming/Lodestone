//! Parsing of `magnet:` URIs into the fields Lodestone stores.

#[derive(Debug, Clone, PartialEq)]
pub struct ParsedMagnet {
    /// Library identity: 40-char lower-case hex btih, or `btmh:<hex>` for v2-only links.
    pub info_hash: String,
    pub display_name: Option<String>,
    pub trackers: Vec<String>,
    /// The original link, trimmed but otherwise verbatim.
    pub magnet: String,
}

#[derive(Debug, thiserror::Error)]
pub enum MagnetError {
    #[error("not a magnet link")]
    NotMagnet,
    #[error("magnet link has no info hash")]
    MissingInfoHash,
    #[error("invalid info hash: {0}")]
    InvalidInfoHash(String),
}

pub fn parse_magnet(input: &str) -> Result<ParsedMagnet, MagnetError> {
    let magnet = input.trim();
    let query = match magnet.get(..8) {
        Some(p) if p.eq_ignore_ascii_case("magnet:?") => &magnet[8..],
        _ => return Err(MagnetError::NotMagnet),
    };

    let mut btih: Option<String> = None;
    let mut btmh: Option<String> = None;
    let mut display_name = None;
    let mut trackers = Vec::new();

    for pair in query.split('&').filter(|p| !p.is_empty()) {
        let (key, raw) = pair.split_once('=').unwrap_or((pair, ""));
        let value = percent_decode(raw);
        match key.to_ascii_lowercase().as_str() {
            "xt" => {
                let lower = value.to_ascii_lowercase();
                if let Some(h) = lower.strip_prefix("urn:btih:") {
                    btih = Some(normalize_btih(&value[9..]).ok_or_else(|| MagnetError::InvalidInfoHash(h.to_string()))?);
                } else if let Some(h) = lower.strip_prefix("urn:btmh:") {
                    if h.is_empty() || h.len() % 2 != 0 || !h.bytes().all(|b| b.is_ascii_hexdigit()) {
                        return Err(MagnetError::InvalidInfoHash(h.to_string()));
                    }
                    btmh = Some(format!("btmh:{h}"));
                }
            }
            "dn" if !value.trim().is_empty() => display_name = Some(value.trim().to_string()),
            "tr" if !value.is_empty() => trackers.push(value),
            _ => {}
        }
    }

    let info_hash = btih.or(btmh).ok_or(MagnetError::MissingInfoHash)?;
    Ok(ParsedMagnet { info_hash, display_name, trackers, magnet: magnet.to_string() })
}

/// Accepts 40-char hex or 32-char base32; returns lower-case hex.
fn normalize_btih(h: &str) -> Option<String> {
    if h.len() == 40 && h.bytes().all(|b| b.is_ascii_hexdigit()) {
        return Some(h.to_ascii_lowercase());
    }
    if h.len() == 32 {
        let bytes = base32_decode(h)?;
        return Some(bytes.iter().map(|b| format!("{b:02x}")).collect());
    }
    None
}

/// RFC 4648 base32 without padding.
fn base32_decode(s: &str) -> Option<Vec<u8>> {
    let mut out = Vec::with_capacity(s.len() * 5 / 8);
    let (mut buf, mut bits) = (0u32, 0u32);
    for c in s.bytes() {
        let v = match c.to_ascii_uppercase() {
            b @ b'A'..=b'Z' => b - b'A',
            b @ b'2'..=b'7' => b - b'2' + 26,
            _ => return None,
        } as u32;
        buf = (buf << 5) | v;
        bits += 5;
        if bits >= 8 {
            bits -= 8;
            out.push((buf >> bits) as u8);
            buf &= (1 << bits) - 1;
        }
    }
    Some(out)
}

fn percent_decode(s: &str) -> String {
    let b = s.as_bytes();
    let mut out = Vec::with_capacity(b.len());
    let mut i = 0;
    while i < b.len() {
        match b[i] {
            b'+' => out.push(b' '),
            b'%' if i + 2 < b.len() => {
                let hex = std::str::from_utf8(&b[i + 1..i + 3]).ok();
                match hex.and_then(|h| u8::from_str_radix(h, 16).ok()) {
                    Some(v) => {
                        out.push(v);
                        i += 2;
                    }
                    None => out.push(b'%'),
                }
            }
            c => out.push(c),
        }
        i += 1;
    }
    String::from_utf8_lossy(&out).into_owned()
}

#[cfg(test)]
mod tests {
    use super::*;

    const HEX: &str = "c12fe1c06bba254a9dc9f519b335aa7c1367a88a";

    #[test]
    fn parses_hex_btih() {
        let m = parse_magnet("magnet:?xt=urn:btih:C12FE1C06BBA254A9DC9F519B335AA7C1367A88A&dn=Ubuntu+24.04&tr=udp%3A%2F%2Ftracker.example%3A1337").unwrap();
        assert_eq!(m.info_hash, HEX);
        assert_eq!(m.display_name.as_deref(), Some("Ubuntu 24.04"));
        assert_eq!(m.trackers, vec!["udp://tracker.example:1337".to_string()]);
    }

    #[test]
    fn base32_btih_matches_hex() {
        let m = parse_magnet("magnet:?xt=urn:btih:YEX6DQDLXISUVHOJ6UM3GNNKPQJWPKEK").unwrap();
        assert_eq!(m.info_hash, HEX);
    }

    #[test]
    fn v2_only_uses_btmh_key() {
        let mh = format!("1220{}", "AB".repeat(32));
        let m = parse_magnet(&format!("magnet:?xt=urn:btmh:{mh}")).unwrap();
        assert_eq!(m.info_hash, format!("btmh:{}", mh.to_lowercase()));
    }

    #[test]
    fn hybrid_prefers_btih() {
        let mh = format!("1220{}", "ab".repeat(32));
        let m = parse_magnet(&format!("magnet:?xt=urn:btmh:{mh}&xt=urn:btih:{HEX}")).unwrap();
        assert_eq!(m.info_hash, HEX);
    }

    #[test]
    fn trims_and_keeps_original() {
        let raw = format!("magnet:?xt=urn:btih:{HEX}&dn=A%20B&tr=x");
        let m = parse_magnet(&format!("  {raw}\t\n")).unwrap();
        assert_eq!(m.magnet, raw);
    }

    #[test]
    fn rejects_non_magnet() {
        assert!(matches!(parse_magnet("https://x"), Err(MagnetError::NotMagnet)));
    }

    #[test]
    fn rejects_missing_hash() {
        assert!(matches!(parse_magnet("magnet:?dn=x"), Err(MagnetError::MissingInfoHash)));
    }

    #[test]
    fn rejects_bad_hash() {
        assert!(matches!(parse_magnet("magnet:?xt=urn:btih:xyz"), Err(MagnetError::InvalidInfoHash(_))));
    }
}
