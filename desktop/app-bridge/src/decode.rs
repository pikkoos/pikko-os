//! Turning an app page's raw message into a checked [`AppEnvelope`].

use serde::Serialize;
use serde::de::DeserializeOwned;
use serde_json::Value;

use crate::call::{AppCall, AppEnvelope, AppId, AppNs, allowed};
use pikko_bridge::MAX_MESSAGE_BYTES;

/// The longest window title, in characters.
pub const MAX_TITLE_CHARS: usize = 120;
/// The longest saved page state, in bytes.
pub const MAX_STATE_BYTES: usize = 32 * 1024;

/// The longest expression, history line or unit field the Calculator sends,
/// in characters (the engine itself stops at 200).
pub const MAX_CALC_EXPR_CHARS: usize = 400;
/// The history rows the Calculator keeps.
pub const MAX_CALC_HISTORY: usize = 30;
/// The longest unit id or typed value in a conversion.
const MAX_CALC_FIELD_CHARS: usize = 64;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum AppError {
    /// Over [`MAX_MESSAGE_BYTES`]; refused before any parsing.
    TooLarge,
    /// Not exactly one known call with exactly its fields (the text is for logs).
    Malformed(String),
    /// A real call, but not one this app may make.
    NotAllowed(AppNs),
}

impl AppError {
    /// Plain English for the failed `Reply` the host sends back.
    pub fn words(&self) -> String {
        match self {
            AppError::TooLarge => "That was too much to send at once.".into(),
            AppError::Malformed(_) => "I didn't understand that request.".into(),
            AppError::NotAllowed(_) => "This app can't do that.".into(),
        }
    }
}

impl std::fmt::Display for AppError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            AppError::TooLarge => f.write_str("message too large"),
            AppError::Malformed(why) => write!(f, "malformed message: {why}"),
            AppError::NotAllowed(ns) => write!(f, "not allowed: {ns:?}"),
        }
    }
}

impl std::error::Error for AppError {}

/// Decodes one message from app `a`: size first, then the exact shape, then
/// the app's permission for the call's namespace.
///
/// "Exact shape" is as in the shell's bridge: after a strict decode the value
/// is written back out and must equal the message as parsed, except that a
/// key whose value is `null` may be left out (JSON.stringify drops
/// `undefined`).
pub fn decode(a: AppId, raw: &str) -> Result<AppEnvelope, AppError> {
    if raw.len() > MAX_MESSAGE_BYTES {
        return Err(AppError::TooLarge);
    }
    let env: AppEnvelope = parse_exact(raw)?;
    let ns = env.body.namespace();
    if !allowed(a, ns) {
        return Err(AppError::NotAllowed(ns));
    }
    if let AppCall::AppSetTitle { title } = &env.body
        && title.chars().count() > MAX_TITLE_CHARS
    {
        return Err(AppError::Malformed("title too long".into()));
    }
    if let AppCall::AppSaveState { state } = &env.body
        && state.len() > MAX_STATE_BYTES
    {
        return Err(AppError::Malformed("state too large".into()));
    }
    check_calc(&env.body)?;
    check_files(&env.body)?;
    check_prefs(&env.body)?;
    check_ai(&env.body)?;
    check_notify(&env.body)?;
    check_input(&env.body)?;
    check_accounts(&env.body)?;
    check_apps(&env.body)?;
    check_lang(&env.body)?;
    check_time(&env.body)?;
    check_print(&env.body)?;
    Ok(env)
}

/// A `PrefsSet` whose value is the wrong kind, or out of the key's range or
/// choices, is refused here, before any backend sees it.
fn check_prefs(call: &AppCall) -> Result<(), AppError> {
    if let AppCall::PrefsSet { pref, value } = call
        && pikko_syscore::prefs::validate(*pref, &value.to_sys()).is_err()
    {
        return Err(AppError::Malformed("setting value".into()));
    }
    Ok(())
}

/// The longest model name, assistant name or action name the AI page sends,
/// in characters, and the most apps one never-show list may name.
const MAX_AI_FIELD_CHARS: usize = 100;
const MAX_AI_NEVER_SHOW: usize = 200;

/// Size limits for the AI & privacy page's text fields.
fn check_ai(call: &AppCall) -> Result<(), AppError> {
    use crate::ai::AiPrefChoice;
    let too_long = |s: &str| s.chars().count() > MAX_AI_FIELD_CHARS;
    let bad = |why: &str| Err(AppError::Malformed(why.into()));
    match call {
        AppCall::AiSetTier { action, .. } if too_long(action) => bad("action too long"),
        AppCall::AiSetPref {
            pref: AiPrefChoice::CloudModel(s) | AiPrefChoice::AssistantName(s),
        } if too_long(s) => bad("field too long"),
        AppCall::AiNeverShowSet { apps } => {
            if apps.len() > MAX_AI_NEVER_SHOW {
                return bad("too many apps");
            }
            if apps.iter().any(|a| a.chars().count() > 255) {
                return bad("app id too long");
            }
            Ok(())
        }
        _ => Ok(()),
    }
}

