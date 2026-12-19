#!/usr/bin/env python3
"""Check tracked Markdown links. Run from anywhere in the checkout.

Install with python3 -m pip install --only-binary=:all: --no-deps
--require-hashes -r .github/requirements-docs.txt in a virtual environment.
"""

import os
from pathlib import Path
import subprocess
import sys
import tempfile


def check(root):
    # An untracked local image must not hide a broken link. Mirror only
    # tracked paths, copying Markdown content but no large binary assets.
    names = subprocess.check_output(["git", "ls-files", "-z"], cwd=root)
    with tempfile.TemporaryDirectory() as folder:
        for name in os.fsdecode(names).split("\0"):
            if not name:
                continue
            source = root / name
            if source.is_symlink() or not source.is_file():
                continue
            target = Path(folder) / name
            target.parent.mkdir(parents=True, exist_ok=True)
            if source.suffix.lower() == ".md":
                target.write_bytes(source.read_bytes())
            else:
                target.touch()
        return subprocess.call([sys.executable, "-m", "packready", "check-links", folder])


if __name__ == "__main__":
    sys.exit(check(Path(__file__).resolve().parents[1]))
