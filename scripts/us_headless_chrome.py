#!/usr/bin/env -S python3 -IB
"""Launch the installed macOS Chrome for an offline Playwright test.

Crashpad can outlive the browser with its stderr pipe open. Playwright waits
for that pipe even after Chrome exits. Give this run a private diagnostic
file and preserve Playwright's browser process, arguments and protocol pipes.
"""
import os
from pathlib import Path
import sys

CHROME = "/Applications/Google Chrome.app/Contents/MacOS/Google Chrome"


def _profile(args, scratch):
    locations = [Path(arg.split("=", 1)[1]) for arg in args if arg.startswith("--user-data-dir=")]
    if len(locations) != 1 or "--headless" not in args or "--remote-debugging-pipe" not in args:
        raise ValueError("a headless Playwright profile and pipe are required")
    profile, = locations
    if (not profile.is_dir() or profile.resolve(strict=True) != profile
            or scratch not in profile.parents or profile.parent == scratch
            or profile.stat().st_dev != scratch.stat().st_dev):
        raise ValueError("a dedicated profile in external scratch is required")
    return profile


if __name__ == "__main__":
    if sys.platform != "darwin":
        sys.exit("macOS test launcher only")
    root = Path(os.environ["BIG_SCRATCH"]).resolve(strict=True)
    folder = _profile(sys.argv[1:], root)
    diagnostic = folder.parent / "chrome.stderr"
    print(f"Chrome diagnostics in {diagnostic}", file=sys.stderr, flush=True)
    fd = os.open(diagnostic, os.O_WRONLY | os.O_CREAT | os.O_EXCL, 0o600)
    try:
        os.dup2(fd, 2)
    finally:
        os.close(fd)
    os.execv(CHROME, [CHROME, *sys.argv[1:]])
