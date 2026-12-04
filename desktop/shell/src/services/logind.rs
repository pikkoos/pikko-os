//! Logging out (M1): logind's `TerminateSession` for this session only, the
//! id taken from `$XDG_SESSION_ID`. Task 29 puts the full flow in front of it
//! (apps asked to close first, a confirmation).

use zbus::Connection;

/// Why logging out didn't start, in plain words for the page.
pub const NO_SESSION: &str = "Pikko can't tell which session to end.";
pub const NOT_ENDED: &str = "Pikko couldn't log you out. Try again.";

/// Ends this session through logind.
pub async fn log_out() -> Result<(), &'static str> {
    let id = std::env::var("XDG_SESSION_ID")
        .ok()
        .filter(|id| !id.is_empty() && id.bytes().all(|b| b.is_ascii_alphanumeric()))
        .ok_or(NO_SESSION)?;
    let conn = Connection::system().await.map_err(|_| NOT_ENDED)?;
    conn.call_method(
        Some("org.freedesktop.login1"),
        "/org/freedesktop/login1",
        Some("org.freedesktop.login1.Manager"),
        "TerminateSession",
        &(id.as_str(),),
    )
    .await
    .map_err(|e| {
        eprintln!("pikko-shell: logind TerminateSession failed: {e}");
        NOT_ENDED
    })?;
    Ok(())
}
