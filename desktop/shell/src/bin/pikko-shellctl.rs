//! pikko-shellctl: asks the running shell to do one thing, by name. Each
//! verb is exactly one `org.pikkoos.Shell1` call with fixed arguments;
//! there are no other arguments. labwc's key bindings run it (`Super` →
//! `focus-ask-bar`, `Super+C` → `toggle-control-centre`, `Super+N` →
//! `toggle-notifications`, the volume keys → `volume-up`, `volume-down`,
//! `mute-toggle`, the brightness keys → `brightness-up`, `brightness-down`,
//! which step by 5%, `Super+Space` → `toggle-command-bar`, `Super+M` →
//! `focus-menu-bar`, `Super+D` → `focus-dock`, `Super+E` → `open-home`,
//! `Print` → `screenshot`, `Super+L` → `lock`; `close-top-surface` is not
//! bound: Esc is each surface's own). labwc's root menu runs `log-out`: the
//! shell's Log out (apps asked to close first), never labwc's own Exit.
//!
//! `open-terminal` is the exception: labwc's root menu offers it as the safe
//! desktop's fallback, and Ctrl+Alt+T runs it, so it works with the shell
//! dead (ruling P13). It starts the first
//! installed terminal of a fixed list by desktop id (GIO, its own scope) with
//! `WAYLAND_DISPLAY` set to the apps' socket from `pikko/apps.env`; the real
//! socket labwc's child inherited never reaches the terminal.
//!
//! Exit codes: 0 done, 1 the shell didn't answer / no terminal started,
//! 2 not a verb (clap).

use clap::Parser;
use clap::builder::PossibleValuesParser;
use gio::prelude::*;
use pikko_shell_core::shellctl::{
    BUS_NAME, INTERFACE, OPEN_TERMINAL, PATH, Verb, apps_display, first_terminal, terminal_env,
    utf8_env,
};

#[derive(Parser)]
#[command(name = "pikko-shellctl", about = "Ask Pikko's shell to do one thing")]
struct Args {
    /// What to do.
    #[arg(value_parser = PossibleValuesParser::new(
        Verb::ALL.iter().map(|v| v.name()).chain([OPEN_TERMINAL])
    ))]
    verb: String,
}

fn fail(msg: &str) -> std::process::ExitCode {
    eprintln!("pikko-shellctl: {msg}");
    std::process::ExitCode::from(1)
}

fn open_terminal() -> std::process::ExitCode {
    let Some(runtime) = std::env::var_os("XDG_RUNTIME_DIR").filter(|v| !v.is_empty()) else {
        return fail("XDG_RUNTIME_DIR is not set");
    };
    let path = std::path::Path::new(&runtime).join("pikko/apps.env");
    let Some(display) = std::fs::read_to_string(&path)
        .ok()
        .and_then(|t| apps_display(&t))
    else {
        return fail("can't find the apps' screen socket, so no terminal was started");
    };
    let apps = gio::AppInfo::all();
    let find = |id: &str| apps.iter().find(|a| a.id().is_some_and(|i| i == id));
    let Some((id, info)) =
        first_terminal(|id| find(id).is_some()).and_then(|id| find(id).map(|i| (id, i)))
    else {
        return fail("no terminal is installed (Ptyxis, GNOME Terminal or foot)");
    };
    let base: Vec<(String, String)> = utf8_env(std::env::vars_os());
    let env = match terminal_env(&base, &display) {
        Ok(env) => env,
        Err(why) => return fail(&format!("{why}, so no terminal was started")),
    };
    // The terminal gets the allowlisted environment only: whatever else
    // labwc's child inherited is removed from the launch.
    let ctx = gio::AppLaunchContext::new();
    for (k, _) in std::env::vars_os() {
        if !k
            .to_str()
            .is_some_and(|k| env.iter().any(|(ek, _)| ek == k))
        {
            ctx.unsetenv(k);
        }
    }
    for (k, v) in &env {
        ctx.setenv(k, v);
    }
    match info.launch(&[], Some(&ctx)) {
        Ok(()) => std::process::ExitCode::SUCCESS,
        Err(e) => fail(&format!("can't start {id}: {e}")),
    }
}

fn main() -> std::process::ExitCode {
    let args = Args::parse();
    if args.verb == OPEN_TERMINAL {
        return open_terminal();
    }
    let Some(verb) = Verb::from_name(&args.verb) else {
        return std::process::ExitCode::from(2);
    };
    let result = zbus::block_on(async {
        let conn = zbus::Connection::session().await?;
        let call = verb.call();
        match call.step() {
            Some(step) => {
                conn.call_method(
                    Some(BUS_NAME),
                    PATH,
                    Some(INTERFACE),
                    call.method(),
                    &(step,),
                )
                .await
            }
            None => {
                conn.call_method(Some(BUS_NAME), PATH, Some(INTERFACE), call.method(), &())
                    .await
            }
        }
        .map(|_| ())
    });
    match result {
        Ok(()) => std::process::ExitCode::SUCCESS,
        Err(e) => fail(&format!("Pikko's shell didn't answer: {e}")),
    }
}
