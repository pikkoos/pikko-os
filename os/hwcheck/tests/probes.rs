mod common;
use common::{Fake, part};
use pikko_hwcheck::{Part, Verdict, check, check_with_sleep, tools};

#[test]
fn sleep_runs_only_on_request() {
    let s = Fake::laptop().cmd(tools::RTCWAKE, "");
    let r = check(&s);
    assert!(
        part(&r, Part::SleepWake)
            .words
            .contains("only when you ask")
    );
    let r = check_with_sleep(&s);
    assert_eq!(part(&r, Part::SleepWake).verdict, Verdict::Works);
    // No answer from rtcwake: not a pass.
    let r = check_with_sleep(&Fake::laptop());
    assert_eq!(part(&r, Part::SleepWake).verdict, Verdict::WontWorkYet);
}

#[test]
fn fingerprint_reader_matched_against_libfprint_list() {
    let supported = Fake::laptop()
        .file("/sys/bus/usb/devices/1-1/idVendor", "08ff\n")
        .file("/sys/bus/usb/devices/1-1/idProduct", "1600\n");
    assert_eq!(
        part(&check(&supported), Part::Fingerprint).verdict,
        Verdict::Works
    );
    let unsupported = Fake::laptop()
        .file("/sys/bus/usb/devices/1-1/idVendor", "08ff\n")
        .file("/sys/bus/usb/devices/1-1/idProduct", "ffff\n");
    assert_eq!(
        part(&check(&unsupported), Part::Fingerprint).verdict,
        Verdict::WontWorkYet
    );
}

#[test]
fn live_usb_stick_is_not_the_storage() {
    let only_stick = Fake::laptop().cmd(
        tools::LSBLK,
        r#"{"blockdevices":[{"name":"sda","type":"disk","size":"14.9G","rm":true,"rota":false}]}"#,
    );
    assert_eq!(
        part(&check(&only_stick), Part::Storage).verdict,
        Verdict::WontWorkYet
    );
}

#[test]
fn failing_disk_health_is_reported() {
    let s = Fake::laptop().cmd(
        &["smartctl", "-H", "-j", "/dev/nvme0n1"],
        r#"{"smart_status":{"passed":false}}"#,
    );
    let st = check(&s);
    let st = part(&st, Part::Storage);
    assert_eq!(st.verdict, Verdict::WontWorkYet);
    assert!(st.words.to_lowercase().contains("back up"), "{}", st.words);
}

#[test]
fn disk_names_are_checked_before_use() {
    assert!(tools::smartctl("nvme0n1").is_some());
    assert!(tools::smartctl("sda; rm -rf /").is_none());
    assert!(tools::smartctl("../sda").is_none());
    assert!(tools::smartctl("").is_none());
}

#[test]
fn camera_bluetooth_sound_touchpad_missing_say_so() {
    let s = Fake::laptop()
        .file("/sys/class/video4linux", "")
        .file("/sys/class/bluetooth", "")
        .file("/proc/asound/cards", "--- no soundcards ---\n")
        .cmd(
            tools::LIBINPUT,
            "Device:  AT keyboard\nCapabilities: keyboard\n",
        );
    let r = check(&s);
    for p in [Part::Camera, Part::Bluetooth, Part::Sound, Part::Touchpad] {
        assert_eq!(part(&r, p).verdict, Verdict::WontWorkYet, "{p:?}");
        assert!(part(&r, p).words.to_lowercase().contains("no "), "{p:?}");
    }
}

#[test]
fn no_screen_connected_is_not_a_pass() {
    let s = Fake::laptop().file("/sys/class/drm/card0-eDP-1/status", "disconnected\n");
    assert_eq!(
        part(&check(&s), Part::Displays).verdict,
        Verdict::WontWorkYet
    );
}

#[test]
fn old_32_bit_processor_wont_work() {
    let s = Fake::laptop().file(
        "/proc/cpuinfo",
        "processor : 0\nmodel name : Old\nflags : fpu sse\n",
    );
    assert_eq!(part(&check(&s), Part::Cpu).verdict, Verdict::WontWorkYet);
}

#[test]
fn no_printers_found_says_so() {
    let s = Fake::laptop().cmd(tools::PRINTERS, "");
    let r = check(&s);
    let p = part(&r, Part::NetworkPrinters);
    assert!(
        p.words.to_lowercase().contains("no printers"),
        "{}",
        p.words
    );
}

#[cfg(unix)]
#[test]
fn real_run_reports_failure_as_no_answer() {
    use pikko_hwcheck::Sys;
    use pikko_hwcheck::tools::RealSys;
    // A program that starts but exits nonzero (like rtcwake with no RTC) is no answer.
    assert_eq!(RealSys.run(&["sh", "-c", "exit 1"]), None);
    assert_eq!(RealSys.run(&["sh", "-c", "echo hi; exit 3"]), None);
    assert_eq!(
        RealSys.run(&["sh", "-c", "echo hi"]).as_deref(),
        Some("hi\n")
    );
}
