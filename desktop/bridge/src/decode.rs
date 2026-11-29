//! Turning a surface's raw message into a checked [`Envelope`].

use serde::Serialize;
use ts_rs::TS;

use crate::call::Envelope;
use crate::surface::{Namespace, Surface, allowed};

/// The largest message a surface may send, in bytes.
pub const MAX_MESSAGE_BYTES: usize = 65_536;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, TS)]
#[serde(tag = "error", content = "namespace", rename_all = "snake_case")]
#[ts(export, export_to = "../../ui/src/gen/")]
pub enum BridgeError {
    /// Over [`MAX_MESSAGE_BYTES`]; refused before any parsing.
    TooBig,
    /// Not exactly one known call with exactly its fields.
    Malformed,
    /// A real call, but not one this surface may make.
    NotAllowed(Namespace),
}

impl std::fmt::Display for BridgeError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            BridgeError::TooBig => f.write_str("message too big"),
            BridgeError::Malformed => f.write_str("malformed message"),
            BridgeError::NotAllowed(ns) => {
                let name = serde_json::to_value(ns)
                    .ok()
                    .and_then(|v| v.as_str().map(str::to_owned))
                    .unwrap_or_default();
                write!(f, "not allowed: {name}")
            }
        }
    }
}

impl std::error::Error for BridgeError {}

/// Decodes one message from surface `s`: size first, then the exact shape,
/// then the surface's permission for the call's namespace.
///
/// "Exact shape" means the message is the canonical JSON the generated
/// TypeScript types describe. serde alone would also take structs written
/// as arrays (`[7, {...}]`), `"args": null` on calls without arguments and
/// other spellings; so after a strict decode (unknown fields and duplicate
/// keys rejected) the result is written back out and must equal the
/// message as parsed. Key order and whitespace stay free.
pub fn decode(s: Surface, raw: &str) -> Result<Envelope, BridgeError> {
    if raw.len() > MAX_MESSAGE_BYTES {
        return Err(BridgeError::TooBig);
    }
    let env: Envelope = serde_json::from_str(raw).map_err(|_| BridgeError::Malformed)?;
    let as_sent: serde_json::Value =
        serde_json::from_str(raw).map_err(|_| BridgeError::Malformed)?;
    let canonical = serde_json::to_value(&env).map_err(|_| BridgeError::Malformed)?;
    if canonical != as_sent {
        return Err(BridgeError::Malformed);
    }
    let ns = env.body.namespace();
    if !allowed(s, ns) {
        return Err(BridgeError::NotAllowed(ns));
    }
    Ok(env)
}
