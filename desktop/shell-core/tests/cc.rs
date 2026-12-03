//! The computer-control service's pure parts: who may call it, the bar's
//! states, the events the helper takes, whether the screen is shared, and
//! how an app name is resolved.

use std::time::Instant;

use pikko_shell_core::cc::{
    BarPress, BarState, CcError, CcState, caller_ok, resolve_app, share_probe,
};

#[test]
fn caller_ok_needs_helper_exe_and_agentd_parent() {
    assert!(caller_ok("pikko-input-helper", "agentd"));
    assert!(!caller_ok("pikko-input-helper", "bash"));
    assert!(!caller_ok("gdbus", "agentd"));
    assert!(!caller_ok("gdbus", "bash"));
    // Not a prefix, a suffix or a path.
    assert!(!caller_ok("pikko-input-helper2", "agentd"));
    assert!(!caller_ok("pikko-input-helper", "agentd2"));
    assert!(!caller_ok("", ""));
}

#[test]
fn unknown_bar_state_is_rejected() {
    let mut s = CcState::default();
    let now = Instant::now();
    for bad in ["", "Looking", "busy", "working ", "hidden\n"] {
        assert_eq!(
            s.apply_bar(bad, "", now),
            Err(CcError::UnknownState),
            "{bad:?}"
        );
    }
    // A refused state changes nothing.
    assert_eq!(s.view().state, BarState::Hidden);
}

#[test]
fn bar_states_show_the_dot_the_bar_and_the_hold() {
    let mut s = CcState::default();
    let now = Instant::now();
    let v = s.apply_bar("looking", "", now).unwrap();
    assert!(v.looking && !v.bar && !v.hold);
    for st in ["working", "paused", "needs_you"] {
        let v = s.apply_bar(st, "Opening Files", now).unwrap();
        assert!(v.bar && v.hold, "{st}");
        assert_eq!(v.text, "Opening Files");
    }
    let v = s.apply_bar("hidden", "ignored", now).unwrap();
    assert!(!v.looking && !v.bar && !v.hold);
    assert_eq!(v.text, "");
}

#[test]
fn bar_text_is_plain_and_short() {
    let mut s = CcState::default();
    let now = Instant::now();
    let long = "x".repeat(1000);
    let v = s
        .apply_bar("working", &format!("a\u{7}b\nc{long}"), now)
        .unwrap();
    assert!(!v.text.chars().any(char::is_control));
    assert!(v.text.chars().count() <= 200);
}

#[test]
fn events_are_taken_once() {
    let mut s = CcState::default();
    assert!(s.take_events().is_empty());
    s.on_bar_press(BarPress::Pause);
    s.on_bar_press(BarPress::Resume);
    s.on_bar_press(BarPress::Stop);
    assert_eq!(s.take_events(), ["pause", "resume", "stop"]);
    assert!(s.take_events().is_empty());
}

#[test]
fn the_event_queue_is_bounded_and_keeps_the_newest() {
    let mut s = CcState::default();
    for _ in 0..1000 {
        s.on_bar_press(BarPress::Pause);
    }
    s.on_bar_press(BarPress::Stop);
    let ev = s.take_events();
    assert!(ev.len() <= 64);
    assert_eq!(ev.last().map(String::as_str), Some("stop"));
}

const CAMERA: &str = r#"[
  {"id":40,"type":"PipeWire:Interface:Node","info":{"state":"running",
    "props":{"media.class":"Video/Source","node.name":"v4l2_input.camera"}}},
  {"id":41,"type":"PipeWire:Interface:Node","info":{"state":"running",
    "props":{"media.class":"Audio/Sink","application.process.id":7}}}
]"#;

#[test]
fn share_probe_sees_a_camera_node_and_ignores_pikkos_own() {
    assert!(share_probe(CAMERA, 4242));
    let own = r#"[{"id":1,"type":"PipeWire:Interface:Node","info":{"state":"running",
      "props":{"media.class":"Video/Source","application.process.id":4242}}}]"#;
    assert!(!share_probe(own, 4242));
    assert!(share_probe(own, 1));
    // A string pid counts the same.
    let own_str = own
        .replace("4242,", "\"4242\",")
        .replace("4242}", "\"4242\"}");
    assert!(!share_probe(&own_str, 4242));
    // Idle or suspended sources are not a share.
    let idle = CAMERA.replace("running", "idle");
    assert!(!share_probe(&idle, 4242));
    // A sink or a source of sound is not video.
    let audio = CAMERA.replace("Video/Source", "Audio/Source");
    assert!(!share_probe(&audio, 4242));
    // A virtual video source (a screencast) counts.
    let cast = CAMERA.replace("Video/Source", "Video/Source/Virtual");
    assert!(share_probe(&cast, 4242));
}

#[test]
fn share_probe_on_garbage_json_is_false_and_logged() {
    for bad in ["", "not json", "{}", "[1,2,{\"info\":3}]", "null"] {
        assert!(!share_probe(bad, 1), "{bad:?}");
    }
}

#[test]
fn an_app_name_resolves_exactly_ignoring_case() {
    let apps = vec![
        ("org.gnome.Files.desktop".to_owned(), "Files".to_owned()),
        ("firefox.desktop".to_owned(), "Firefox".to_owned()),
        ("a.desktop".to_owned(), "Notes".to_owned()),
        ("b.desktop".to_owned(), "notes".to_owned()),
    ];
    assert_eq!(
        resolve_app("files", &apps).as_deref(),
        Ok("org.gnome.Files.desktop")
    );
    assert_eq!(
        resolve_app("  Firefox ", &apps).as_deref(),
        Ok("firefox.desktop")
    );
    let unknown = resolve_app("Fire", &apps).unwrap_err();
    assert!(unknown.contains("isn't installed"), "{unknown}");
    let ambiguous = resolve_app("NOTES", &apps).unwrap_err();
    assert!(ambiguous.contains("More than one"), "{ambiguous}");
    assert!(resolve_app("", &apps).is_err());
}
