//! Task 30A: the `pikko-install` command line. Argument parsing, the stdin
//! document, exit codes and the pure choices behind `check` and `stage`.
//! Nothing here touches a disk; the binary tests only reach usage errors,
//! which are refused before any program is started.

use pikko_install::cli::{
    self, Command, ModeName, check_json, choose_disk, code_for, mode_for, parse_args,
    parse_payload, payload_matches, planner_refusals, stage_before, stages_for, target_allowed,
};
use pikko_install::*;
use std::io::Write;
use std::path::PathBuf;
use std::process::{Command as Proc, Stdio};

const PW: &str = "pw-30A-test-never-anywhere";

fn args(a: &[&str]) -> Vec<String> {
    a.iter().map(|s| s.to_string()).collect()
}

/// Exactly what pikko-job's `payload_for` sends (os/calamares/modules/pikko-job/main.py).
fn job_payload(mode: &str, password: Option<&str>) -> String {
    let mut doc = serde_json::json!({
        "mode": mode, "linux_mb": 40960, "disk_id": "sda", "typed_name": "",
        "answers": {"locale": "en_US.UTF-8", "keyboard": "us", "timezone": "UTC",
                    "hostname": "pikko", "login": "ana", "full_name": "Ana",
                    "picture": null, "encrypt": false},
        "secrets": {}
    });
    if let Some(p) = password {
        doc["secrets"]["account_password"] = p.into();
    }
    doc.to_string()
}

#[test]
fn argv_is_fixed_and_unknown_words_are_refused() {
    assert_eq!(parse_args(&args(&["check", "--json"])), Ok(Command::Check));
    assert_eq!(parse_args(&args(&["verify-boot"])), Ok(Command::VerifyBoot));
    assert_eq!(parse_args(&args(&["resume"])), Ok(Command::Resume));
    for id in [
        "Checks",
        "SavePtable",
        "CreatePartitions",
        "Format",
        "MountTarget",
        "CopySystem",
        "Configure",
        "Bootloader",
        "Finish",
    ] {
        assert_eq!(
            parse_args(&args(&["stage", id])),
            Ok(Command::Stage {
                id: StageId::from_name(id).unwrap(),
                target: None
            }),
            "{id}"
        );
    }
    for bad in [
        &[][..],
        &["check"][..],
        &["check", "--json", "--all"][..],
        &["--help"][..],
        &["stage"][..],
        &["stage", "checks"][..],
        &["stage", "Bogus"][..],
        &["stage", "Checks", "--password", PW][..],
        &["stage", "Checks", "Format"][..],
        &["verify-boot", "/boot/efi"][..],
        &["resume", "--json"][..],
        &["sh", "-c", "true"][..],
    ] {
        assert!(parse_args(&args(bad)).is_err(), "{bad:?} must be refused");
    }
}

#[test]
fn target_only_for_mount_target() {
    assert_eq!(
        parse_args(&args(&[
            "stage",
            "MountTarget",
            "--target",
            "/tmp/calamares-root-x"
        ])),
        Ok(Command::Stage {
            id: StageId::MountTarget,
            target: Some(PathBuf::from("/tmp/calamares-root-x"))
        })
    );
    for bad in [
        &["stage", "Format", "--target", "/mnt"][..],
        &["stage", "Checks", "--target", "/mnt"][..],
        &["stage", "MountTarget", "--target"][..],
        &["stage", "MountTarget", "--target", "relative/dir"][..],
        &["stage", "MountTarget", "--target", "/"][..],
        &["stage", "MountTarget", "--target", "/mnt/../etc"][..],
        &["stage", "MountTarget", "--target", "/mnt", "--target", "/x"][..],
    ] {
        assert!(parse_args(&args(bad)).is_err(), "{bad:?} must be refused");
    }
    let mountinfo = "22 1 8:2 / / rw - ext4 /dev/sda2 rw\n\
                     90 22 8:5 / /tmp/calamares-root-x rw - btrfs /dev/sda5 rw\n\
                     91 22 8:6 / /mnt/with\\040space rw - ext4 /dev/sda6 rw\n";
    let t = PathBuf::from("/tmp/calamares-root-x");
    assert!(target_allowed(&t, ModeName::Advanced, mountinfo));
    assert!(target_allowed(
        &PathBuf::from("/mnt/with space"),
        ModeName::Advanced,
        mountinfo
    ));
    // Only Advanced takes a target, and only a mount point.
    assert!(!target_allowed(&t, ModeName::Beside, mountinfo));
    assert!(!target_allowed(&t, ModeName::Replace, mountinfo));
    assert!(!target_allowed(
        &PathBuf::from("/tmp/not-mounted"),
        ModeName::Advanced,
        mountinfo
    ));
    assert!(!target_allowed(
        &PathBuf::from("/"),
        ModeName::Advanced,
        mountinfo
    ));
}

