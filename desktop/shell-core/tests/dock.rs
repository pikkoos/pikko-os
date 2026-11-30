//! The dock's pure logic: which apps it shows, the cards it shows for
//! agentd's answers, and the guards that keep one approve per click and one
//! undo per change.

use pikko_bridge::{AgentCard, DEFAULT_APPROVE_LABEL, DockApp};
use pikko_ipc::{Response, StatusInfo, Where};
use pikko_shell_core::agent::{AgentDown, AgentSignal, UNREADABLE_REPLY};
use pikko_shell_core::appmatch::AppEntry;
use pikko_shell_core::dock::{
    ALREADY_ANSWERED, ALREADY_UNDONE, DEFAULT_PINNED, DOCK_HEIGHT, DockAgent, app_scope_name,
    card_for, card_text, dock_apps,
};
use pikko_shell_core::shellctl::{self, Verb};
use pikko_shell_core::toplevel::Toplevel;
use uuid::Uuid;

fn app(id: &str, name: &str) -> AppEntry {
    AppEntry {
        id: id.into(),
        name: name.into(),
        wm_class: None,
    }
}

fn window(id: u32, app_id: &str, title: &str) -> Toplevel {
    Toplevel {
        id,
        app_id: app_id.into(),
        title: title.into(),
        ..Toplevel::default()
    }
}

fn ids(v: &[DockApp]) -> Vec<Option<&str>> {
    v.iter().map(|a| a.desktop_id.as_deref()).collect()
}

fn id(n: u128) -> Uuid {
    Uuid::from_u128(n)
}

fn status(safe_mode: Option<&str>) -> StatusInfo {
    StatusInfo {
        protocol: 2,
        version: "0.4.0".into(),
        device_only: true,
        cloud_configured: false,
        safe_mode: safe_mode.map(str::to_owned),
        locked: false,
        cloud_in_use: false,
    }
}

// ------------------------------------------------------------- apps

#[test]
fn default_pins_are_the_briefed_list() {
    assert_eq!(
        DEFAULT_PINNED,
        [
            "firefox_firefox.desktop",
            "firefox.desktop",
            "org.gnome.Nautilus.desktop",
            "org.gnome.Ptyxis.desktop"
        ]
    );
    assert_eq!(DOCK_HEIGHT, 96);
}

#[test]
fn uninstalled_pins_are_skipped() {
    let apps = vec![
        app("firefox_firefox.desktop", "Firefox"),
        app("org.gnome.Nautilus.desktop", "Files"),
        app("org.gnome.Ptyxis.desktop", "Terminal"),
    ];
    let launchable: Vec<String> = apps.iter().map(|a| a.id.clone()).collect();
    let pinned: Vec<String> = DEFAULT_PINNED.iter().map(|s| (*s).to_owned()).collect();
    let (pins, running) = dock_apps(&pinned, &apps, &launchable, &[]);
    assert_eq!(
        ids(&pins),
        [
            Some("firefox_firefox.desktop"),
            Some("org.gnome.Nautilus.desktop"),
            Some("org.gnome.Ptyxis.desktop")
        ]
    );
    assert_eq!(pins[1].name, "Files");
    assert!(
        pins.iter()
            .all(|p| p.windows.is_empty() && p.active_window.is_none())
    );
    assert!(running.is_empty());
}

#[test]
fn hidden_entries_and_repeats_are_not_pinned() {
    let apps = vec![app("a.desktop", "A"), app("hidden.desktop", "Hidden")];
    let launchable = vec!["a.desktop".to_owned()];
    let pinned = vec![
        "a.desktop".to_owned(),
        "hidden.desktop".to_owned(),
        "a.desktop".to_owned(),
        "../../etc/passwd".to_owned(),
    ];
    let (pins, _) = dock_apps(&pinned, &apps, &launchable, &[]);
    assert_eq!(ids(&pins), [Some("a.desktop")]);
}

