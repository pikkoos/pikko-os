# Task 16: agentd SummarisePage (report)

Base: 999701f.

## Built
- `core/pikko-agent/src/summarise.rs`: `Service::summarise(title, text)`; wired into `service.rs` (`Request::SummarisePage`) and `lib.rs`.
- Empty tool list; page fenced with `guard::wrap_untrusted`; secrets masked before sending; input capped at 200 KB (char boundary), title at 300 chars, output at 1,500 chars. Tool calls in a reply are never run. Locked screen refuses (also by the existing lock gate).
- `cargo check -p pikko-agent` passes.

## Differs from the brief (ruling P35)
The brief said always local and never cloud. Ruling P35 says pressing Summarise is the user's ask, so the request goes to the cloud when a key is set, "This device only" is off and the spend cap allows; the reply carries `place: Cloud` ("in the cloud" tag). Otherwise it uses this device and tags `Device`. With "This device only" on, nothing leaves. With no on-device model (the v1 case) and no cloud, the reply is `Refused` with "Page summaries need the on-device assistant, which arrives in an update." The cloud is marked in use only while the request runs, like Ask.

## Left out
Tests (P36). The brief's `Done { place: Some(Device) }` always-local behaviour (replaced by P35).

## Concerns
- The place tag is the only "in the cloud" statement; the message text does not repeat it, unless a fallback notice applies. The add-on UI must show the tag.
- If the cloud fails, the chooser falls back to this device with a notice (existing behaviour); page text never goes anywhere but the device then.

## Fix round 1

- summarise.rs now calls the chooser with Route::Local, so page text can never reach the cloud, whatever key or "This device only" setting is present.
- Removed the CloudUse tracking and the Used::Cloud / Where::Cloud branches. Done and Refused replies always carry place Some(Where::Device).
- The chooser notice is ignored, so no cloud-key message is prepended to a summary.
- Header comment rewritten: page summaries are local only; P35 covers the Notes Summarise button, not browser pages.
- `cargo check -p pikko-agent` passes. No tests run (P36).