/// A shortcut's keys are a handful of characters ("Ctrl+Alt+Shift+Backspace").
fn check_input(call: &AppCall) -> Result<(), AppError> {
    match call {
        AppCall::InputSetShortcut { key, .. } if key.len() > 64 => {
            Err(AppError::Malformed("shortcut keys too long".into()))
        }
        _ => Ok(()),
    }
}

/// A full name is a line of text, not a document.
fn check_accounts(call: &AppCall) -> Result<(), AppError> {
    match call {
        AppCall::AccountsSetName { name } if name.len() > 512 => {
            Err(AppError::Malformed("name too long".into()))
        }
        _ => Ok(()),
    }
}

/// Size limits for the Apps page's ids (a desktop id or a portal app id).
fn check_apps(call: &AppCall) -> Result<(), AppError> {
    match call {
        AppCall::AppsDefaultSet { desktop_id, .. } | AppCall::AppsStartupSet { desktop_id, .. }
            if desktop_id.len() > 255 =>
        {
            Err(AppError::Malformed("app id too long".into()))
        }
        AppCall::AppsRevoke { app_id, .. } if app_id.len() > 255 => {
            Err(AppError::Malformed("app id too long".into()))
        }
        _ => Ok(()),
    }
}

/// The most layouts or input methods one call may name, and the longest id.
const MAX_LANG_LIST: usize = 16;
const MAX_LANG_ID: usize = 128;

/// Size limits for the Language & region page's ids.
fn check_lang(call: &AppCall) -> Result<(), AppError> {
    let bad = |why: &str| Err(AppError::Malformed(why.into()));
    match call {
        AppCall::LangSetLanguage { locale } | AppCall::LangSetRegion { locale }
            if locale.len() > MAX_LANG_ID =>
        {
            bad("locale too long")
        }
        AppCall::LangSetLayouts { sources } => {
            if sources.len() > MAX_LANG_LIST {
                return bad("too many layouts");
            }
            if sources.iter().any(|s| s.id.len() > MAX_LANG_ID) {
                return bad("layout too long");
            }
            Ok(())
        }
        AppCall::LangSetIms { ids } => {
            if ids.len() > MAX_LANG_LIST {
                return bad("too many input methods");
            }
            if ids.iter().any(|i| i.len() > MAX_LANG_ID) {
                return bad("input method too long");
            }
            Ok(())
        }
        _ => Ok(()),
    }
}

/// The longest zone name one call may carry (the longest in `zone1970.tab`
/// is under 40).
const MAX_ZONE: usize = 64;

/// Size limit for the Date & time page's zone.
fn check_time(call: &AppCall) -> Result<(), AppError> {
    match call {
        AppCall::TimeSetZone { zone } if zone.len() > MAX_ZONE => {
            Err(AppError::Malformed("zone too long".into()))
        }
        _ => Ok(()),
    }
}

/// The longest queue name CUPS allows, and the longest token (32 characters).
const MAX_PRINT_FIELD: usize = 127;

/// Size limit for the Printers page's names and tokens.
fn check_print(call: &AppCall) -> Result<(), AppError> {
    match call {
        AppCall::PrintSetDefault { name }
        | AppCall::PrintSetA4 { name }
        | AppCall::PrintRemove { name }
            if name.len() > MAX_PRINT_FIELD =>
        {
            Err(AppError::Malformed("printer name too long".into()))
        }
        AppCall::PrintAdd { token } | AppCall::ScanToPdf { token } if token.len() > 64 => {
            Err(AppError::Malformed("token too long".into()))
        }
        _ => Ok(()),
    }
}

/// Size limit for the Notifications page's app id (a desktop id).
fn check_notify(call: &AppCall) -> Result<(), AppError> {
    match call {
        AppCall::NotifyRuleSet { desktop_id, .. } if desktop_id.len() > 255 => {
            Err(AppError::Malformed("app id too long".into()))
        }
        _ => Ok(()),
    }
}

/// The most items one Files call may name.
pub const MAX_FILES_ITEMS: usize = 5_000;
/// The longest token, name or program id Files is sent, in characters
/// (a name may be 255 bytes; the host checks that itself).
const MAX_FILES_FIELD_CHARS: usize = 255;
/// The longest search text, in characters.
pub const MAX_FILES_SEARCH_CHARS: usize = 200;
/// The most bytes of a network address a call may carry.
const MAX_FILES_ADDRESS_BYTES: usize = 1_024;