#[test]
fn running_windows_join_their_pinned_app_or_are_listed_after() {
    let apps = vec![
        app("firefox_firefox.desktop", "Firefox"),
        app("org.gnome.Nautilus.desktop", "Files"),
        app("org.gnome.TextEditor.desktop", "Text Editor"),
    ];
    let launchable: Vec<String> = apps.iter().map(|a| a.id.clone()).collect();
    let pinned = vec![
        "firefox_firefox.desktop".to_owned(),
        "org.gnome.Nautilus.desktop".to_owned(),
    ];
    let mut editor = window(5, "org.gnome.TextEditor", "notes.txt");
    editor.activated = true;
    let windows = vec![
        window(2, "firefox", "Pikko OS"),
        editor,
        window(7, "org.example.TestApp", "A window"),
        window(9, "firefox", "Second"),
    ];
    let (pins, running) = dock_apps(&pinned, &apps, &launchable, &windows);
    assert_eq!(pins[0].windows, [2, 9]);
    assert_eq!(pins[0].active_window, None);
    assert!(pins[1].windows.is_empty());
    assert_eq!(ids(&running), [Some("org.gnome.TextEditor.desktop"), None]);
    assert_eq!(running[0].name, "Text Editor");
    assert_eq!(running[0].windows, [5]);
    assert_eq!(running[0].active_window, Some(5));
    // No installed app: the app id's last part, never the title.
    assert_eq!(running[1].name, "TestApp");
    assert_eq!(running[1].windows, [7]);
    // Hover shows the real app id and title of each window.
    assert_eq!(
        pins[0].detail.as_deref(),
        Some("firefox · Pikko OS\nfirefox · Second")
    );
    assert_eq!(
        running[1].detail.as_deref(),
        Some("org.example.TestApp · A window")
    );
    assert_eq!(pins[1].detail, None);
}

#[test]
fn a_borrowed_name_still_shows_the_real_app_id_on_hover() {
    // "x.firefox" matches Firefox by its last part (Task 11's order); the
    // hover keeps it honest.
    let apps = vec![app("firefox.desktop", "Firefox")];
    let launchable = vec!["firefox.desktop".to_owned()];
    let windows = vec![window(3, "x.firefox", "Totally Firefox")];
    let (_, running) = dock_apps(&[], &apps, &launchable, &windows);
    assert_eq!(running[0].name, "Firefox");
    assert_eq!(
        running[0].detail.as_deref(),
        Some("x.firefox · Totally Firefox")
    );
}

#[test]
fn hostile_window_text_is_plain_and_short() {
    let windows = vec![window(
        1,
        "evil\u{202e}gpj.exe",
        &format!("<b>bold</b>\u{200f}{}", "த".repeat(400)),
    )];
    let (_, running) = dock_apps(&[], &[], &[], &windows);
    let detail = running[0].detail.as_deref().unwrap();
    assert!(
        !detail.contains('\u{202e}') && !detail.contains('\u{200f}'),
        "{detail:?}"
    );
    assert!(detail.contains("<b>bold</b>"), "kept as text: {detail:?}");
    assert!(detail.chars().count() <= 130, "{}", detail.chars().count());
    assert!(!running[0].name.contains('\u{202e}'));
}

#[test]
fn windows_without_an_app_id_still_show() {
    let (_, running) = dock_apps(&[], &[], &[], &[window(4, "", "Untitled")]);
    assert_eq!(running.len(), 1);
    assert_eq!(running[0].name, "Window");
    assert_eq!(running[0].desktop_id, None);
    assert_eq!(running[0].detail.as_deref(), Some("Untitled"));
}

#[test]
fn matched_but_hidden_apps_cannot_be_launched_from_the_dock() {
    let apps = vec![app("helper.desktop", "Helper")];
    let windows = vec![window(1, "helper", "")];
    let (_, running) = dock_apps(&[], &apps, &[], &windows);
    assert_eq!(running[0].name, "Helper");
    assert_eq!(running[0].desktop_id, None);
}

#[test]
fn app_scopes_are_named_like_gnome_does() {
    assert_eq!(
        app_scope_name("firefox_firefox.desktop", 0x1a2b),
        "app-pikko-firefox_firefox-00001a2b.scope"
    );
    assert_eq!(
        app_scope_name("org.gnome.Nautilus.desktop", 0xffff_ffff),
        "app-pikko-org.gnome.Nautilus-ffffffff.scope"
    );
    // "-" separates the parts, so it is escaped; so is anything odd.
    assert_eq!(
        app_scope_name("my-app@x.desktop", 1),
        "app-pikko-my\\x2dapp\\x40x-00000001.scope"
    );
}

// ------------------------------------------------------------- cards

