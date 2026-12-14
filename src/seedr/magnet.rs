fn decode_pct(s: &str) -> String {
    let bytes = s.as_bytes();
    let mut out = Vec::with_capacity(bytes.len());
    let mut i = 0;
    while i < bytes.len() {
        if bytes[i] == b'%' && i + 2 < bytes.len() {
            if let Ok(v) = u8::from_str_radix(&s[i + 1..i + 3], 16) {
                out.push(v);
                i += 3;
                continue;
            }
        }
        out.push(if bytes[i] == b'+' { b' ' } else { bytes[i] });
        i += 1;
    }
    String::from_utf8_lossy(&out).into_owned()
}

/// Extracts the display name (`dn=`) parameter from a magnet link if present.
#[must_use]
pub fn extract_magnet_name(magnet_or_url: &str) -> Option<String> {
    let sub = &magnet_or_url[magnet_or_url.find("dn=")? + 3..];
    let end = sub.find('&').unwrap_or(sub.len());
    Some(decode_pct(&sub[..end]))
}

/// Extracts the BTIH hash from a magnet link if present.
#[must_use]
pub fn extract_btih_hash(magnet: &str) -> Option<String> {
    let prefix = "xt=urn:btih:";
    let idx = magnet.find(prefix)?;
    let sub = &magnet[idx + prefix.len()..];
    let end = sub.find('&').unwrap_or(sub.len());
    Some(sub[..end].to_lowercase())
}
