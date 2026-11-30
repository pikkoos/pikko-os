use pikko_os_core::*;
use std::collections::BTreeSet;
use std::fs;
use std::path::{Path, PathBuf};

fn good() -> SystemFacts {
    SystemFacts {
        os_id: "ubuntu".into(),
        version_id: "26.04".into(),
        display_manager: Some("gdm3".into()),
        installed: ["gdm3", "gnome-shell"]
            .iter()
            .map(|s| s.to_string())
            .collect::<BTreeSet<_>>(),
        free_mb_root: 10_000,
        power: PowerFacts {
            has_battery: false,
            on_ac: false,
            battery_percent: None,
        },
        root_fstype: "ext4".into(),
        dpkg_locked: false,
        apt_working: true,
        existing_journal: None,
        in_gnome_session: true,
    }
}

const JARGON: &[&str] = &[
    "GPT",
    "ESP",
    "LUKS",
    "subvolume",
    "initramfs",
    "grub",
    "fsck",
];

#[test]
fn ubuntu_2604_gdm_passes() {
    assert_eq!(preflight(&good()), vec![]);
}

#[test]
fn unusual_installs_are_refused_in_plain_words() {
    let mut a = good();
    a.display_manager = Some("lightdm".into());
    assert_eq!(
        preflight(&a),
        vec![Refusal::OtherDisplayManager("lightdm".into())]
    );

    let mut b = good();
    b.installed.insert("plasma-desktop".into());
    assert_eq!(
        preflight(&b),
        vec![Refusal::OtherDesktopInstalled("plasma-desktop".into())]
    );

    let mut c = good();
    c.os_id = "linuxmint".into();
    c.version_id = "24.04".into();
    assert_eq!(preflight(&c), vec![Refusal::NotUbuntu2604]);

    for r in preflight(&a)
        .into_iter()
        .chain(preflight(&b))
        .chain(preflight(&c))
    {
        let w = r.words();
        for j in JARGON.iter().chain(&["dpkg", "apt", "display manager"]) {
            assert!(
                !w.to_lowercase().contains(&j.to_lowercase()),
                "{w} has jargon {j}"
            );
        }
        assert!(
            w.contains("USB") || w.contains("try again"),
            "no next step: {w}"
        );
    }
}

#[test]
fn other_display_managers_all_refused() {
    for dm in OTHER_DISPLAY_MANAGERS {
        let mut f = good();
        f.display_manager = Some((*dm).into());
        assert_eq!(preflight(&f).len(), 1);
    }
}

#[test]
fn battery_49_unplugged_refused_51_passes() {
    let mut f = good();
    f.power = PowerFacts {
        has_battery: true,
        on_ac: false,
        battery_percent: Some(49),
    };
    assert_eq!(preflight(&f), vec![Refusal::NeedPower]);
    f.power.battery_percent = Some(51);
    assert_eq!(preflight(&f), vec![]);
    f.power = PowerFacts {
        has_battery: true,
        on_ac: true,
        battery_percent: Some(3),
    };
    assert_eq!(preflight(&f), vec![]);
}

#[test]
fn not_enough_space_names_both_numbers() {
    let mut f = good();
    f.free_mb_root = 500;
    let r = preflight(&f);
    assert_eq!(
        r,
        vec![Refusal::NotEnoughSpace {
            need_mb: NEED_FREE_MB,
            have_mb: 500
        }]
    );
    assert!(r[0].words().contains("500") && r[0].words().contains("2048"));
}

fn scratch(name: &str) -> PathBuf {
    let d = std::env::temp_dir().join(format!("pikko-pre-{}-{name}", std::process::id()));
    let _ = fs::remove_dir_all(&d);
    fs::create_dir_all(&d).unwrap();
    d
}

fn put(root: &Path, rel: &str, body: &str) {
    let p = root.join(rel);
    fs::create_dir_all(p.parent().unwrap()).unwrap();
    fs::write(p, body).unwrap();
}

#[test]
fn no_battery_counts_as_power() {
    // A fixture tree with no power_supply directory: desktop, Docker, UTM VM.
    let root = scratch("nobat");
    put(&root, "etc/os-release", "ID=ubuntu\nVERSION_ID=\"26.04\"\n");
    let f = facts_from_root(&root, &Recorder::new()).unwrap();
    assert!(!f.power.has_battery);
    assert!(!preflight(&f).contains(&Refusal::NeedPower));
}

#[test]
fn peripheral_battery_is_not_the_computers_battery() {
    let root = scratch("periph");
    put(&root, "etc/os-release", "ID=ubuntu\nVERSION_ID=\"26.04\"\n");
    put(&root, "sys/class/power_supply/hidpp/type", "Battery\n");
    put(&root, "sys/class/power_supply/hidpp/scope", "Device\n");
    put(&root, "sys/class/power_supply/hidpp/capacity", "5\n");
    let f = facts_from_root(&root, &Recorder::new()).unwrap();
    assert!(!f.power.has_battery);
    assert!(!preflight(&f).contains(&Refusal::NeedPower));
}

#[test]
fn refuses_while_dpkg_locked() {
    let mut f = good();
    f.dpkg_locked = true;
    assert_eq!(preflight(&f), vec![Refusal::PackageManagerBusy]);
    let mut g = good();
    g.apt_working = false;
    assert_eq!(preflight(&g), vec![Refusal::PackageManagerBusy]);
}

#[test]
fn second_run_after_applied_says_already_converted() {
    let mut f = good();
    f.existing_journal = Some(JournalState::Applied);
    assert_eq!(preflight(&f), vec![Refusal::AlreadyConverted]);
    f.existing_journal = Some(JournalState::Undoing);
    assert_eq!(preflight(&f), vec![Refusal::UndoInProgress]);
    f.existing_journal = Some(JournalState::Undone);
    assert_eq!(preflight(&f), vec![]);
}

#[test]
fn facts_from_fixture_tree() {
    let root = scratch("fixture");
    put(
        &root,
        "etc/os-release",
        "NAME=\"Ubuntu\"\nID=ubuntu\nVERSION_ID=\"26.04\"\n",
    );
    put(&root, "etc/X11/default-display-manager", "/usr/sbin/gdm3\n");
    put(&root, "sys/class/power_supply/BAT0/type", "Battery\n");
    put(&root, "sys/class/power_supply/BAT0/capacity", "80\n");
    put(&root, "sys/class/power_supply/BAT0/scope", "System\n");
    put(&root, "sys/class/power_supply/AC/type", "Mains\n");
    put(&root, "sys/class/power_supply/AC/online", "0\n");
    put(&root, "var/lib/dpkg/lock-frontend", "");
    put(
        &root,
        "proc/self/mountinfo",
        "25 1 8:1 / / rw,relatime shared:1 - btrfs /dev/sda1 rw\n",
    );
    let mut j = Journal::new(Profile::Converted, 1);
    j.state = JournalState::Applied;
    j.save(&root.join("var/lib/pikko/conversion.json")).unwrap();

    let f = facts_from_root(&root, &Recorder::new()).unwrap();
    assert_eq!(f.os_id, "ubuntu");
    assert_eq!(f.version_id, "26.04");
    assert_eq!(f.display_manager.as_deref(), Some("gdm3"));
    assert!(f.power.has_battery && !f.power.on_ac);
    assert_eq!(f.power.battery_percent, Some(80));
    assert_eq!(f.root_fstype, "btrfs");
    assert!(!f.dpkg_locked, "an unheld lock file is not a lock");
    assert!(f.apt_working);
    assert_eq!(f.existing_journal, Some(JournalState::Applied));
    assert!(f.free_mb_root > 0);
}
