# Task 26 report: Language & region, layouts and input methods

Base: 04ab740.

Built:
- Bridge: namespace `Lang` and calls LangInfo, LangSetLanguage, LangSetRegion, LangSetLayouts, LangSetIms (all reply with `LangInfoReply`); size checks in decode.rs; hand-written ts types in ui/src/gen/apps (tests off).
- Backend `desktop/apps/settings/src/backend/language.rs`: installed languages by endonym from `locale -a` (`parse_locale_a`, `PIKKO_LOCALE_A_FILE` under test-hooks); language to AccountsService `SetLanguage` for the caller's own uid; region through the `Region` pref (installed locales only) with `samples_now` preview (new small helper in syscore formats.rs); layouts from evdev.xml, written to `org.gnome.desktop.input-sources sources` via fixed-argv gsettings, at least one kept, system `ibus` sources preserved, then labwc folder composed again and `labwc --reconfigure`; input methods only from the installed list, profile written with `fcitx::profile` (old profile kept once as `profile.before-pikko`), `Fcitx5` pref set.
- Live layout: `session/src/compose.rs` now appends `XKB_DEFAULT_LAYOUT/VARIANT` (from GNOME's sources) to the composed labwc `environment`.
- `session/src/env.rs`: `XMODIFIERS=@im=fcitx`, `QT_IM_MODULE=fcitx` in the session env; both added to IMPORTED_NAMES (8 to 10) so apps started from the dock get them.
- Shell: `services/ime.rs` Driver follows `org.pikkoos.input fcitx5` and starts/stops `pikko-fcitx5.service` (added to systemd.rs allow-list, new `stop_unit`); started in main.rs; unit file `session/data/units/pikko-fcitx5.service` (not wanted by the target, ConditionFileIsExecutable) and packaged in shell/Cargo.toml.
- UI: `pages/Language.tsx` + `language.css`, page turned on in pages.ts, mounted in index.tsx. Without fcitx5 the section shows the brief's exact sentence.

Left out (P36): all tests (language.rs, settings-language.spec.ts, t_language.sh, golden), the dbusmock `docker/rig/mocks/accounts_service.py`, the `rig.Dockerfile` package line, the fcitx5 spike and `syscore/tests/fixtures/fcitx-ims.txt`, package-test/t_units updates for the new unit.

Concerns:
- pikko-settings, pikko-session and the shell do not build on this Mac; language.rs, ime.rs and compose.rs were read carefully and rustfmt-parsed but not compiled. app-bridge, syscore and `tsc --noEmit` pass. First Linux build may need small fixes (zbus Proxy calls in language.rs).
- The input-method ids are built as `m17n_<lang>_<name>` from `/usr/share/m17n/{ta,hi}-*.mim`; the real names were never recorded (spike skipped). Verify with `AvailableInputMethods` at the VM run (Task 28).
- fcitx5 runs on the apps' restricted socket; whether labwc exposes input-method/text-input to that socket is unverified.
- Extra: the labwc `environment` now carries XKB lines; `labwc --reconfigure` applying a changed layout live is as the brief states, unverified.
- `.superpowers/sdd/track/task-10-brief.md` was already modified in the worktree before this task; left unstaged.
