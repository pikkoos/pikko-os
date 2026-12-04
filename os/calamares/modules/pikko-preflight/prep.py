#!/usr/bin/env python3
"""Runs before Calamares starts (called by the `pikko-installer` launcher, as root) and turns
`pikko-install check --json` into the data the installer's QML views read.

Contract with the `pikko-install` CLI (fixed argv, no input):
  pikko-install check --json   ->  one JSON object on stdout, exit 0:
    { "refusals": [ "BitLocker" | {"NeedPower": {"percent": 40}} | {"NotEnoughSpace": {...}} ... ],
      "disk":     DiskFacts (os/install/src/plan.rs) of the disk the install would use,
      "resume":   null | { "done": ["Checks", ...], "answers": Answers }   (from resume_detect) }
Refusal values use serde's default external tagging, exactly as os/install/src/refusal.rs.

Writes OUT/prep.json and OUT/prep.js (`.pragma library` data for the QML views; QML cannot run
programs). Never receives or writes a secret. If the check itself fails, a `generic_failure`
screen blocks the install and says so in plain words (Try stays available)."""
import json
import pathlib
import subprocess
import sys
import tomllib

INSTALL = "/usr/bin/pikko-install"
MIN_LINUX_MB = 40 * 1024  # os/install/src/plan.rs MIN_LINUX_MB
HERE = pathlib.Path(__file__).resolve().parent

# Refusal variant -> screen id (snake_case of the variant; NeedPower is "on_battery").
SCREEN_OF = {
    "BitLocker": "bitlocker", "IntelRst": "intel_rst", "DiskErrors": "disk_errors",
    "WindowsHibernated": "windows_hibernated", "WindowsMarkedForCheck": "windows_marked_for_check",
    "NeedPower": "on_battery", "NotEnoughSpace": "not_enough_space", "BiosBoot": "bios_boot",
    "NoUefiWindows": "no_uefi_windows", "DiskNameMismatch": "disk_name_mismatch",
    "UnsupportedLayout": "unsupported_layout", "UnfinishedInstall": "unfinished_install",
}
# These do not stop the install: the choices screen shows them and offers what still works.
SOFT = ("not_enough_space", "no_uefi_windows", "disk_name_mismatch", "unfinished_install",
        "unfinished_replace")
# Order the blocking screens are shown in.
ORDER = ["bios_boot", "bitlocker", "intel_rst", "disk_errors", "windows_hibernated",
         "windows_marked_for_check", "on_battery", "unsupported_layout", "generic_failure"]


