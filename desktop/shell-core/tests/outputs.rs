//! Output profiles (design 9.2.12, part 1): remembered display layouts in
//! `~/.config/pikko/displays.json`, keyed by the set of monitors plugged
//! in; a monitor never seen before extends to the right of the main
//! display and the first-plug card asks what to do with it.

use std::fs;
use std::os::unix::fs::PermissionsExt;
use std::path::PathBuf;

use pikko_bridge::{PlugChoice, Side};
use pikko_shell_core::outputs::{
    Head, HeadConfig, Layout, MAX_SETS, Mode, Plan, Profiles, Screens, Step, head_keys, set_key,
    suggest_scale,
};

fn scratch(name: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("pikko-outputs-{name}-{}", std::process::id()));
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(&dir).unwrap();
    dir
}

fn mode(width: u32, height: u32) -> Mode {
    Mode {
        width,
        height,
        refresh_mhz: 60_000,
        preferred: true,
        current: true,
    }
}

/// A 14-inch laptop panel: 1920x1080 on 344 mm.
fn laptop() -> Head {
    Head {
        name: "eDP-1".into(),
        make: "BOE".into(),
        model: "0x0AF1".into(),
        serial: String::new(),
        phys_mm: (344, 194),
        modes: vec![mode(1920, 1080)],
        internal: true,
    }
}

/// A 27-inch 4K monitor: 3840x2160 on 597 mm.
fn monitor() -> Head {
    Head {
        name: "DP-1".into(),
        make: "Dell Inc.".into(),
        model: "DELL U2720Q".into(),
        serial: "ABC123".into(),
        phys_mm: (597, 336),
        modes: vec![mode(3840, 2160)],
        internal: false,
    }
}

fn layout_of(plan: Plan) -> Layout {
    match plan {
        Plan::Apply(l) => l,
        Plan::AskFirstPlug { head, .. } => panic!("asked about {head}"),
    }
}

fn config<'a>(l: &'a Layout, name: &str) -> &'a HeadConfig {
    &l.get(name)
        .unwrap_or_else(|| panic!("{name} in {l:?}"))
        .config
}

#[test]
fn suggested_scale_follows_the_physical_size() {
    // 141 dpi laptop panel.
    assert_eq!(suggest_scale(1920, 344), 1.25);
    // 109 dpi 27-inch QHD.
    assert_eq!(suggest_scale(2560, 597), 1.0);
    // 163 dpi 27-inch 4K.
    assert_eq!(suggest_scale(3840, 597), 1.5);
    // No physical size (projectors, the rig's headless outputs): 1.
    assert_eq!(suggest_scale(1920, 0), 1.0);
    // Clamped to 1..3 whatever the EDID says.
    assert_eq!(suggest_scale(3840, 10), 3.0);
    assert_eq!(suggest_scale(800, 2000), 1.0);
}

#[test]
fn the_key_is_make_model_serial_and_a_set_is_sorted_and_joined() {
    assert_eq!(laptop().key(), "BOE|0x0AF1|");
    assert_eq!(monitor().key(), "Dell Inc.|DELL U2720Q|ABC123");
    assert_eq!(
        set_key(&[monitor(), laptop()]),
        "BOE|0x0AF1|;Dell Inc.|DELL U2720Q|ABC123"
    );
    // Outside text: a separator or a control character in a field can't
    // forge another key.
    let mut odd = monitor();
    odd.model = "A|B;C\u{7}".into();
    assert_eq!(odd.key(), "Dell Inc.|A_B_C|ABC123");
    // Two identical monitors without serials: told apart by plug order
    // (connector name).
    let mut a = monitor();
    a.serial.clear();
    let mut b = a.clone();
    b.name = "DP-2".into();
    let keys = head_keys(&[b.clone(), a.clone()]);
    assert_eq!(
        keys,
        [
            ("DP-1".to_owned(), "Dell Inc.|DELL U2720Q|".to_owned()),
            ("DP-2".to_owned(), "Dell Inc.|DELL U2720Q|#2".to_owned()),
        ]
    );
}

