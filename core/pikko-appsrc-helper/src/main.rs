//! `pikko-appsrc-helper`: a short-lived process. One fixed command in, JSON lines out, exit.
//! It reads no stdin and, in a release build, none of our own environment.

mod protocol;

#[cfg(target_os = "linux")]
mod flatpak;

use pikko_appsrc::SourceBackend;

fn backends() -> Vec<Box<dyn SourceBackend>> {
    #[allow(unused_mut)]
    let mut v: Vec<Box<dyn SourceBackend>> = Vec::new();
    #[cfg(target_os = "linux")]
    v.push(Box::new(flatpak::FlatpakBackend::new()));
    v
}

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let stdout = std::io::stdout();
    let mut out = stdout.lock();
    let code = protocol::run(&args, &backends(), &mut out);
    std::process::exit(code);
}
