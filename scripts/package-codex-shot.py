#!/usr/bin/env python3
# SPDX-License-Identifier: GPL-3.0-or-later
"""Prepare a local Apple Silicon release directory. Never upload or install anything."""
from __future__ import annotations

import argparse
import hashlib
from pathlib import Path
import plistlib
import shutil
import subprocess
import zipfile

import codex_shot_signing as signing

ROOT = Path(__file__).resolve().parent.parent
ARTWORK = ROOT / "docs" / "codex-shot"
APP = "Codex Shot.app"
ZIP = "Codex Shot.zip"
LAUNCHER = ROOT / "scripts" / "antigravity-launcher"


def require(ok: bool, message: str) -> None:
    if not ok:
        raise SystemExit(message)


def checksum(path: Path) -> str:
    with path.open("rb") as stream:
        return hashlib.file_digest(stream, "sha256").hexdigest()


def sources() -> list[Path]:
    # Build from project sources and an explicit allowlist of new files.
    # Avoid user logs, screenshot history, untracked archives and local settings.
    tracked = subprocess.check_output(
        ["git", "ls-files", "-z", "--recurse-submodules"], cwd=ROOT
    ).decode().split("\0")
    paths = {ROOT / name for name in tracked if name}
    paths.update(
        ROOT / name
        for name in (
            "CODEX-SHOT.md",
            "scripts/build-codex-shot.sh",
            "scripts/codex_shot_signing.py",
            "scripts/package-codex-shot.py",
            "scripts/test-codex-shot-build.py",
            "snow_shot/resources/codex-shot-tray.png",
            "snow_shot/tests/codex_capture_workflow_tests.cpp",
            "snow_shot/tests/codex_shot_tests.cpp",
            "snow_shot/tests/codex_mock.py",
        )
    )
    paths.update(LAUNCHER / name for name in ("install.sh", "launcher", "test.zsh"))
    paths.update(
        ARTWORK / name
        for name in ("settings.png", "capture.png", "capture-general.png", "capture-tools.png",
                     "capture-sources.png", "capture-chats.png", "capture-existing.png", "selection.png")
    )
    for extension in ("h", "cpp", "mm"):
        paths.update((ROOT / "snow_shot/src/codex").glob("*." + extension))
    paths.discard(ROOT / "snow_shot/rust/snow-shot-updater")
    for path in paths:
        require(path.is_file() and not path.is_symlink(), f"Missing or invalid source file {path}")
        require(path.suffix not in {".pem", ".p12", ".key"} or
                b"PRIVATE KEY" not in path.read_bytes(), f"Private file {path}")
    for folder in ("snow-draw-engine", "snow_draw_qt", "snow-crates/crates/simd-paddle-ocr-rs"):
        require(any(p.is_relative_to(ROOT / folder) for p in paths), f"Missing submodule {folder}")
    return sorted(paths)


def verify_stage(stage: Path) -> tuple[Path, str]:
    archive = stage / ZIP
    saved = stage / (APP + ".saved")
    require(saved.is_dir() and not saved.is_symlink(), "Missing saved build")
    info = plistlib.loads((saved / "Contents/Info.plist").read_bytes())
    require(info.get("CFBundleIdentifier") == "local.codexshot.app" and
            info.get("CFBundleExecutable") == "codex_shot", "Unexpected bundle")
    signing.verify_release(saved)
    require((stage / "SHA256SUMS").read_text().strip() == f"{checksum(archive)}  {ZIP}",
            "Archive does not match build")
    with zipfile.ZipFile(archive) as bundle:
        for name in ("Contents/Info.plist", "Contents/MacOS/codex_shot",
                     "Contents/_CodeSignature/CodeResources"):
            with bundle.open(f"{APP}/{name}") as stream:
                require(hashlib.file_digest(stream, "sha256").hexdigest() == checksum(saved / name),
                        f"Archive differs from the signed build at {name}")
    return archive, info["CFBundleShortVersionString"]


def package(stage: Path, out: Path) -> None:
    require(not out.exists(), "Choose a new release directory.")
    archive, version = verify_stage(stage)
    files = sources()
    out.mkdir(parents=True)
    shutil.copy2(archive, out / ZIP)
    shutil.copy2(stage / "ocr-verification.json", out)
    with zipfile.ZipFile(out / "Antigravity Launcher.zip", "x", zipfile.ZIP_DEFLATED) as bundle:
        bundle.write(LAUNCHER / "install.sh", "Antigravity Launcher/安装启动器.command")
        bundle.write(LAUNCHER / "launcher", "Antigravity Launcher/launcher")
        bundle.write(ROOT / "snow_shot/LICENSE", "Antigravity Launcher/LICENSE")
    with zipfile.ZipFile(out / "Codex Shot Source.zip", "x", zipfile.ZIP_DEFLATED) as bundle:
        for path in files:
            bundle.write(path, "Codex Shot Source/" + path.relative_to(ROOT).as_posix())
    lines = []
    for path in sorted(out.glob("*.zip")):
        with zipfile.ZipFile(path) as bundle:
            require(bundle.testzip() is None, f"Damaged archive {path.name}")
        lines.append(f"{checksum(path)}  {path.name}\n")
    (out / "SHA256SUMS").write_text("".join(lines))
    print(f"Codex Shot {version}, {len(files)} source files")
    print("".join(lines), end="")


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("stage", type=Path)
    parser.add_argument("output", type=Path)
    args = parser.parse_args()
    package(args.stage.resolve(), args.output.resolve())
