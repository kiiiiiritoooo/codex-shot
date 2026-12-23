#!/usr/bin/env python3
# SPDX-License-Identifier: GPL-3.0-or-later
"""Local Codex Shot identity. Only 'initialize' can create a key. Never change trust or TCC."""
from __future__ import annotations

import argparse
import os
from pathlib import Path
import re
import secrets
import shlex
import subprocess
import sys
import tempfile

SECURITY = "/usr/bin/security"
OPENSSL = "/usr/bin/openssl"
CODESIGN = "/usr/bin/codesign"
NAME = "Codex Shot Local Signing"
BUNDLE_ID = "local.codexshot.app"
PIN = Path.home() / "Library/Application Support/CodexShot/Signing/identity.pem"
INSTALLED = Path.home() / "Applications/Codex Shot.app"


def run(*args, data=None, cwd=None, fds=()):
    # The two operations that handle secrets use pipes. Never echo command output
    # or stdin on failure, even if a system tool returns its input in an error.
    result = subprocess.run(args, input=data, cwd=cwd, pass_fds=fds, capture_output=True,
                            timeout=60)
    if result.returncode:
        raise ValueError(f"{Path(args[0]).name} {args[1]} failed ({result.returncode})")
    return result.stdout


def fingerprint(cert: Path) -> str:
    run(OPENSSL, "x509", "-in", cert, "-checkend", "0", "-noout")
    value = run(OPENSSL, "x509", "-in", cert, "-noout", "-fingerprint", "-sha1")
    # macOS codesign selects a certificate by this identifier, not by name.
    value = value.decode().split("=")[-1].strip().replace(":", "").upper()
    if not re.fullmatch("[0-9A-F]{40}", value):
        raise ValueError("Invalid Codex Shot certificate fingerprint")
    return value


def identity() -> str:
    requested = os.environ.get("CODEX_SHOT_SIGNING_IDENTITY", "").upper()
    if requested and not re.fullmatch("[0-9A-F]{40}", requested):
        raise ValueError("Expected a 40-digit hexadecimal certificate fingerprint")
    if PIN.is_symlink() or PIN.parent.is_symlink():
        raise ValueError("Unexpected link in the local signing configuration")
    if PIN.is_file():
        pinned = fingerprint(PIN)
        if requested and requested != pinned:
            raise ValueError("The selected signer differs from the pinned Codex Shot certificate")
        # A locally pinned, self-signed leaf is deliberately not a trusted root.
        # -v hides it, so match this one exact fingerprint among all key pairs.
        requested = pinned
        args = []
    elif requested and not PIN.parent.exists():
        args = ["-v"]
    else:
        raise ValueError("Missing local signing certificate. Restore it or run initialize once "
                         "on a new signing Mac. No ad-hoc release was built.")
    listing = run(SECURITY, "find-identity", *args, "-p", "codesigning").decode()
    if not re.search(rf"(?mi)^\s*\d+\)\s+{requested}\s+", listing):
        raise ValueError("The matching signing key is unavailable in Keychain. "
                         "Restore the original identity before publishing.")
    return requested


def issue(directory: Path, keychain: Path) -> None:
    """Import one non-exportable code-signing key. Only the public leaf is pinned."""
    if any(c in str(keychain) for c in '\r\n"\\'):
        raise ValueError("Unexpected login keychain path")
    cert = directory / "identity.pem"
    private = run(OPENSSL, "req", "-batch", "-x509", "-newkey", "rsa:3072",
                  "-nodes", "-sha256", "-days", "7305", "-subj", f"/CN={NAME}",
                  "-addext", "basicConstraints=critical,CA:FALSE",
                  "-addext", "keyUsage=critical,digitalSignature",
                  "-addext", "extendedKeyUsage=critical,codeSigning",
                  "-addext", "subjectKeyIdentifier=hash",
                  "-keyout", "/dev/stdout", "-out", cert, cwd=directory)
    public = cert.read_bytes()
    if b"PRIVATE KEY" not in private or b"PRIVATE KEY" in public:
        raise ValueError("Unexpected key generation output")
    fingerprint(cert)
    password = secrets.token_hex(32)
    reader, writer = os.pipe()
    try:
        with os.fdopen(writer, "wb") as output:
            output.write((password + "\n").encode())
        run(OPENSSL, "pkcs12", "-export", "-name", NAME, "-inkey", "/dev/stdin",
            "-in", cert, "-passout", f"fd:{reader}", "-out", "identity.p12",
            cwd=directory, data=private, fds=(reader,))
    finally:
        del private
        os.close(reader)
    # Publish the pin before importing. If import is interrupted, the next build
    # fails closed instead of quietly generating a different identity.
    with PIN.open("xb") as output:
        output.write(public)
    command = (f'import identity.p12 -f pkcs12 -k "{keychain}" -x '
               f'-T {CODESIGN} -P {password}\n')
    run(SECURITY, "-i", data=command.encode(), cwd=directory)