#[test]
fn answers_become_cards() {
    let done = Response::Done {
        message: "Made the text bigger.".into(),
        place: Some(Where::Device),
        change_id: Some(id(1)),
    };
    assert_eq!(
        card_for(Ok(done)),
        AgentCard::Done {
            message: "Made the text bigger.".into(),
            place: Some(Where::Device),
            change_id: Some(id(1)),
        }
    );
    let ask = Response::NeedsApproval {
        id: id(2),
        summary: "I'll free up 22 GB.".into(),
        details: vec![
            "Old installers (11.8 GB)".into(),
            "Browser cache (6.1 GB)".into(),
        ],
        not_run: vec!["Empty the bin".into()],
        approve_label: Some("Free up 22 GB".into()),
        place: Some(Where::Device),
    };
    assert_eq!(
        card_for(Ok(ask)),
        AgentCard::NeedsApproval {
            id: id(2),
            summary: "I'll free up 22 GB.".into(),
            details: vec![
                "Old installers (11.8 GB)".into(),
                "Browser cache (6.1 GB)".into()
            ],
            not_run: vec!["Empty the bin".into()],
            approve_label: "Free up 22 GB".into(),
            place: Some(Where::Device),
        }
    );
    assert_eq!(
        card_for(Ok(Response::Refused {
            message: "I can't do that.".into(),
            place: None
        })),
        AgentCard::Refused {
            message: "I can't do that.".into()
        }
    );
    assert_eq!(
        card_for(Ok(Response::Error {
            message: "That request ran out of time, so nothing was changed. Please ask again."
                .into()
        })),
        AgentCard::Error {
            message: "That request ran out of time, so nothing was changed. Please ask again."
                .into()
        }
    );
    // agentd went away (crashed, restarted mid-ask): Start it.
    assert_eq!(
        card_for(Err(AgentDown)),
        AgentCard::AssistantOff { safe_mode: None }
    );
    // Not an answer to an ask.
    for r in [
        Response::History(vec![]),
        Response::Working { place: None },
        Response::CloudUse { active: true },
    ] {
        assert_eq!(
            card_for(Ok(r)),
            AgentCard::Error {
                message: UNREADABLE_REPLY.into()
            }
        );
    }
}

#[test]
fn approval_label_is_plain_with_a_default() {
    let card = |label: Option<&str>| {
        card_for(Ok(Response::NeedsApproval {
            id: id(1),
            summary: "s".into(),
            details: vec![],
            not_run: vec![],
            approve_label: label.map(str::to_owned),
            place: None,
        }))
    };
    let label = |c: AgentCard| match c {
        AgentCard::NeedsApproval { approve_label, .. } => approve_label,
        other => panic!("{other:?}"),
    };
    assert_eq!(label(card(None)), DEFAULT_APPROVE_LABEL);
    assert_eq!(label(card(Some("  \u{202e} "))), DEFAULT_APPROVE_LABEL);
    assert_eq!(label(card(Some("Free\u{202e} up"))), "Free up");
    assert!(label(card(Some(&"x".repeat(500)))).chars().count() <= 60);
}

/// agentd's lists are shown exactly: every item, in order, as text.
#[test]
fn approval_lists_are_exact_and_plain() {
    let details: Vec<String> = (0..120).map(|i| format!("<img src=x> item {i}")).collect();
    let c = card_for(Ok(Response::NeedsApproval {
        id: id(1),
        summary: "Clean up".into(),
        details: details.clone(),
        not_run: vec!["a\u{2067}b".into()],
        approve_label: None,
        place: None,
    }));
    let AgentCard::NeedsApproval {
        details: shown,
        not_run,
        ..
    } = c
    else {
        panic!()
    };
    assert_eq!(shown, details);
    assert_eq!(not_run, ["ab"]);
}

#[test]
fn card_text_keeps_lines_and_cuts_by_grapheme() {
    assert_eq!(card_text("one\ntwo\u{0007}", 100), "one\ntwo");
    assert_eq!(card_text("\u{202e}a\r\nb ", 100), "a\nb");
    // Tamil: "கொ" is one grapheme (two code points); never split.
    let t = "கொ".repeat(10);
    let cut = card_text(&t, 4);
    assert_eq!(cut, "கொகொகொ…");
}

// ------------------------------------------------------------- guards

/// Review focus 3: a double-click on Approve (or Enter twice) sends one
/// approve, and nothing after it answers the same card again.
#[test]
fn approve_double_click_sends_one_request() {
    let mut agent = DockAgent::new();
    assert!(agent.answer(id(7)).is_ok());
    assert_eq!(agent.answer(id(7)), Err(ALREADY_ANSWERED));
    assert_eq!(agent.answer(id(7)), Err(ALREADY_ANSWERED));
    // Not now after Approve: still the same question.
    assert_eq!(agent.answer(id(7)), Err(ALREADY_ANSWERED));
    // Another question is its own.
    assert!(agent.answer(id(8)).is_ok());
}

#[test]
fn undo_twice_sends_one_request() {
    let mut agent = DockAgent::new();
    assert!(agent.undo(id(1)).is_ok());
    assert_eq!(agent.undo(id(1)), Err(ALREADY_UNDONE));
}

