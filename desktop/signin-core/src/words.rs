//! Fixed wording for the greeter.

pub const FORGOT_STEPS: [&str; 2] = [
    "Ask someone who has an administrator account on this computer to set a new password for you in Settings.",
    "If no one else can, restart, choose Pikko recovery from the start-up menu, open a terminal there, and type passwd followed by your user name.",
];

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum GreeterPower {
    Sleep,
    Restart,
    ShutDown,
}

/// Sleep never needs it, so it gives an empty string.
pub fn power_denied_words(a: GreeterPower, others: &[String]) -> String {
    let verb = match a {
        GreeterPower::Sleep => return String::new(),
        GreeterPower::Restart => "restart",
        GreeterPower::ShutDown => "shut down",
    };
    format!(
        "Other people are signed in ({}). Sign in as one of them to {verb}.",
        others.join(", ")
    )
}