#[test]
fn payload_is_the_jobs_document_and_refuses_unknown_keys() {
    let mut buf = job_payload("beside", Some(PW)).into_bytes();
    let (req, secrets) = parse_payload(&mut buf).expect("the job's own document");
    assert_eq!(req.mode, ModeName::Beside);
    assert_eq!(req.linux_mb, 40960);
    assert_eq!(req.disk_id, "sda");
    assert_eq!(req.answers.login, "ana");
    assert_eq!(secrets.get(SecretKind::AccountPassword), Some(PW));
    assert!(!secrets.has(SecretKind::LuksPassphrase));

    let (req, secrets) = parse_payload(&mut job_payload("replace", None).into_bytes()).unwrap();
    assert_eq!(req.mode, ModeName::Replace);
    assert!(!secrets.has(SecretKind::AccountPassword));
    let mut luks =
        serde_json::from_str::<serde_json::Value>(&job_payload("advanced", None)).unwrap();
    luks["secrets"]["luks_passphrase"] = "lp".into();
    let (_, s) = parse_payload(&mut luks.to_string().into_bytes()).unwrap();
    assert_eq!(s.get(SecretKind::LuksPassphrase), Some("lp"));

    let base: serde_json::Value = serde_json::from_str(&job_payload("beside", None)).unwrap();
    let mut bad_docs = vec![];
    let mut v = base.clone();
    v["extra"] = 1.into();
    bad_docs.push(v);
    let mut v = base.clone();
    v["secrets"]["root_password"] = "x".into();
    bad_docs.push(v);
    let mut v = base.clone();
    v["answers"]["password"] = "x".into();
    bad_docs.push(v);
    for m in ["try", "none", "Beside", ""] {
        let mut v = base.clone();
        v["mode"] = m.into();
        bad_docs.push(v);
    }
    let mut v = base.clone();
    v.as_object_mut().unwrap().remove("answers");
    bad_docs.push(v);
    for d in bad_docs {
        assert!(
            parse_payload(&mut d.to_string().into_bytes()).is_err(),
            "{d} must be refused"
        );
    }
    assert!(parse_payload(&mut b"not json".to_vec()).is_err());
}

#[test]
fn password_never_in_errors_or_debug_and_buffer_wiped() {
    let mut buf = job_payload("beside", Some(PW)).into_bytes();
    let n = buf.len();
    let (req, secrets) = parse_payload(&mut buf).unwrap();
    assert_eq!(buf.len(), n);
    assert!(buf.iter().all(|b| *b == 0), "the stdin buffer is wiped");
    assert!(!format!("{req:?}").contains(PW));
    assert!(!format!("{secrets:?}").contains(PW));
    // A secret in the wrong place must not come back in the error words.
    let mut v: serde_json::Value = serde_json::from_str(&job_payload("beside", None)).unwrap();
    v["secrets"] = PW.into();
    let mut buf = v.to_string().into_bytes();
    let err = parse_payload(&mut buf).unwrap_err();
    assert!(!err.to_string().contains(PW), "{err}");
    assert!(buf.iter().all(|b| *b == 0), "wiped on error too");
    let mut v: serde_json::Value = serde_json::from_str(&job_payload("beside", None)).unwrap();
    v["linux_mb"] = PW.into();
    let err = parse_payload(&mut v.to_string().into_bytes()).unwrap_err();
    assert!(!err.to_string().contains(PW), "{err}");
}