/// P4: an old agentd can only undo its latest change, so the shell says
/// whether the card's change is still the latest one reported.
#[test]
fn card_is_latest_follows_reported_changes() {
    let mut agent = DockAgent::new();
    let seq = agent.begin();
    agent.finish(
        seq,
        Ok(Response::Done {
            message: "Done".into(),
            place: None,
            change_id: Some(id(1)),
        }),
    );
    let (_, latest) = agent.undo(id(1)).unwrap();
    assert!(latest);

    let mut agent = DockAgent::new();
    let seq = agent.begin();
    agent.finish(
        seq,
        Ok(Response::Done {
            message: "Done".into(),
            place: None,
            change_id: Some(id(1)),
        }),
    );
    // Something else changed since (another client, or `pikko`).
    agent.on_signal(&AgentSignal::Event(Response::Changed {
        change_id: Some(id(2)),
        summary: "Moved a file".into(),
    }));
    let (_, latest) = agent.undo(id(1)).unwrap();
    assert!(!latest);
}

#[test]
fn late_answers_never_replace_a_newer_card() {
    let mut agent = DockAgent::new();
    let first = agent.begin();
    assert!(agent.show_working(first));
    let second = agent.begin();
    assert!(!agent.show_working(first));
    let done = || {
        Ok(Response::Done {
            message: "ok".into(),
            place: None,
            change_id: None,
        })
    };
    assert_eq!(agent.finish(first, done()), None);
    assert!(agent.finish(second, done()).is_some());
    // A Working line that arrives after the answer is not shown.
    assert!(!agent.show_working(second));
}

#[test]
fn pushed_approvals_show_as_cards() {
    let mut agent = DockAgent::new();
    let card = agent.on_signal(&AgentSignal::Event(Response::NeedsApproval {
        id: id(3),
        summary: "Open Settings and turn on Bluetooth".into(),
        details: vec!["Click Bluetooth".into()],
        not_run: vec![],
        approve_label: None,
        place: Some(Where::Device),
    }));
    assert!(matches!(
        card,
        Some(AgentCard::NeedsApproval { id: i, .. }) if i == id(3)
    ));
    // Answered once, like any other approval card.
    assert!(agent.answer(id(3)).is_ok());
    assert_eq!(agent.answer(id(3)), Err(ALREADY_ANSWERED));
}

#[test]
fn safe_mode_and_old_assistant_are_said_once() {
    let mut agent = DockAgent::new();
    assert_eq!(agent.on_signal(&AgentSignal::Up(status(None))), None);
    let msg = "I found a problem with your settings, so I'm asking before everything until you check them.";
    assert_eq!(
        agent.on_signal(&AgentSignal::Up(status(Some(msg)))),
        Some(AgentCard::AssistantOff {
            safe_mode: Some(msg.into())
        })
    );
    assert_eq!(agent.on_signal(&AgentSignal::Up(status(Some(msg)))), None);
    assert_eq!(agent.on_signal(&AgentSignal::Down), None);
    assert_eq!(
        agent.on_signal(&AgentSignal::TooOld),
        Some(AgentCard::AssistantTooOld)
    );
    assert_eq!(agent.on_signal(&AgentSignal::TooOld), None);
}

// ------------------------------------------------------------- Shell1

#[test]
fn shellctl_verbs_map_one_to_one_to_shell1_methods() {
    assert_eq!(shellctl::INTERFACE, "org.pikkoos.Shell1");
    assert_eq!(shellctl::PATH, "/org/pikkoos/Shell1");
    assert_eq!(shellctl::BUS_NAME, "org.pikkoos.Shell");
    let methods: Vec<&str> = shellctl::XML
        .split("<method name=\"")
        .skip(1)
        .map(|s| s.split('"').next().unwrap())
        .collect();
    let verbs: Vec<&str> = Verb::ALL.iter().map(|v| v.method()).collect();
    assert_eq!(methods, verbs);
    assert_eq!(Verb::FocusAskBar.name(), "focus-ask-bar");
    assert_eq!(Verb::FocusAskBar.method(), "FocusAskBar");
    for v in Verb::ALL {
        assert_eq!(Verb::from_name(v.name()), Some(*v));
        // The verb is the method in kebab case: nothing free-form.
        let kebab: String = v
            .method()
            .chars()
            .enumerate()
            .flat_map(|(i, c)| {
                let lower = c.to_ascii_lowercase();
                if c.is_ascii_uppercase() && i > 0 {
                    vec!['-', lower]
                } else {
                    vec![lower]
                }
            })
            .collect();
        assert_eq!(v.name(), kebab);
    }
    assert_eq!(Verb::from_name("rm -rf"), None);
    assert_eq!(Verb::from_name("FocusAskBar"), None);
}