/// Files' size limits: a page can't make the host resolve or hold more than
/// a fixed amount.
fn check_files(call: &AppCall) -> Result<(), AppError> {
    let too_long = |s: &str| s.chars().count() > MAX_FILES_FIELD_CHARS;
    let bad = |why: &str| Err(AppError::Malformed(why.into()));
    match call {
        AppCall::FilesClipboardSet { items, .. } | AppCall::FilesDragStart { items, .. } => {
            if items.len() > MAX_FILES_ITEMS {
                return bad("too many items");
            }
            if items.iter().any(|t| too_long(t)) {
                return bad("token too long");
            }
            Ok(())
        }
        AppCall::FilesTrash { tokens } | AppCall::FilesDeleteForever { tokens } => {
            if tokens.len() > MAX_FILES_ITEMS {
                return bad("too many items");
            }
            if tokens.iter().any(|t| too_long(t)) {
                return bad("token too long");
            }
            Ok(())
        }
        AppCall::FilesList { token, .. }
        | AppCall::FilesOpen { token }
        | AppCall::FilesOpenWithList { token }
        | AppCall::FilesBinRestore { token }
        | AppCall::FilesPreview { token }
        | AppCall::FilesMount { token }
        | AppCall::FilesEject { token } => {
            if too_long(token) {
                return bad("token too long");
            }
            Ok(())
        }
        // The host's parser holds the real limit (300 characters); this only
        // keeps a page from making it look at a huge string.
        AppCall::FilesConnect { address } if address.len() > MAX_FILES_ADDRESS_BYTES => {
            bad("address too long")
        }
        AppCall::FilesPaste { dest } | AppCall::FilesDrop { dest, .. } if too_long(dest) => {
            bad("token too long")
        }
        AppCall::FilesOpenWith { token, desktop_id } if too_long(token) || too_long(desktop_id) => {
            bad("field too long")
        }
        AppCall::FilesNewFolder { parent, name } if too_long(parent) || name.len() > 1024 => {
            bad("field too long")
        }
        AppCall::FilesRename { token, name } if too_long(token) || name.len() > 1024 => {
            bad("field too long")
        }
        AppCall::FilesSearch { token, text }
            if too_long(token) || text.chars().count() > MAX_FILES_SEARCH_CHARS =>
        {
            bad("search too long")
        }
        _ => Ok(()),
    }
}

/// The Calculator's size limits: a page can't make the host hold or write
/// more than a small, fixed amount.
fn check_calc(call: &AppCall) -> Result<(), AppError> {
    let too_long = |s: &str, max: usize| s.chars().count() > max;
    let bad = |why: &str| Err(AppError::Malformed(why.into()));
    match call {
        AppCall::CalcEval { expr, .. } if too_long(expr, MAX_CALC_EXPR_CHARS) => {
            bad("expression too long")
        }
        AppCall::CalcConvert {
            from, to, value, ..
        } if [from, to, value]
            .iter()
            .any(|s| too_long(s, MAX_CALC_FIELD_CHARS)) =>
        {
            bad("conversion field too long")
        }
        AppCall::CalcSaveState { state } => {
            if state.history.len() > MAX_CALC_HISTORY {
                return bad("too many history rows");
            }
            if state.history.iter().any(|r| {
                too_long(&r.expr, MAX_CALC_EXPR_CHARS) || too_long(&r.result, MAX_CALC_EXPR_CHARS)
            }) {
                return bad("history row too long");
            }
            match &state.convert {
                Some(c)
                    if [&c.from, &c.to, &c.value]
                        .iter()
                        .any(|s| too_long(s, MAX_CALC_FIELD_CHARS)) =>
                {
                    bad("conversion field too long")
                }
                _ => Ok(()),
            }
        }
        _ => Ok(()),
    }
}

fn parse_exact<T: DeserializeOwned + Serialize>(raw: &str) -> Result<T, AppError> {
    let bad = |e: serde_json::Error| AppError::Malformed(e.to_string());
    let value: T = serde_json::from_str(raw).map_err(bad)?;
    let as_sent: Value = serde_json::from_str(raw).map_err(bad)?;
    let canonical = serde_json::to_value(&value).map_err(bad)?;
    if !same_shape(&canonical, &as_sent) {
        return Err(AppError::Malformed("not the canonical form".into()));
    }
    Ok(value)
}

fn same_shape(canonical: &Value, sent: &Value) -> bool {
    match (canonical, sent) {
        (Value::Object(c), Value::Object(s)) => {
            s.keys().all(|k| c.contains_key(k))
                && c.iter().all(|(k, cv)| match s.get(k) {
                    Some(sv) => same_shape(cv, sv),
                    None => cv.is_null(),
                })
        }
        (Value::Array(c), Value::Array(s)) => {
            c.len() == s.len() && c.iter().zip(s).all(|(cv, sv)| same_shape(cv, sv))
        }
        _ => canonical == sent,
    }
}