#[test]
fn exit_codes_match_the_job() {
    // os/calamares/modules/pikko-job/main.py: EXIT_PLUG_IN, EXIT_STICK, EXIT_SECRETS = 20, 21, 22
    assert_eq!(code_for(&StageError::Paused(PauseReason::PlugIn)), 20);
    assert_eq!(code_for(&StageError::Paused(PauseReason::PutStickBack)), 21);
    assert_eq!(
        code_for(&StageError::Paused(PauseReason::NeedSecrets(vec![
            SecretKind::AccountPassword
        ]))),
        22
    );
    assert_eq!(code_for(&StageError::Failed("x".into())), 1);
    assert_eq!(code_for(&StageError::Journal("x".into())), 1);
    assert_eq!(cli::exit::DONE, 0);
    assert_eq!(cli::exit::FAILED, 1);
    assert_eq!(cli::exit::USAGE, 2);
    assert_eq!(cli::exit::REFUSED, 3);
    assert_eq!(cli::exit::PLUG_IN, 20);
    assert_eq!(cli::exit::STICK, 21);
    assert_eq!(cli::exit::SECRETS, 22);
}

fn part(node: &str, kind: PartKind) -> PartFacts {
    PartFacts {
        node: node.into(),
        start_mb: 1,
        size_mb: 100,
        kind,
        encrypted: Encrypted::No,
    }
}

fn disk(id: &str, size_mb: u64, windows: bool, removable: bool) -> DiskFacts {
    let mut partitions = vec![part(&format!("{id}1"), PartKind::Esp)];
    if windows {
        partitions.push(part(
            &format!("{id}2"),
            PartKind::WindowsNtfs { used_mb: 50 },
        ));
    }
    DiskFacts {
        id: id.into(),
        name: format!("Disk {id}"),
        size_mb,
        table: Table::Gpt,
        partitions,
        free: vec![FreeExtent {
            start_mb: 200,
            size_mb: 50 * 1024,
        }],
        removable,
        uefi_boot: true,
    }
}

#[test]
fn chosen_disk_skips_the_stick_and_removable() {
    let disks = vec![
        disk("sdb", 900_000, false, false),
        disk("sda", 200_000, true, false),
        disk("sdc", 2_000_000, true, true),
    ];
    // Windows first, even on a smaller disk; never a removable one.
    assert_eq!(choose_disk(&disks, None).unwrap().id, "sda");
    // The live medium is never chosen.
    assert_eq!(choose_disk(&disks, Some("sda")).unwrap().id, "sdb");
    // No Windows anywhere: the largest.
    let plain = vec![
        disk("sda", 100, false, false),
        disk("nvme0n1", 300, false, false),
    ];
    assert_eq!(choose_disk(&plain, None).unwrap().id, "nvme0n1");
    assert!(choose_disk(&[disk("sdc", 10, true, true)], None).is_none());
    assert!(choose_disk(&[], None).is_none());
}

