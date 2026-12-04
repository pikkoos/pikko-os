//! Shell integration events. Wire: `v1 <nonce> <kind> <fields...>`, text base64, at most 4 KB.

pub const MAX_LINE_BYTES: usize = 4096;
pub const MAX_TYPED_LINE_BYTES: usize = 2900;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ShellEvent {
    Prompt,
    Command { text_len: u32 },
    Done { exit: i32, millis: u64 },
    Cwd { path: String },
    Line { text: String, truncated: bool },
}

const ALPHABET: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";

pub fn b64_encode(data: &[u8]) -> String {
    let mut out = String::with_capacity(data.len().div_ceil(3) * 4);
    for chunk in data.chunks(3) {
        let n = (chunk[0] as u32) << 16
            | (*chunk.get(1).unwrap_or(&0) as u32) << 8
            | *chunk.get(2).unwrap_or(&0) as u32;
        out.push(ALPHABET[(n >> 18) as usize & 63] as char);
        out.push(ALPHABET[(n >> 12) as usize & 63] as char);
        out.push(if chunk.len() > 1 {
            ALPHABET[(n >> 6) as usize & 63] as char
        } else {
            '='
        });
        out.push(if chunk.len() > 2 {
            ALPHABET[n as usize & 63] as char
        } else {
            '='
        });
    }
    out
}

/// Strict standard base64 with padding. Anything else is `None`.
pub fn b64_decode(s: &str) -> Option<Vec<u8>> {
    let b = s.as_bytes();
    if !b.len().is_multiple_of(4) {
        return None;
    }
    let mut out = Vec::with_capacity(b.len() / 4 * 3);
    let groups = b.len() / 4;
    for (gi, g) in b.chunks(4).enumerate() {
        let last = gi + 1 == groups;
        let pad = g.iter().rev().take_while(|&&c| c == b'=').count();
        if pad > 2 || (pad > 0 && !last) {
            return None;
        }
        let mut n: u32 = 0;
        for (i, &c) in g.iter().enumerate() {
            let v = if i >= 4 - pad {
                0
            } else {
                ALPHABET.iter().position(|&a| a == c)? as u32
            };
            n = n << 6 | v;
        }
        out.push((n >> 16) as u8);
        if pad < 2 {
            out.push((n >> 8) as u8);
        }
        if pad < 1 {
            out.push(n as u8);
        }
    }
    Some(out)
}

fn decode_text(s: &str, max: usize) -> Option<String> {
    let bytes = b64_decode(s)?;
    if bytes.len() > max {
        return None;
    }
    String::from_utf8(bytes).ok()
}

/// Parses one wire line. A wrong nonce, version or field gives `None`.
pub fn parse_line(line: &str, nonce: &str) -> Option<ShellEvent> {
    let line = line.strip_suffix('\n').unwrap_or(line);
    let line = line.strip_suffix('\r').unwrap_or(line);
    if line.len() > MAX_LINE_BYTES || nonce.is_empty() {
        return None;
    }
    let parts: Vec<&str> = line.split(' ').collect();
    if parts.len() < 3 || parts[0] != "v1" || parts[1] != nonce {
        return None;
    }
    let f = &parts[3..];
    match (parts[2], f.len()) {
        ("prompt", 0) => Some(ShellEvent::Prompt),
        ("command", 1) => Some(ShellEvent::Command {
            text_len: f[0].parse().ok()?,
        }),
        ("done", 2) => Some(ShellEvent::Done {
            exit: f[0].parse().ok()?,
            millis: f[1].parse().ok()?,
        }),
        ("cwd", 1) => {
            let path = decode_text(f[0], MAX_LINE_BYTES)?;
            if path.contains('\0') {
                return None;
            }
            Some(ShellEvent::Cwd { path })
        }
        ("line", 2) => {
            let truncated = match f[1] {
                "0" => false,
                "1" => true,
                _ => return None,
            };
            Some(ShellEvent::Line {
                text: decode_text(f[0], MAX_TYPED_LINE_BYTES)?,
                truncated,
            })
        }
        _ => None,
    }
}
