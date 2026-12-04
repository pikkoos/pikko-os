# Task 37 report: Accounts page

Base: 7bfc9cb.

## Built
- Bridge: `AccountsList`, `AccountsSetName { name }`, `AccountsPickPicture`, `AccountsChangePassword` (namespace `Account`), reply types `AccountsListReply`, `AccountView`, `PasswordChangeReply` (TS files written by hand to match ts-rs output), 512-byte name limit in decode.
- `apps/settings/src/backend/accounts.rs`: AccountsService port (`ListCachedUsers`, `SetRealName`, `SetIconFile` on the signed-in account via `FindUserById`), cleaned names, "You" first, admin flag, picture scaled to a 256 px square JPEG and copied under `~/.local/share/pikko/` (content-named, old copies removed), `PasswordChanger` trait, `ChangeError`, `change_password` (checks: empty current, repeat mismatch, same as current, under 8 characters, over-long; none of these reach PAM) and plain-word mapping of PAM refusals.
- `app-host/src/pam_change.rs`: `PamChanger` (pam-client, service `passwd`, `chauthtok`, conversation answers current/new/new then refuses any further prompt; unused answers wiped).
- `app-host/src/secret_dialog.rs`: native three-field password window (`ask_password_change`).
- `app-host/src/apps/settings.rs`: handles the two window-needing calls (PAM runs on its own thread so a slow wrong-password wait does not freeze the window), serves only the signed-in person's own picture copy at `settings/accounts/picture/<name>`.
- UI: `pages/Accounts.tsx` + `accounts.css`, page turned on in `pages.ts`, mounted in `index.tsx`. No password input exists in the page; "Sign-in methods" says "Password".
- `pam-client` added to app-host (Cargo.toml and Cargo.lock entry); rustix `process` feature added to settings for the uid.

## Left out (ruling P36 or not on this branch)
- All tests, goldens, axe, `t_accounts.sh`, rig runs.
- The AccountsService mock `docker/rig/mocks/accounts_service.py` (Task 26's file, not on this branch), so `SetIconFile` is not added to it. `libpam0g-dev` was already in `rig.Dockerfile`.
- A test hook that feeds the dialog's values to a fake changer (the rig script `t_accounts.sh` would need it).

## Concerns
- Not compiled: `pikko-settings` and `pikko-app-host` need pkg-config/GTK (Linux). `pikko-app-bridge` checks clean; `npx tsc --noEmit` clean. The Rust in accounts.rs, pam_change.rs and the dialog should get a first compile on the Linux rig.
- PAM's real behaviour (prompt order of pam_unix/pam_pwquality, which error code a wrong current password gives) is unverified until the founder run.
- Passwords reach PAM as `CString`s; unused ones are wiped, the ones PAM takes are not under our control.
- AccountsService may refuse an icon under a home folder on a hardened setup; the error then shows "I couldn't change that."
