//! The update mode and window as Settings changes them (`set-mode`, `set-window`).
use pikko_snapup::modes::{Config, Mode};

fn dir() -> tempfile::TempDir {
    tempfile::tempdir().unwrap()
}

#[test]
fn save_then_load_round_trips() {
    let d = dir();
    let p = d.path().join("etc/pikko/snapup.toml");
    let c = Config {
        mode: Mode::TellMeFirst,
        window_start_hour: 2,
        window_end_hour: 4,
        allow_metered: true,
    };
    c.save(&p).unwrap();
    assert_eq!(Config::load(&p), c);
}

#[test]
fn mode_names_are_the_config_file_names() {
    for (word, m) in [
        ("automatic", Mode::Automatic),
        ("tell-me-first", Mode::TellMeFirst),
        ("manual", Mode::Manual),
    ] {
        assert_eq!(Mode::from_word(word), Some(m));
    }
    assert_eq!(Mode::from_word("Automatic"), None);
    assert_eq!(Mode::from_word("tell-me"), None);
}

#[test]
fn set_window_keeps_the_rest_and_refuses_a_bad_window() {
    let d = dir();
    let p = d.path().join("snapup.toml");
    Config {
        mode: Mode::Manual,
        allow_metered: true,
        ..Config::default()
    }
    .save(&p)
    .unwrap();
    let mut c = Config::load(&p);
    c.set_window(3, 6).unwrap();
    c.save(&p).unwrap();
    let back = Config::load(&p);
    assert_eq!((back.window_start_hour, back.window_end_hour), (3, 6));
    assert_eq!(back.mode, Mode::Manual);
    assert!(back.allow_metered);

    let mut c = Config::load(&p);
    for (s, e) in [(5, 5), (6, 3), (0, 24), (24, 25)] {
        assert!(c.set_window(s, e).is_err(), "{s}-{e} should be refused");
    }
    assert_eq!((c.window_start_hour, c.window_end_hour), (3, 6));
}

#[test]
fn save_leaves_no_temporary_file_and_is_world_readable() {
    use std::os::unix::fs::PermissionsExt;
    let d = dir();
    let p = d.path().join("snapup.toml");
    Config::default().save(&p).unwrap();
    let names: Vec<_> = std::fs::read_dir(d.path())
        .unwrap()
        .map(|e| e.unwrap().file_name().into_string().unwrap())
        .collect();
    assert_eq!(names, vec!["snapup.toml".to_string()]);
    let mode = std::fs::metadata(&p).unwrap().permissions().mode() & 0o777;
    assert_eq!(mode, 0o644);
}