def initialize() -> str:
    if PIN.parent.exists() or PIN.parent.is_symlink() or os.getenv("CODEX_SHOT_SIGNING_IDENTITY"):
        return identity()
    found = run(SECURITY, "find-identity", "-p", "codesigning").decode()
    if f'"{NAME}"' in found:
        raise ValueError("Codex Shot already has a signing key. Restore its original public pin.")
    if INSTALLED.exists() and "cdhash" not in designated(INSTALLED):
        raise ValueError("This installation already has a signer. Restore its public pin.")
    paths = shlex.split(run(SECURITY, "login-keychain").decode())
    if len(paths) != 1 or not Path(paths[0]).is_file():
        raise ValueError("The login keychain is unavailable")
    # Exclusive creation also serializes competing first-time setup attempts.
    PIN.parent.mkdir(mode=0o700, parents=True, exist_ok=False)
    with tempfile.TemporaryDirectory(prefix="codex-shot-sign-") as work:
        issue(Path(work), Path(paths[0]))
    return identity()


def designated(app: Path) -> str:
    result = subprocess.run([CODESIGN, "-d", "-r-", app], text=True, capture_output=True,
                            check=True, timeout=30)
    match = re.search(r"(?m)^(?:# )?designated => (.+)$", result.stdout + result.stderr)
    if not match:
        raise ValueError("Missing designated requirement")
    return match[1]


def verify(app: Path, signer: str, previous: Path | None = None) -> None:
    if not re.fullmatch("[0-9A-F]{40}", signer):
        raise ValueError("Invalid signer")
    requirement = f'identifier "{BUNDLE_ID}" and certificate leaf = H"{signer}"'
    run(CODESIGN, "--verify", "--deep", "--strict", "-R=" + requirement, app)
    current = designated(app)
    if "cdhash" in current.lower():
        raise ValueError("Build-specific signatures cannot be published")
    if PIN.is_file() and current.lower() != requirement.lower():
        raise ValueError("Unexpected designated requirement on the locally signed app")
    if previous is not None:
        old = designated(previous)
        if "cdhash" in old.lower():
            raise ValueError("Previous app has a build-specific identity")
        run(CODESIGN, "--verify", "--strict", "-R=" + old, app)
        run(CODESIGN, "--verify", "--strict", "-R=" + current, previous)


def verify_release(app: Path, previous: Path | None = None) -> None:
    # The initial transition from the pre-certificate build necessarily changes
    # the identity. For every later update check the actual requirements both ways.
    if previous is None and INSTALLED.exists():
        if re.fullmatch(r'cdhash H"[A-Fa-f0-9]{40}"', designated(INSTALLED)):
            print("First migration from ad-hoc signing may require fresh permission grants.",
                  file=sys.stderr)
        else:
            previous = INSTALLED
    verify(app, identity(), previous)


def main() -> None:
    parser = argparse.ArgumentParser(description=__doc__)
    commands = parser.add_subparsers(dest="operation", required=True)
    commands.add_parser("initialize", help="Set up the local certificate once in login Keychain")
    commands.add_parser("identity", help="Find the existing signing identity")
    check = commands.add_parser("verify", help="Check a signed build and optional predecessor")
    check.add_argument("app", type=Path)
    check.add_argument("--previous", type=Path)
    args = parser.parse_args()
    if args.operation == "initialize":
        os.umask(0o077)
        print(initialize())
    elif args.operation == "identity":
        print(identity())
    else:
        verify_release(args.app, args.previous)
        print("Codex Shot signing requirements verified")


if __name__ == "__main__":
    try:
        main()
    except (OSError, ValueError, subprocess.SubprocessError) as error:
        sys.exit(f"Codex Shot signing: {error}")