#[test]
fn mode_comes_from_the_payload_and_the_disk() {
    let d = disk("sda", 200_000, true, false);
    let mut req = parse_payload(&mut job_payload("beside", None).into_bytes())
        .unwrap()
        .0;
    assert_eq!(
        mode_for(&req, &d),
        Ok(Mode::Beside {
            windows_node: "sda2".into(),
            linux_mb: 40960
        })
    );
    let no_win = disk("sda", 200_000, false, false);
    assert!(matches!(
        mode_for(&req, &no_win),
        Err(Refusal::UnsupportedLayout(_))
    ));
    req.mode = ModeName::Replace;
    req.typed_name = "Disk sda".into();
    assert_eq!(
        mode_for(&req, &d),
        Ok(Mode::Replace {
            disk_id: "sda".into(),
            typed_name: "Disk sda".into()
        })
    );
    req.mode = ModeName::Advanced;
    assert_eq!(mode_for(&req, &d), Ok(Mode::Advanced));
}

fn journal(mode: Mode, disk_id: &str) -> InstallJournal {
    InstallJournal::new(
        mode,
        OriginalFacts {
            disk_id: disk_id.into(),
            disk_size_mb: 200_000,
            ptable_dump: String::new(),
        },
        Answers {
            locale: "en_US.UTF-8".into(),
            keyboard: "us".into(),
            timezone: "UTC".into(),
            hostname: "pikko".into(),
            login: "ana".into(),
            full_name: "Ana".into(),
            picture: None,
            encrypt: false,
        },
        0,
    )
}

#[test]
fn payload_must_match_the_journal() {
    let mut req = parse_payload(&mut job_payload("beside", None).into_bytes())
        .unwrap()
        .0;
    let j = journal(
        Mode::Beside {
            windows_node: "sda2".into(),
            linux_mb: 40960,
        },
        "sda",
    );
    assert!(payload_matches(&j, &req));
    // The slider is shown again on Resume: the size already on the disk wins.
    req.linux_mb = 50000;
    assert!(payload_matches(&j, &req), "the journal's own size is used");
    req.linux_mb = 40960;
    req.disk_id = "sdb".into();
    assert!(!payload_matches(&j, &req), "another disk");
    req.disk_id = "sda".into();
    req.mode = ModeName::Replace;
    assert!(!payload_matches(&j, &req), "another mode");
    let r = journal(
        Mode::Replace {
            disk_id: "sda".into(),
            typed_name: "Disk sda".into(),
        },
        "sda",
    );
    req.typed_name = "Disk sda".into();
    assert!(payload_matches(&r, &req));
    req.typed_name = "disk sda".into();
    assert!(
        !payload_matches(&r, &req),
        "the typed name must be the same"
    );
    req.mode = ModeName::Advanced;
    assert!(payload_matches(&journal(Mode::Advanced, "sda"), &req));
}

#[test]
fn stages_run_in_the_fixed_order_only() {
    use StageId::*;
    assert_eq!(
        stages_for(ModeName::Beside),
        vec![
            Checks,
            SavePtable,
            CreatePartitions,
            Format,
            MountTarget,
            CopySystem,
            Configure,
            Bootloader,
            Finish
        ]
    );
    assert_eq!(
        stages_for(ModeName::Advanced),
        vec![
            Checks,
            MountTarget,
            CopySystem,
            Configure,
            Bootloader,
            Finish
        ]
    );
    // The first stage of the mode that is not done yet, before `id`.
    assert_eq!(
        stage_before(ModeName::Beside, Format, &[Checks]),
        Some(SavePtable)
    );
    assert_eq!(
        stage_before(
            ModeName::Beside,
            Format,
            &[Checks, SavePtable, CreatePartitions]
        ),
        None
    );
    assert_eq!(
        stage_before(ModeName::Advanced, MountTarget, &[Checks]),
        None
    );
    assert_eq!(stage_before(ModeName::Beside, Checks, &[]), None);
}

