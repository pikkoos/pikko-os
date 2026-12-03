//! Starting a program as a transient systemd service of its own, on the
//! session's user manager: the shell's apps (`services::apps`) and the
//! safe desktop's terminal (`terminal.rs`). systemd forks it inside the
//! unit's own cgroup, so the program and every process it forks are never
//! in the caller's unit, even a child forked straight away (a scope made
//! after the start came too late for that). Each binary includes this file
//! (`#[path]`), as it does `terminal.rs`.

use zbus::Variant;

/// The program's absolute path: as written when it has a `/`, else the
/// first match in `PATH` from `env`.
pub fn program_path(program: &str, env: &[(String, String)]) -> Option<String> {
    if program.contains('/') {
        return std::path::Path::new(program)
            .is_absolute()
            .then(|| program.to_owned());
    }
    let path = env
        .iter()
        .find(|(k, _)| k == "PATH")
        .map(|(_, v)| v.as_str())?;
    path.split(':')
        .filter(|d| d.starts_with('/'))
        .map(|d| std::path::Path::new(d).join(program))
        .find(|p| p.is_file())
        .and_then(|p| p.to_str().map(str::to_owned))
}

/// `StartTransientUnit(unit, "fail", …)`: `program` with `argv` (its
/// first word included) as `ExecStart`, exactly `env` as `Environment`,
/// `cwd` as the working directory when given; the unit is collected when
/// it stops or fails.
pub async fn start_service(
    unit: &str,
    desktop_id: &str,
    program: &str,
    argv: &[String],
    env: &[(String, String)],
    cwd: Option<&str>,
) -> zbus::Result<()> {
    let conn = zbus::Connection::session().await?;
    let exec: Vec<(String, Vec<String>, bool)> = vec![(program.to_owned(), argv.to_vec(), false)];
    let environment: Vec<String> = env.iter().map(|(k, v)| format!("{k}={v}")).collect();
    let mut props: Vec<(&str, Variant)> = vec![
        (
            "Description",
            Variant::from(format!("Pikko app: {desktop_id}")),
        ),
        ("ExecStart", Variant::from(exec)),
        ("Environment", Variant::from(environment)),
        ("CollectMode", Variant::from("inactive-or-failed")),
    ];
    if let Some(dir) = cwd {
        props.push(("WorkingDirectory", Variant::from(dir.to_owned())));
    }
    let aux: Vec<(&str, Vec<(&str, Variant)>)> = Vec::new();
    conn.call_method(
        Some("org.freedesktop.systemd1"),
        "/org/freedesktop/systemd1",
        Some("org.freedesktop.systemd1.Manager"),
        "StartTransientUnit",
        &(unit, "fail", props, aux),
    )
    .await?;
    Ok(())
}