#[test]
fn a_single_unseen_screen_applies_at_its_suggested_scale_without_asking() {
    let p = Profiles::default();
    let l = layout_of(p.plan(&[laptop()]));
    let c = config(&l, "eDP-1");
    assert!(c.enabled && c.main);
    assert_eq!((c.x, c.y, c.scale), (0, 0, 1.25));
    assert_eq!(c.mode, None, "the compositor's mode is kept");
    assert_eq!(l.main(), Some("eDP-1"));
}

#[test]
fn unseen_head_asks_and_defaults_extend_right() {
    let mut p = Profiles::default();
    let alone = layout_of(p.plan(&[laptop()]));
    p.remember(&[laptop()], &alone);

    let heads = [laptop(), monitor()];
    let Plan::AskFirstPlug { head, default } = p.plan(&heads) else {
        panic!("an unseen monitor is asked about");
    };
    assert_eq!(head, "DP-1");
    let lap = config(&default, "eDP-1");
    assert!(lap.enabled && lap.main, "the laptop stays main");
    assert_eq!((lap.x, lap.y, lap.scale), (0, 0, 1.25));
    let mon = config(&default, "DP-1");
    assert!(mon.enabled && !mon.main);
    assert_eq!(mon.mirror_of, None);
    // Right of the laptop's 1920 / 1.25 = 1536 logical pixels.
    assert_eq!((mon.x, mon.y, mon.scale), (1536, 0, 1.5));

    // Plugged in at the first start too: the internal screen is main and
    // the external one is asked about.
    let Plan::AskFirstPlug { head, default } = Profiles::default().plan(&[monitor(), laptop()])
    else {
        panic!("asked");
    };
    assert_eq!(head, "DP-1");
    assert_eq!(default.main(), Some("eDP-1"));
}

