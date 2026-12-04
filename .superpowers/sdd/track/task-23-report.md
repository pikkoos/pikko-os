# Task 23 report: agentd music.play_mix

Base: 28013ff

Built: `music.play_mix` tool (enum of seven names, additionalProperties false, plan refuses anything else), a `MusicBus` trait with a Linux session-bus implementation calling `org.pikkoos.Music1.PlayMix(s)` at `/org/pikkoos/Music1`, a "not installed" plain-words reply, `JustDoesIt` tier, and a direct route in the router for phrases like "play my focus mix", "play focus music", "play the workout mix". Not added to `INVOCABLE`.

Files: core/pikko-agent/src/tools/music.rs (new), tools/mod.rs, tier.rs, router.rs.

Left out: all tests (ruling P36). `place: Some(Device)` on the reply: `Outcome` has no place field on this branch, so it is not set. Registered only on Linux (like media).

Concerns: `cargo check -p pikko-agent` passes on macOS, but the Linux zbus code is not compiled here. The ServiceUnknown/NameHasNoOwner mapping is how "not installed" is detected.
