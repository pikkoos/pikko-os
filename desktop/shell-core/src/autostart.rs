//! Which XDG autostart entries a Pikko session starts.
//!
//! The user's own entries (`~/.config/autostart`) always count unless they
//! say `Hidden=true`. System entries (`/etc/xdg/autostart`) are GNOME's
//! background helpers; only the few Pikko needs are started, from a fixed
//! allow-list. A user entry with the same id replaces the system one
//! (that is how a user turns a system entry off: a copy with `Hidden=true`).

/// System autostart entries a Pikko session starts.
pub const SYSTEM_ALLOW: &[&str] = &[
    "gnome-keyring-pkcs11",
    "gnome-keyring-secrets",
    "gnome-keyring-ssh",
    "at-spi-dbus-bus",
    "xdg-user-dirs",
    "user-dirs-update-gtk",
];

/// One autostart `.desktop` file: its id (file name without `.desktop`) and
/// whether it says `Hidden=true`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DesktopEntry {
    pub id: String,
    pub hidden: bool,
}

/// The ids to start, each once: allowed system entries first (in the order
/// given), then the user's.
pub fn select(user: &[DesktopEntry], system: &[DesktopEntry], allow: &[&str]) -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    for entry in system {
        let overridden = user.iter().any(|u| u.id == entry.id);
        if !overridden
            && !entry.hidden
            && allow.contains(&entry.id.as_str())
            && !out.contains(&entry.id)
        {
            out.push(entry.id.clone());
        }
    }
    for entry in user {
        if !entry.hidden && !out.contains(&entry.id) {
            out.push(entry.id.clone());
        }
    }
    out
}

/// Reads `Hidden=` from the `[Desktop Entry]` group of a `.desktop` file.
pub fn entry_from_desktop_file(id: &str, text: &str) -> DesktopEntry {
    DesktopEntry {
        id: id.to_string(),
        hidden: main_group_value(text, "Hidden").is_some_and(|v| v.trim() == "true"),
    }
}

/// The program and arguments of the entry's `Exec=` line, unquoted as the
/// Desktop Entry spec says, with field codes (`%f`, `%U`, …) dropped and
/// `%%` turned into `%`. No shell is involved. `None` when there is no
/// `Exec=`, it is empty, or its quoting is broken.
pub fn exec_argv(text: &str) -> Option<Vec<String>> {
    let exec = unescape_string(main_group_value(text, "Exec")?);
    let mut argv = Vec::new();
    let mut chars = exec.chars().peekable();
    loop {
        while chars.peek().is_some_and(|c| *c == ' ' || *c == '\t') {
            chars.next();
        }
        let Some(&first) = chars.peek() else { break };
        let mut arg = String::new();
        let mut field_code_only = true;
        if first == '"' {
            chars.next();
            field_code_only = false;
            loop {
                match chars.next()? {
                    '"' => break,
                    '\\' => arg.push(chars.next()?),
                    c => arg.push(c),
                }
            }
        } else {
            while let Some(&c) = chars.peek() {
                if c == ' ' || c == '\t' {
                    break;
                }
                chars.next();
                if c == '%' {
                    match chars.next() {
                        Some('%') => {
                            arg.push('%');
                            field_code_only = false;
                        }
                        Some(_) => {} // a field code: nothing to substitute at autostart
                        None => return None,
                    }
                } else {
                    arg.push(c);
                    field_code_only = false;
                }
            }
        }
        if !(field_code_only && arg.is_empty()) {
            argv.push(arg);
        }
    }
    if argv.is_empty() { None } else { Some(argv) }
}

/// The value of KEY in the `[Desktop Entry]` group (no locale variants).
fn main_group_value<'a>(text: &'a str, key: &str) -> Option<&'a str> {
    let mut in_main = false;
    for line in text.lines() {
        let line = line.trim_start();
        if line.starts_with('[') {
            in_main = line.trim_end() == "[Desktop Entry]";
            continue;
        }
        if !in_main || line.starts_with('#') {
            continue;
        }
        if let Some((k, v)) = line.split_once('=')
            && k.trim_end() == key
        {
            return Some(v.trim_start());
        }
    }
    None
}

/// The `string` type's escapes (`\s`, `\n`, `\t`, `\r`, `\\`). Other
/// backslashes stay for the Exec quoting rules.
fn unescape_string(v: &str) -> String {
    let mut out = String::new();
    let mut chars = v.chars();
    while let Some(c) = chars.next() {
        if c != '\\' {
            out.push(c);
            continue;
        }
        match chars.next() {
            Some('s') => out.push(' '),
            Some('n') => out.push('\n'),
            Some('t') => out.push('\t'),
            Some('r') => out.push('\r'),
            Some('\\') => out.push('\\'),
            Some(other) => {
                out.push('\\');
                out.push(other);
            }
            None => out.push('\\'),
        }
    }
    out
}
