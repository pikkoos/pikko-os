use std::path::{Path, PathBuf};

use pikko_session::env::{
    imported_env, real_display_path, session_env, trusted_env_contents, wl_dir,
};
use pikko_shell_core::layout::XkbLayout;

fn get<'a>(env: &'a [(String, String)], key: &str) -> Option<&'a str> {
    env.iter().find(|(k, _)| k == key).map(|(_, v)| v.as_str())
}

#[test]
fn session_env_has_pikko_desktop() {
    let env = session_env(None);
    assert_eq!(get(&env, "XDG_CURRENT_DESKTOP"), Some("Pikko:wlroots"));
    assert_eq!(get(&env, "XDG_SESSION_DESKTOP"), Some("pikko"));
    assert_eq!(get(&env, "MOZ_ENABLE_WAYLAND"), Some("1"));
    assert_eq!(get(&env, "QT_QPA_PLATFORM"), Some("wayland;xcb"));
    assert_eq!(get(&env, "ELECTRON_OZONE_PLATFORM_HINT"), Some("auto"));
    assert_eq!(get(&env, "XKB_DEFAULT_LAYOUT"), None);
    assert_eq!(get(&env, "XKB_DEFAULT_VARIANT"), None);
}

#[test]
fn session_env_carries_the_keyboard_layout() {
    let xkb = XkbLayout {
        layouts: "us,in".into(),
        variants: ",tam".into(),
    };
    let env = session_env(Some(&xkb));
    assert_eq!(get(&env, "XKB_DEFAULT_LAYOUT"), Some("us,in"));
    assert_eq!(get(&env, "XKB_DEFAULT_VARIANT"), Some(",tam"));
    assert_eq!(get(&env, "XDG_CURRENT_DESKTOP"), Some("Pikko:wlroots"));
}

#[test]
fn wl_dir_is_in_the_runtime_dir() {
    assert_eq!(
        wl_dir(Path::new("/run/user/1000")),
        PathBuf::from("/run/user/1000/pikko-wl")
    );
}

#[test]
fn a_display_name_is_found_in_the_runtime_dir() {
    assert_eq!(
        real_display_path("wayland-0", Path::new("/run/user/1000")),
        Some(PathBuf::from("/run/user/1000/wayland-0"))
    );
}

#[test]
fn an_absolute_display_is_used_as_it_is() {
    assert_eq!(
        real_display_path(
            "/run/user/1000/pikko-wl/wayland-0",
            Path::new("/run/user/1000")
        ),
        Some(PathBuf::from("/run/user/1000/pikko-wl/wayland-0"))
    );
}

#[test]
fn an_empty_display_is_refused() {
    assert_eq!(real_display_path("", Path::new("/run/user/1000")), None);
}

#[test]
fn trusted_env_holds_the_display_as_given() {
    assert_eq!(
        trusted_env_contents("wayland-0").as_deref(),
        Some("WAYLAND_DISPLAY=wayland-0\n")
    );
    assert_eq!(
        trusted_env_contents("/run/user/1000/pikko-wl/wayland-0").as_deref(),
        Some("WAYLAND_DISPLAY=/run/user/1000/pikko-wl/wayland-0\n")
    );
}

#[test]
fn trusted_env_refuses_what_systemd_would_misread() {
    assert_eq!(trusted_env_contents(""), None);
    assert_eq!(
        trusted_env_contents("wayland-0\nLD_PRELOAD=/tmp/x.so"),
        None
    );
    assert_eq!(trusted_env_contents("way\0land"), None);
    assert_eq!(trusted_env_contents("a\"b"), None);
    assert_eq!(trusted_env_contents("a\\b"), None);
    assert_eq!(trusted_env_contents(" wayland-0"), None);
}

#[test]
fn imported_env_points_apps_at_the_restricted_socket() {
    let vars = |k: &str| match k {
        "XDG_CURRENT_DESKTOP" => Some("Pikko:wlroots".to_string()),
        "XDG_SESSION_ID" => Some("3".to_string()),
        "WAYLAND_DISPLAY" => Some("wayland-0".to_string()),
        _ => None,
    };
    let env = imported_env(Path::new("/run/user/1000/pikko/apps-wayland"), vars);
    assert_eq!(
        env,
        vec![
            (
                "WAYLAND_DISPLAY".to_string(),
                "/run/user/1000/pikko/apps-wayland".to_string()
            ),
            (
                "XDG_CURRENT_DESKTOP".to_string(),
                "Pikko:wlroots".to_string()
            ),
            ("XDG_SESSION_ID".to_string(), "3".to_string()),
        ]
    );
}

#[test]
fn imported_env_includes_display_when_xwayland_set_it() {
    let vars = |k: &str| match k {
        "DISPLAY" => Some(":0".to_string()),
        _ => None,
    };
    let env = imported_env(Path::new("/r/pikko/apps-wayland"), vars);
    assert_eq!(get(&env, "DISPLAY"), Some(":0"));
    assert_eq!(get(&env, "XDG_SESSION_ID"), None);
}