def gb(mb):
    tenths = -(-mb * 10 // 1024)
    return f"{tenths // 10} GB" if tenths % 10 == 0 else f"{tenths // 10}.{tenths % 10} GB"


def variant(r):
    """('NeedPower', {'percent': 40}) for a serde-tagged refusal."""
    if isinstance(r, str):
        return r, {}
    if isinstance(r, dict) and len(r) == 1:
        (k, v), = r.items()
        return k, v if isinstance(v, dict) else {"value": v}
    return "?", {}


def fill(text, **kw):
    for k, v in kw.items():
        text = text.replace("{" + k + "}", str(v))
    return text


def build(check, screens, words):
    """check: the parsed `check --json` object (or None when the check itself failed)."""
    blocking, soft = [], []
    disk = {}
    resume = None
    if check is None:
        blocking.append(("generic_failure", {}))
    else:
        for r in check.get("refusals", []):
            name, vals = variant(r)
            sid = SCREEN_OF.get(name)
            if sid == "unfinished_install" and vals.get("replace_started"):
                sid = "unfinished_replace"  # a Replace attempt: nothing of Windows to keep
            if sid is None:
                blocking.append(("generic_failure", {}))
            elif sid in SOFT:
                soft.append((sid, vals))
            else:
                blocking.append((sid, vals))
        d = check.get("disk") or {}
        free = [e.get("size_mb", 0) for e in d.get("free", [])]
        windows = [p for p in d.get("partitions", [])
                   if isinstance(p.get("kind"), dict) and "WindowsNtfs" in p["kind"]]
        disk = {
            "id": d.get("id", ""), "name": d.get("name", ""), "size_mb": d.get("size_mb", 0),
            "free_mb": max(free) if free else 0, "need_mb": MIN_LINUX_MB,
            "windows_node": windows[0]["node"] if windows else "",
        }
        resume = check.get("resume")
    blocking.sort(key=lambda b: ORDER.index(b[0]) if b[0] in ORDER else len(ORDER))

    def screen(sid, vals):
        s = screens[sid]
        sub = {"percent": vals.get("percent", ""), "need": gb(vals.get("need_mb", MIN_LINUX_MB)),
               "have": gb(vals.get("have_mb", disk.get("free_mb", 0))),
               "leftover": gb(vals.get("leftover_mb", 0))}
        return {"id": sid, "title": s["title"], "body": fill(s["body"], **sub), "action": s["action"]}

    if disk and disk["free_mb"] < MIN_LINUX_MB and not any(s == "not_enough_space" for s, _ in soft):
        soft.append(("not_enough_space", {"need_mb": MIN_LINUX_MB, "have_mb": disk["free_mb"]}))
    beside_ok = bool(disk) and bool(disk.get("windows_node")) and not any(
        s in ("not_enough_space", "no_uefi_windows", "unfinished_install", "unfinished_replace")
        for s, _ in soft)
    return {
        "blocking": [screen(s, v) for s, v in blocking],
        "soft": [screen(s, v) for s, v in soft],
        "install_enabled": not blocking,
        "beside_enabled": not blocking and beside_ok,
        "disk": disk,
        "resume": resume,
        "words": words,
        "stages": [k for k in words["stages"]],
    }


def users_presets(resume):
    """YAML fragment for Calamares's users.conf `presets`, so the users view opens pre-filled
    from the journal's answers on Resume (R11). Names only: the password is never stored and is
    asked again. None when there is nothing to fill. Values are JSON strings (valid YAML)."""
    a = (resume or {}).get("answers") or {}
    rows = [(k, a.get(src)) for k, src in (("fullName", "full_name"), ("loginName", "login"))]
    rows = [(k, v) for k, v in rows if isinstance(v, str) and v.strip()]
    if not rows:
        return None
    lines = ["", "presets:"]
    for k, v in rows:
        lines += [f"  {k}:", f"    value: {json.dumps(v)}", "    editable: true"]
    return "\n".join(lines) + "\n"


def next_run(choice_path="/run/pikko-installer/choice.ini"):
    """What the launcher does after the first Calamares run: "advanced" when the choices view saved
    the armed Advanced choice (it quits so a separate run with the partition and mount modules can
    start, ruling P32), otherwise "done". Only the exact value mode="advanced"/advanced counts."""
    try:
        with open(choice_path, encoding="utf-8") as f:
            for line in f:
                k, _, v = line.strip().partition("=")
                if k == "mode":
                    return "advanced" if v in ('"advanced"', "advanced") else "done"
    except OSError:
        pass
    return "done"


def run_check(exe=INSTALL):
    try:
        out = subprocess.run([exe, "check", "--json"], capture_output=True, timeout=120, check=False)
        if out.returncode != 0:
            return None
        return json.loads(out.stdout)
    except (OSError, subprocess.TimeoutExpired, ValueError):
        return None


def main(argv):
    if len(argv) == 2 and argv[0] == "--next":
        print(next_run(str(pathlib.Path(argv[1]) / "choice.ini")))
        return 0
    if len(argv) < 2 or argv[0] != "--out":
        print("usage: prep.py --out DIR [--check-json FILE]", file=sys.stderr)
        return 2
    out = pathlib.Path(argv[1])
    copy = HERE.parent.parent / "copy"
    if not copy.is_dir():
        copy = pathlib.Path("/usr/share/pikko-live/calamares/copy")
    screens = tomllib.loads((copy / "screens.toml").read_text(encoding="utf-8"))
    words = tomllib.loads((copy / "words.toml").read_text(encoding="utf-8"))
    if len(argv) >= 4 and argv[2] == "--check-json":  # tests: a recorded check result
        check = json.loads(pathlib.Path(argv[3]).read_text(encoding="utf-8"))
    else:
        check = run_check()
    data = build(check, screens, words)
    out.mkdir(parents=True, exist_ok=True)
    (out / "users-presets.conf").unlink(missing_ok=True)
    (out / "prep.json").write_text(json.dumps(data, indent=1), encoding="utf-8")
    (out / "prep.js").write_text(".pragma library\nvar data = " + json.dumps(data) + ";\n", encoding="utf-8")
    frag = users_presets(data["resume"])
    if frag:  # the launcher appends this to the users view's config
        (out / "users-presets.conf").write_text(frag, encoding="utf-8")
    return 0


if __name__ == "__main__":
    sys.exit(main(sys.argv[1:]))