#[test]
fn check_json_is_what_prep_reads() {
    let d = disk("sda", 200_000, true, false);
    let rep = CheckReport {
        refusals: vec![Refusal::BitLocker, Refusal::NeedPower { percent: Some(40) }],
        notes: vec!["a note".into()],
    };
    let v = check_json(Some(&d), &rep.refusals, &rep.notes, None);
    assert_eq!(v["refusals"][0], "BitLocker");
    assert_eq!(v["refusals"][1]["NeedPower"]["percent"], 40);
    assert_eq!(v["disk"]["id"], "sda");
    assert_eq!(
        v["disk"]["partitions"][1]["kind"]["WindowsNtfs"]["used_mb"],
        50
    );
    assert_eq!(v["disk"]["free"][0]["size_mb"], 50 * 1024);
    assert!(v["resume"].is_null());
    assert_eq!(v["notes"][0], "a note");
    let j = journal(Mode::Advanced, "sda");
    let v = check_json(None, &[], &[], Some(&j));
    assert!(v["disk"].is_null());
    assert_eq!(v["resume"]["done"], serde_json::json!([]));
    assert_eq!(v["resume"]["answers"]["login"], "ana");
    assert!(
        v["resume"].get("plan_hash").is_none(),
        "only what the screens need"
    );
}

#[test]
fn planner_refusals_say_what_beside_cannot_do() {
    let ok = disk("sda", 200_000, true, false);
    assert!(planner_refusals(&ok).is_empty());
    let mut small = ok.clone();
    small.free = vec![FreeExtent {
        start_mb: 200,
        size_mb: 1024,
    }];
    assert_eq!(
        planner_refusals(&small),
        vec![Refusal::NotEnoughSpace {
            need_mb: MIN_LINUX_MB,
            have_mb: 1024
        }]
    );
    let mut mbr = ok.clone();
    mbr.table = Table::Mbr;
    assert_eq!(planner_refusals(&mbr), vec![Refusal::NoUefiWindows]);
    // No Windows: nothing to say about Beside. BIOS: checks() already says BiosBoot.
    assert!(planner_refusals(&disk("sda", 200_000, false, false)).is_empty());
    let mut bios = ok;
    bios.uefi_boot = false;
    assert!(planner_refusals(&bios).is_empty());
}

// ------------------------------------------------------- the real binary

fn bin(argv: &[&str], stdin: &str) -> (i32, String) {
    let mut c = Proc::new(env!("CARGO_BIN_EXE_pikko-install"))
        .args(argv)
        .env_clear()
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .expect("the binary starts");
    c.stdin
        .take()
        .unwrap()
        .write_all(stdin.as_bytes())
        .unwrap_or(());
    let o = c.wait_with_output().unwrap();
    let mut out = String::from_utf8_lossy(&o.stdout).into_owned();
    out.push_str(&String::from_utf8_lossy(&o.stderr));
    (o.status.code().unwrap_or(-1), out)
}

#[test]
fn binary_usage_errors_exit_2_before_anything_runs() {
    assert_eq!(bin(&[], "").0, 2);
    assert_eq!(bin(&["install"], "").0, 2);
    assert_eq!(bin(&["stage", "Checks", "--target", "/mnt"], "").0, 2);
    let (code, out) = bin(&["stage", "Checks", "--password", PW], "");
    assert_eq!(code, 2);
    assert!(!out.contains(PW), "argv is never echoed: {out}");
    // A bad document on stdin: refused, and nothing of it is printed back.
    let mut v: serde_json::Value = serde_json::from_str(&job_payload("beside", None)).unwrap();
    v["secrets"] = PW.into();
    let (code, out) = bin(&["stage", "Checks"], &v.to_string());
    assert_eq!(code, 2);
    assert!(!out.contains(PW), "{out}");
    let (code, out) = bin(&["stage", "Checks"], "");
    assert_eq!(code, 2, "{out}");
    // The one-line JSON answer on stdout says why, in plain words.
    let line = out.lines().next().unwrap_or("");
    let j: serde_json::Value = serde_json::from_str(line).expect("one JSON line");
    assert_eq!(j["result"], "bad_request");
    assert!(j["words"].as_str().is_some_and(|w| !w.is_empty()));
}
