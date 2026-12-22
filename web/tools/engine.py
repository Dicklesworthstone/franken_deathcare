#!/usr/bin/env python3
"""Exports the FrankenSim crates that web/works compiles, at pinned commits, beside this repository.

    python3 -I web/tools/engine.py

FrankenSim and asupersync are the owner's own projects and live next to this one. The export is a
plain copy (`git archive`), never a clone, so that work going on in those trees cannot change what
the website is built from. Test-only sections of the manifests are left out: they name other
repositories, and nothing here builds those crates' tests.
"""

import io
import re
import subprocess
import tarfile
from pathlib import Path

PROJECTS = Path(__file__).resolve().parents[3]
OUT = PROJECTS / "franken_deathcare_web_engine"
FRANKENSIM = "cc946af504"
ASUPERSYNC = "9aa6ac6978"
WANTED = ["fs-ga", "fs-machine", "fs-math", "fs-mbd", "fs-modal"]


def git(repo, *args):
    return subprocess.run(["git", "-C", str(PROJECTS / repo), *args], check=True, capture_output=True).stdout


def sections(manifest):
    """A manifest's sections, each with its header line."""
    return re.split(r"(?m)^(?=\[)", manifest)


def built(manifest):
    """The manifest without what only its own tests, or another project, would use, and without its programs."""
    drop = re.compile(r"^\[+(target\..*\.)?(dev-dependencies|bin|test|bench|example)\b")
    kept = "".join(s for s in sections(manifest) if not drop.match(s))
    # Optional bridges to the owner's other projects, and the features that would switch them on.
    away = re.compile(r'(?m)^([\w-]+) = \{ path = "\.\./\.\./\.\./(?!asupersync").*optional = true.*\n')
    for name in away.findall(kept):
        kept = re.sub(rf'(?m)^[\w-]+ = \[[^\]\n]*"dep:{name}"[^\]\n]*\]\n', "", kept)
    return away.sub("", kept)


def crates():
    """Every FrankenSim crate the wanted ones need, found by following their path dependencies."""
    seen, queue = set(), list(WANTED)
    while queue:
        name = queue.pop()
        if name in seen:
            continue
        seen.add(name)
        manifest = built(git("frankensim", "show", f"{FRANKENSIM}:crates/{name}/Cargo.toml").decode())
        queue += re.findall(r'path\s*=\s*"\.\./(fs-[\w-]+)"', manifest)
    return sorted(seen)


def export(repo, commit, paths, to):
    with tarfile.open(fileobj=io.BytesIO(git(repo, "archive", commit, *paths))) as archive:
        archive.extractall(to, filter="data")


def main():
    names = crates()
    sim, runtime = OUT / "frankensim", OUT / "asupersync"
    export("frankensim", FRANKENSIM, ["Cargo.toml", "Cargo.lock", "LICENSE", "constellation.lock", "rust-toolchain.toml", *(f"crates/{n}" for n in names)], sim)
    members = ["asupersync-macros", "asupersync-zstd", "franken_kernel", "franken_evidence", "franken_decision"]
    export("asupersync", ASUPERSYNC, ["Cargo.toml", "LICENSE", "README.md", "build.rs", "src", "assets/dashboard.html", *members], runtime)
    # Tables that the crates compile in from the repository's data folder.
    sources = "".join(f.read_text() for n in names for f in (sim / "crates" / n / "src").rglob("*.rs"))
    tables = sorted(set(re.findall(r'"/?(?:\.\./)+(data/[^"\n]+)"', sources)))
    export("frankensim", FRANKENSIM, tables, sim)
    for manifest in [*(sim / "crates" / n / "Cargo.toml" for n in names), *(runtime / m / "Cargo.toml" for m in members)]:
        manifest.write_text(built(manifest.read_text()))
    root = sim / "Cargo.toml"
    listed = "".join(f'    "crates/{n}",\n' for n in names)
    text = re.sub(r"(?ms)^members = \[.*?^\]", f"members = [\n{listed}]", root.read_text())
    text = re.sub(r"(?ms)^exclude = \[.*?^\]\n", "", text)
    # The workspace's root becomes a package that passes the wanted crates on. A build host is sent
    # the whole folder of a package, but only the manifest of a bare workspace, and fs-la's build
    # script reads constellation.lock from the root.
    wanted = "".join(f'{n} = {{ path = "crates/{n}" }}\n' for n in WANTED)
    root.write_text(f'[package]\nname = "engine"\nversion = "0.0.1"\nedition = "2024"\npublish = false\n\n[dependencies]\n{wanted}\n{text}')
    (sim / "src").mkdir(exist_ok=True)
    (sim / "src/lib.rs").write_text("//! The FrankenSim crates that franken_deathcare/web/works uses.\n" + "".join(f"pub use {n.replace('-', '_')};\n" for n in WANTED))
    root = runtime / "Cargo.toml"
    listed = "".join(f'    "{m}",\n' for m in [".", *members])
    root.write_text(re.sub(r"(?ms)^members = \[.*?^\]", f"members = [\n{listed}]", built(root.read_text())))
    (OUT / "README.md").write_text(
        f"FrankenSim {FRANKENSIM} and asupersync {ASUPERSYNC}, exported by franken_deathcare/web/tools/engine.py\n"
        "for the website's 3D scenes (web/works). Do not edit: change the commits in that script and run it again.\n"
    )
    print(f"{len(names)} FrankenSim crates and {len(tables)} data tables at {FRANKENSIM} and asupersync at {ASUPERSYNC} in {OUT}")


main()
