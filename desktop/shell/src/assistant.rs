//! The shell's link to agentd: one [`AgentClient`] (built once, with its
//! ask activity reported; clone it for every later use), the Tokio runtime
//! it needs, and the AI indicator's state machine fed from it.
//!
//! The indicator is fed only by agentd: its event stream
//! ([`AgentClient::signals`], polled for as long as the shell runs) and the
//! activity of the shell's own asks, drained in the same loop, activity
//! first, so a late line from an ask that died with agentd is seen before
//! agentd's next `Up` and can never paint the indicator. It starts at
//! "Assistant off" and stays there while agentd is down.

use std::time::Instant;

use futures_util::StreamExt;
use gtk4::glib;
use pikko_shell_core::agent::{AgentClient, AgentSignal, AskActivity};
use pikko_shell_core::indicator::{IndicatorKind, IndicatorModel};
use tokio::runtime::Runtime;
use tokio::sync::mpsc::UnboundedReceiver;

/// agentd's client and the runtime its futures run on.
pub struct Assistant {
    /// Futures from [`client`](Assistant::client) must run here (spawn them
    /// with `runtime.spawn` and await the handle on the main loop), never
    /// polled on the bare GTK main loop.
    #[allow(dead_code)] // The dock (Task 13) asks through it.
    pub runtime: Runtime,
    #[allow(dead_code)]
    pub client: AgentClient,
}

/// Starts following agentd: `on_change` runs on the GTK main loop with each
/// new indicator state. `None` (the indicator stays off) when there is no
/// runtime directory or no runtime.
pub fn start(on_change: impl Fn(IndicatorKind) + 'static) -> Option<Assistant> {
    let runtime = tokio::runtime::Builder::new_multi_thread()
        .worker_threads(1)
        .thread_name("pikko-agent")
        .enable_all()
        .build()
        .map_err(|e| eprintln!("pikko-shell: no runtime for agentd's client: {e}"))
        .ok()?;
    let Some(client) = AgentClient::from_env() else {
        eprintln!("pikko-shell: XDG_RUNTIME_DIR is not set; the assistant shows as off");
        return None;
    };
    let (activity_tx, activity) = tokio::sync::mpsc::unbounded_channel();
    let client = client.with_activity(activity_tx);
    let (tx, rx) = async_channel::unbounded();
    runtime.spawn(follow(client.signals(), activity, tx));
    glib::MainContext::default().spawn_local(async move {
        while let Ok(kind) = rx.recv().await {
            on_change(kind);
        }
    });
    Some(Assistant { runtime, client })
}

/// The indicator's loop: signals and ask activity in, each new state out
/// (and a redraw at the end of the cloud hold).
async fn follow(
    signals: impl futures_util::Stream<Item = AgentSignal> + Send + 'static,
    mut activity: UnboundedReceiver<AskActivity>,
    out: async_channel::Sender<IndicatorKind>,
) {
    let mut signals = std::pin::pin!(signals);
    let mut model = IndicatorModel::new();
    let mut shown = None;
    loop {
        let now = Instant::now();
        let kind = model.state(now);
        if shown != Some(kind) {
            shown = Some(kind);
            if out.send(kind).await.is_err() {
                return;
            }
        }
        let wake = model.next_change(now);
        let until = tokio::time::Instant::from_std(wake.unwrap_or(now));
        tokio::select! {
            biased;
            Some(a) = activity.recv() => model.on_ask(&a, Instant::now()),
            s = signals.next() => match s {
                Some(s) => model.on_signal(&s, Instant::now()),
                None => return,
            },
            () = tokio::time::sleep_until(until), if wake.is_some() => {}
        }
    }
}
