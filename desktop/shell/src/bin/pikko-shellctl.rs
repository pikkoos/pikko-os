//! pikko-shellctl: asks the running shell to do one thing, by name. Each
//! verb is exactly one `org.pikkoos.Shell1` method; there are no other
//! arguments. labwc's key bindings run it (`Super` → `focus-ask-bar`).
//!
//! Exit codes: 0 done, 1 the shell didn't answer, 2 not a verb (clap).

use clap::Parser;
use clap::builder::PossibleValuesParser;
use pikko_shell_core::shellctl::{BUS_NAME, INTERFACE, PATH, Verb};

#[derive(Parser)]
#[command(name = "pikko-shellctl", about = "Ask Pikko's shell to do one thing")]
struct Args {
    /// What to do.
    #[arg(value_parser = PossibleValuesParser::new(Verb::ALL.iter().map(|v| v.name())))]
    verb: String,
}

fn main() -> std::process::ExitCode {
    let args = Args::parse();
    let Some(verb) = Verb::from_name(&args.verb) else {
        return std::process::ExitCode::from(2);
    };
    let result = zbus::block_on(async {
        let conn = zbus::Connection::session().await?;
        conn.call_method(Some(BUS_NAME), PATH, Some(INTERFACE), verb.method(), &())
            .await
            .map(|_| ())
    });
    match result {
        Ok(()) => std::process::ExitCode::SUCCESS,
        Err(e) => {
            eprintln!("pikko-shellctl: Pikko's shell didn't answer: {e}");
            std::process::ExitCode::from(1)
        }
    }
}