#[test]
fn remembered_set_applies_without_asking() {
    let dir = scratch("remember");
    let path = dir.join("config/pikko/displays.json");
    let heads = [laptop(), monitor()];
    let mut p = Profiles::default();
    let Plan::AskFirstPlug { default, .. } = p.plan(&heads) else {
        panic!("asked");
    };
    let chosen = default
        .choose("DP-1", PlugChoice::Extend)
        .unwrap()
        .set_side("DP-1", Side::Left)
        .unwrap();
    p.remember(&heads, &chosen);
    p.save(&path).unwrap();

    let again = Profiles::load(&path);
    assert_eq!(layout_of(again.plan(&heads)), chosen);
    // In any plug order.
    assert_eq!(layout_of(again.plan(&[monitor(), laptop()])), chosen);
    // Each set has its own layout: the laptop alone is still main at 0,0.
    let alone = layout_of(again.plan(&[laptop()]));
    assert_eq!(
        (config(&alone, "eDP-1").x, alone.main()),
        (0, Some("eDP-1"))
    );

    // The file: keyed by the set, then per head, private to the user.
    let json: serde_json::Value = serde_json::from_slice(&fs::read(&path).unwrap()).unwrap();
    // (Each set also keeps when it was last used.)
    let set = &json["BOE|0x0AF1|;Dell Inc.|DELL U2720Q|ABC123"]["heads"];
    assert_eq!(
        set["Dell Inc.|DELL U2720Q|ABC123"],
        serde_json::json!({"enabled": true, "x": 0, "y": 0, "scale": 1.5,
            "mode": null, "main": false, "mirror_of": null})
    );
    assert_eq!(set["BOE|0x0AF1|"]["x"], 2560);
    let mode = |p: &std::path::Path| fs::metadata(p).unwrap().permissions().mode() & 0o777;
    assert_eq!(mode(&path), 0o600);
    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn make_main_moves_flag() {
    let p = Profiles::default();
    let Plan::AskFirstPlug { default, .. } = p.plan(&[laptop(), monitor()]) else {
        panic!("asked");
    };
    let l = default.make_main("DP-1").unwrap();
    assert_eq!(l.main(), Some("DP-1"));
    assert!(!config(&l, "eDP-1").main);
    // Positions stay as they were.
    assert_eq!((config(&l, "DP-1").x, config(&l, "eDP-1").x), (1536, 0));
    // Only a connected, enabled screen can be main.
    assert!(default.make_main("HDMI-A-9").is_none());
    let only = default.choose("DP-1", PlugChoice::OnlyMonitor).unwrap();
    assert!(only.make_main("eDP-1").is_none(), "the laptop is off");
}

#[test]
fn left_right_swap_positions() {
    let p = Profiles::default();
    let Plan::AskFirstPlug { default, .. } = p.plan(&[laptop(), monitor()]) else {
        panic!("asked");
    };
    assert_eq!(default.side("DP-1"), Some(Side::Right));
    let left = default.set_side("DP-1", Side::Left).unwrap();
    // The monitor (3840 / 1.5 = 2560 wide) first, the laptop after it.
    assert_eq!(
        (config(&left, "DP-1").x, config(&left, "eDP-1").x),
        (0, 2560)
    );
    assert_eq!(left.side("DP-1"), Some(Side::Left));
    assert_eq!(left.main(), Some("eDP-1"), "the main display stays main");
    let back = left.set_side("DP-1", Side::Right).unwrap();
    assert_eq!(back, default);
    assert!(default.set_side("HDMI-A-9", Side::Left).is_none());
}

#[test]
fn the_three_first_plug_choices() {
    let p = Profiles::default();
    let Plan::AskFirstPlug { default, .. } = p.plan(&[laptop(), monitor()]) else {
        panic!("asked");
    };
    assert_eq!(default.choose("DP-1", PlugChoice::Extend).unwrap(), default);
    // Mirror: remembered as the main display's copy (shown by wl-mirror,
    // Task 26), placed like an extended screen until then.
    let mirror = default.choose("DP-1", PlugChoice::Mirror).unwrap();
    assert_eq!(
        config(&mirror, "DP-1").mirror_of.as_deref(),
        Some("BOE|0x0AF1|")
    );
    assert_eq!(mirror.main(), Some("eDP-1"));
    // Only the monitor: it is main at 0,0 and the laptop is off.
    let only = default.choose("DP-1", PlugChoice::OnlyMonitor).unwrap();
    let mon = config(&only, "DP-1");
    assert!(mon.enabled && mon.main && (mon.x, mon.y) == (0, 0));
    let lap = config(&only, "eDP-1");
    assert!(!lap.enabled && !lap.main);
    assert!(default.choose("HDMI-A-9", PlugChoice::Extend).is_none());
}

#[test]
fn profiles_file_corrupt_is_ignored_not_fatal() {
    let dir = scratch("corrupt");
    let path = dir.join("pikko/displays.json");
    fs::create_dir_all(path.parent().unwrap()).unwrap();
    let heads = [laptop(), monitor()];
    for junk in [
        &b"{not json"[..],
        b"[]",
        b"{\"BOE|0x0AF1|\": 3}",
        b"{\"a\": {\"b\": {\"enabled\": \"yes\"}}}",
        b"",
        &[0xff, 0xfe, 0x00],
    ] {
        fs::write(&path, junk).unwrap();
        let p = Profiles::load(&path);
        assert!(
            matches!(p.plan(&heads), Plan::AskFirstPlug { .. }),
            "{junk:?} is ignored: the monitor is asked about again"
        );
    }
    // A missing file, a folder in its place, a file too big: the same.
    let _ = fs::remove_file(&path);
    assert_eq!(Profiles::load(&path), Profiles::default());
    fs::create_dir(&path).unwrap();
    assert_eq!(Profiles::load(&path), Profiles::default());
    fs::remove_dir(&path).unwrap();
    fs::write(&path, vec![b' '; 2 * 1024 * 1024]).unwrap();
    assert_eq!(Profiles::load(&path), Profiles::default());
    // A remembered layout that can't be right (no screen on, a scale out
    // of range) is not applied: the set is planned as if unseen.
    fs::write(
        &path,
        r#"{"BOE|0x0AF1|": {"BOE|0x0AF1|": {"enabled": false, "x": 0, "y": 0,
            "scale": 1.0, "mode": null, "main": false, "mirror_of": null}},
            "BOE|0x0AF1|;Dell Inc.|DELL U2720Q|ABC123": {
              "BOE|0x0AF1|": {"enabled": true, "x": 0, "y": 0, "scale": 40.0,
                "mode": null, "main": true, "mirror_of": null},
              "Dell Inc.|DELL U2720Q|ABC123": {"enabled": true, "x": 1536, "y": 0,
                "scale": 1.5, "mode": null, "main": false, "mirror_of": null}}}"#,
    )
    .unwrap();
    let p = Profiles::load(&path);
    let alone = layout_of(p.plan(&[laptop()]));
    assert!(config(&alone, "eDP-1").enabled);
    assert!(
        matches!(p.plan(&heads), Plan::Apply(_)),
        "known heads: no card"
    );
    let l = layout_of(p.plan(&heads));
    assert_eq!(config(&l, "eDP-1").scale, 1.25, "the bad scale is not used");
    // Saving over it works.
    let mut p = p;
    p.remember(&[laptop()], &alone);
    p.save(&path).unwrap();
    assert!(Profiles::load(&path) != Profiles::default());
    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn a_known_monitor_in_a_new_set_extends_without_asking() {
    let mut p = Profiles::default();
    let pair = [laptop(), monitor()];
    let Plan::AskFirstPlug { default, .. } = p.plan(&pair) else {
        panic!("asked");
    };
    p.remember(&pair, &default);
    // The monitor alone (lid closed at start): seen before, so no card.
    let l = layout_of(p.plan(&[monitor()]));
    assert_eq!(l.main(), Some("DP-1"));
}

