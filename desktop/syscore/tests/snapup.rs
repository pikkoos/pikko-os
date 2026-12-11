//! Reading `pikko-snapup` for Settings' Updates page.
use pikko_syscore::snapup::*;

const CONFIG: &str =
    r#"{"mode":"tell-me-first","window_start_hour":2,"window_end_hour":4,"allow_metered":false}"#;
const STATUS: &str = r#"{"safety":"FullSnapshots","prepared":{"id":"u300","kind":"Update","created_unix":300,"kernel":"6.8.0-3-generic","dpkg_status_sha":"x","summary":"2 packages updated","from":"u200"},"stale":false,"last_outcome":"None","last_security_update_unix":null,"words":"","warn_security_pause":false}"#;
// Newest first, as `pikko-snapup list --json` prints it.
const LIST: &str = r#"[
 {"id":"u300","kind":"Update","created_unix":300,"kernel":"k3","summary":"2 packages updated","from":"u200"},
 {"id":"u200","kind":"Update","created_unix":200,"kernel":"k2","summary":"5 packages updated","from":"u100"},
 {"id":"u100","kind":"Update","created_unix":100,"kernel":"k1","summary":"1 package updated","from":"@"},
 {"id":"u050","kind":"Update","created_unix":50,"kernel":"k0","summary":"Updated"},
 {"id":"c010","kind":"PreConvert","created_unix":10,"kernel":"k0","summary":"Before Pikko","from":""}
]"#;

#[test]
fn config_reads_mode_and_window() {
    let c = parse_config(CONFIG).unwrap();
    assert_eq!(c.mode, Mode::TellMeFirst);
    assert_eq!((c.window_start_hour, c.window_end_hour), (2, 4));
    assert!(parse_config("{\"mode\":\"sometimes\"}").is_none());
    assert!(parse_config("not json").is_none());
}

#[test]
fn mode_words_match_pikko_snapup() {
    for m in [Mode::Automatic, Mode::TellMeFirst, Mode::Manual] {
        let json = format!("{{\"mode\":\"{}\"}}", m.word());
        assert_eq!(parse_config(&json).unwrap().mode, m);
    }
    assert_eq!(Mode::TellMeFirst.word(), "tell-me-first");
}

#[test]
fn status_reads_safety_and_the_waiting_update() {
    let s = parse_status(STATUS).unwrap();
    assert_eq!(s.safety, Safety::FullSnapshots);
    let p = s.waiting().unwrap();
    assert_eq!(
        (p.id.as_str(), p.summary.as_str()),
        ("u300", "2 packages updated")
    );

    let stale = STATUS.replace("\"stale\":false", "\"stale\":true");
    assert!(
        parse_status(&stale).unwrap().waiting().is_none(),
        "a stale update is redone, not shown"
    );
    let plain = STATUS.replace("FullSnapshots", "PikkoPackagesOnly");
    assert_eq!(
        parse_status(&plain).unwrap().safety,
        Safety::PikkoPackagesOnly
    );
}

#[test]
fn running_root_comes_from_the_kernel_command_line() {
    assert_eq!(
        running_root("BOOT_IMAGE=/vmlinuz root=UUID=1 pikko.root=u200 quiet"),
        "u200"
    );
    assert_eq!(running_root("BOOT_IMAGE=/vmlinuz root=UUID=1 quiet"), "@");
    // Anything that is not a plain version name counts as the base root.
    assert_eq!(running_root("pikko.root=../etc quiet"), "@");
    assert_eq!(running_root("pikko.root= quiet"), "@");
}

#[test]
fn rows_are_updates_only_and_say_where_going_back_is_possible() {
    let list = parse_list(LIST).unwrap();
    // Running u200; u300 is prepared for the next restart.
    let rows = update_rows(&list, "u200", Some("u300"));
    let ids: Vec<_> = rows.iter().map(|r| r.id.as_str()).collect();
    assert_eq!(
        ids,
        ["u300", "u200", "u100", "u050"],
        "the conversion's way back is not an update"
    );
    let can = |id: &str| rows.iter().find(|r| r.id == id).unwrap().can_go_back;
    assert!(!can("u300"), "the waiting update has not been started yet");
    assert!(can("u200"), "the running update can be undone: start u100");
    assert!(can("u100"), "an older one too: start the base root");
    assert!(
        !can("u050"),
        "a record from before 0.4.0 does not say what it was made from"
    );
    assert_eq!(rows[1].name, "5 packages updated");
    assert_eq!(rows[1].created_unix, 200);
}

#[test]
fn going_back_starts_the_version_the_update_was_made_from() {
    let list = parse_list(LIST).unwrap();
    assert_eq!(
        go_back_target(&list, "u200", "u200", Some("u300")),
        Ok("u100".to_string())
    );
    assert_eq!(
        go_back_target(&list, "u100", "u200", None),
        Ok("@".to_string())
    );
    // The version it was made from is the one running now: nothing to go back to.
    assert!(go_back_target(&list, "u100", "@", None).is_err());
    // Made from a version that is no longer kept.
    let gone = LIST.replace("\"from\":\"u100\"", "\"from\":\"u099\"");
    assert!(go_back_target(&parse_list(&gone).unwrap(), "u200", "u200", None).is_err());
    assert!(go_back_target(&list, "nope", "u200", None).is_err());
    assert!(go_back_target(&list, "c010", "u200", None).is_err());
}