#[test]
fn the_screens_follow_plugging_and_answer_the_card() {
    let dir = scratch("screens");
    let path = dir.join("pikko/displays.json");
    let mut s = Screens::load(&path);

    // Start: the laptop alone, remembered at once (nothing to ask).
    let step = s.heads_changed(vec![laptop()]);
    assert_eq!(step.ask, None);
    assert_eq!(step.apply.as_ref().and_then(|l| l.main()), Some("eDP-1"));
    assert_eq!(s.main(), Some("eDP-1"));
    assert!(Profiles::load(&path).plan(&[laptop()]) == Plan::Apply(step.apply.unwrap()));

    // The same set again (a mode or position change): nothing to do.
    assert_eq!(s.heads_changed(vec![laptop()]), Step::default());

    // A monitor: extended right at once, and asked about.
    let step = s.heads_changed(vec![laptop(), monitor()]);
    assert_eq!(step.ask.as_deref(), Some("DP-1"));
    assert_eq!(config(step.apply.as_ref().unwrap(), "DP-1").x, 1536);
    assert_eq!(s.asking(), Some("DP-1"));
    let card = s.card().unwrap();
    assert_eq!(
        (
            card.head.as_str(),
            card.label.as_str(),
            card.side,
            card.main
        ),
        ("DP-1", "DELL U2720Q", Side::Right, false)
    );

    // Extend, then the monitor goes left and becomes main.
    let l = s.choose("DP-1", PlugChoice::Extend).unwrap();
    assert_eq!(config(&l, "DP-1").x, 1536);
    assert_eq!(s.asking(), None, "answered");
    let l = s.set_side("DP-1", Side::Left).unwrap();
    assert_eq!(config(&l, "eDP-1").x, 2560);
    let l = s.make_main("DP-1").unwrap();
    assert_eq!(l.main(), Some("DP-1"));
    assert_eq!(s.main(), Some("DP-1"));
    assert!(s.make_main("HDMI-A-9").is_err());
    assert!(s.choose("HDMI-A-9", PlugChoice::Extend).is_err());

    // Unplugged: the laptop's own layout; plugged again: no card, and the
    // monitor is main on the left again.
    let step = s.heads_changed(vec![laptop()]);
    assert!(!step.close_card);
    assert_eq!(s.main(), Some("eDP-1"));
    let step = s.heads_changed(vec![laptop(), monitor()]);
    assert_eq!(step.ask, None);
    assert_eq!(s.main(), Some("DP-1"));
    assert_eq!(config(step.apply.as_ref().unwrap(), "eDP-1").x, 2560);

    // A second monitor; the card is dismissed (Esc): the default stays and
    // is remembered, so it isn't asked about again.
    let mut other = monitor();
    other.name = "HDMI-A-1".into();
    other.serial = "XYZ".into();
    let three = vec![laptop(), monitor(), other.clone()];
    let step = s.heads_changed(three.clone());
    assert_eq!(step.ask.as_deref(), Some("HDMI-A-1"));
    s.dismiss();
    assert_eq!(s.asking(), None);
    let _ = s.heads_changed(vec![laptop()]);
    assert_eq!(s.heads_changed(three).ask, None);

    // Unplugged while its card shows: the card closes, nothing remembered.
    let mut fourth = monitor();
    fourth.name = "HDMI-A-2".into();
    fourth.serial = "QQQ".into();
    let step = s.heads_changed(vec![laptop(), fourth.clone()]);
    assert_eq!(step.ask.as_deref(), Some("HDMI-A-2"));
    let step = s.heads_changed(vec![laptop()]);
    assert!(step.close_card);
    assert_eq!(s.asking(), None);
    assert_eq!(
        s.heads_changed(vec![laptop(), fourth]).ask.as_deref(),
        Some("HDMI-A-2")
    );
    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn a_card_label_is_plain_and_short() {
    let mut h = monitor();
    h.model = "  <b>Big\u{202E}screen</b> with a very long model name that goes on and on ".into();
    let label = h.label();
    assert!(label.chars().count() <= 40, "{label}");
    assert!(!label.contains('\u{202E}'));
    assert!(
        label.starts_with("<b>Big"),
        "shown as text, not markup: {label}"
    );
    let mut bare = monitor();
    bare.make.clear();
    bare.model.clear();
    assert_eq!(bare.label(), "Monitor");
}

/// A second monitor, never seen with the first.
fn other_monitor(name: &str, serial: &str) -> Head {
    let mut h = monitor();
    h.name = name.into();
    h.serial = serial.into();
    h
}

#[test]
fn past_the_limit_the_least_recently_used_set_goes() {
    let dir = scratch("lru");
    let path = dir.join("pikko/displays.json");
    let mut p = Profiles::default();
    let set_of = |i: usize| vec![laptop(), other_monitor("DP-1", &format!("S{i}"))];
    for i in 0..MAX_SETS {
        let heads = set_of(i);
        let l = match p.plan(&heads) {
            Plan::Apply(l) => l,
            Plan::AskFirstPlug { default, .. } => default,
        };
        assert!(p.remember_at(&heads, &l, 1_000 + i as u64));
    }
    // Set 0 is used again (plugged in): it is the newest now.
    p.used(&set_of(0), 5_000);
    p.save(&path).unwrap();
    let mut p = Profiles::load(&path);
    assert_eq!(p.len(), MAX_SETS);
    let heads = set_of(MAX_SETS);
    let Plan::AskFirstPlug { default, .. } = p.plan(&heads) else {
        panic!("a new monitor is asked about");
    };
    assert!(p.remember_at(&heads, &default, 6_000));
    assert_eq!(p.len(), MAX_SETS);
    // Set 1 (the least recently used) went; set 0 stayed.
    assert!(matches!(p.plan(&set_of(1)), Plan::AskFirstPlug { .. }));
    assert!(matches!(p.plan(&set_of(0)), Plan::Apply(_)));
    assert!(matches!(p.plan(&set_of(2)), Plan::Apply(_)));
    // The file keeps when each set was last used.
    p.save(&path).unwrap();
    let json: serde_json::Value = serde_json::from_slice(&fs::read(&path).unwrap()).unwrap();
    let key = set_key(&set_of(0));
    assert_eq!(json[&key]["used"], 5_000);
    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn a_file_from_before_last_used_times_still_loads() {
    let dir = scratch("old-format");
    let path = dir.join("pikko/displays.json");
    fs::create_dir_all(path.parent().unwrap()).unwrap();
    fs::write(
        &path,
        r#"{"BOE|0x0AF1|;Dell Inc.|DELL U2720Q|ABC123": {
              "BOE|0x0AF1|": {"enabled": true, "x": 2560, "y": 0, "scale": 1.25,
                "mode": null, "main": false, "mirror_of": null},
              "Dell Inc.|DELL U2720Q|ABC123": {"enabled": true, "x": 0, "y": 0,
                "scale": 1.5, "mode": null, "main": true, "mirror_of": null}}}"#,
    )
    .unwrap();
    let p = Profiles::load(&path);
    let l = layout_of(p.plan(&[laptop(), monitor()]));
    assert_eq!(l.main(), Some("DP-1"));
    assert_eq!(config(&l, "eDP-1").x, 2560);
    let _ = fs::remove_dir_all(&dir);
}
