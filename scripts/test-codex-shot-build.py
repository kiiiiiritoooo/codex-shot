#!/usr/bin/env python3
# SPDX-License-Identifier: GPL-3.0-or-later
"""Focused, offline checks. Signing, Keychain and the native build are simulated."""
import os
from pathlib import Path
import plistlib
import runpy
import shutil
import subprocess
import tempfile
import unittest
from unittest.mock import patch
import zipfile

import codex_shot_signing as signing

HERE = Path(__file__).resolve().parent
PACK = runpy.run_path(str(HERE / "package-codex-shot.py"))
IDENTITY = "ABCDEF0123" * 4
APP = "Codex Shot.app"
# These functions exist only in the disposable build shell. No account, TCC,
# certificate store, real compiler, or installed application is used.
STUBS = r"""
function uname { echo 'Darwin arm64'; }
function codex_shot_fixture_python {
    if [[ "$1" == scripts/snow-shot-macos-ocr.py ]]; then return 0; fi
    [[ "$1" == -B && "$2" == *scripts/codex_shot_signing.py ]] || return 4
    case "$3" in
        identity) echo lookup >> "$TRACE"; echo "$AVAILABLE" ;;
        verify) echo "verify $4" >> "$TRACE"; if [[ "$FAIL_VERIFY" == 1 ]]; then return 3; fi ;;
        *) return 5 ;;
    esac
}
function /usr/bin/codesign { echo "sign $*" >> "$TRACE"; }
function /usr/bin/plutil { if [[ "$1" == -extract ]]; then echo local.codexshot.app; fi; }
function /usr/bin/ditto {
    echo "archive $4" >> "$TRACE"
    touch "$5"
}
function ctest { :; }
function cmake {
    if [[ "$1" == --install ]]; then
        local dir="$4/snow_shot.app/Contents/MacOS"
        mkdir -p "$dir"
        touch "$dir/snow-shot-mcp"
        printf '#!/bin/bash\necho "probe $0 $1" >> "$TRACE"\n' > "$dir/snow_shot"
        chmod +x "$dir/snow_shot"
    fi
}
"""


class BuildIdentity(unittest.TestCase):
    def setUp(self):
        tmp = tempfile.TemporaryDirectory()
        self.addCleanup(tmp.cleanup)
        self.cache = Path(tmp.name)
        self.trace = self.cache / "trace"
        self.trace.touch()
        (self.cache / "stubs").write_text(STUBS)
        root = self.cache / "src"
        (root / "scripts").mkdir(parents=True)
        self.script = root / "scripts/build-codex-shot.sh"
        shutil.copyfile(HERE / self.script.name, self.script)
        self.compiler = root / "scripts/build.sh"
        self.compiler.write_text(
            'echo "configure $*" >> "$TRACE"\n'
            'raw="build/$1/snow_shot/snow_shot.app"\n'
            'mkdir -p "$raw"\n'
            'if [[ -f "$raw/marker" ]]; then echo "restored" >> "$TRACE"; fi\n'
            'echo compiled > "$raw/marker"\n'
        )
        for name in ("src/.tools/vcpkg/vcpkg", "qt-static/lib/cmake/Qt6/Qt6Config.cmake"):
            f = self.cache / name
            f.parent.mkdir(parents=True)
            f.touch(mode=0o755)
        build = root / "build/snow-shot-macos-arm64-fast"
        build.mkdir(parents=True)
        self.raw = build / "snow_shot/snow_shot.app"
        self.cached = self.raw.with_name("snow_shot.app.saved")
        (build / "CMakeCache.txt").write_text("CODEX_SHOT_CAPTURE_FIXTURE:BOOL=OFF\n")

    def build(self, available=IDENTITY, fixture=False, reject=False, expect=0):
        env = dict(HOME=str(self.cache), PATH="/usr/bin:/bin", TRACE=str(self.trace),
                   CODEX_SHOT_CACHE=str(self.cache), LIBCLANG_PATH="/unused",
                   BASH_ENV=str(self.cache / "stubs"), Python3_EXECUTABLE="codex_shot_fixture_python",
                   AVAILABLE=available,
                   FAIL_VERIFY="1" if reject else "0")
        args = ["/bin/bash", self.script] + (["--capture-test"] if fixture else [])
        result = subprocess.run(args, env=env, text=True, capture_output=True, timeout=10)
        self.assertEqual(result.returncode, expect, result.stderr)
        self.assertFalse(self.raw.exists())
        if "configure " in self.trace.read_text():
            self.assertEqual((self.cached / "marker").read_text(), "compiled\n")
        return self.trace.read_text()

    def test_raw_bundle_is_only_restored_during_the_build(self):
        self.assertNotIn("restored", self.build(fixture=True))
        self.assertIn("restored", self.build())
        self.trace.write_text("")
        self.assertIn("restored", self.build(reject=True, expect=3))

    def test_compile_failure_also_hides_the_partial_bundle(self):
        self.compiler.write_text(self.compiler.read_text() + "exit 8\n")
        out = self.build(expect=8)
        self.assertIn("configure ", out)
        self.assertNotIn("archive ", out)

    def test_pinned_certificate_used_for_deployment_and_renamed_app(self):
        out = self.build()
        self.assertIn("-DSNOW_MACOS_CODESIGN_IDENTITY=" + IDENTITY, out)
        self.assertIn("--force --sign " + IDENTITY, out)
        self.assertIn("verify ", out)
        self.assertLess(out.index("verify "), out.index("archive "))
        self.assertIn("/Codex Shot.app\nprobe ", out)
        self.assertIn("/Codex Shot.app.saved/Contents/MacOS/codex_shot --startup-probe", out)
        self.assertFalse(list(self.cache.glob("package.*/*.app")))

    def test_missing_certificate_does_not_fall_back(self):
        for bad in ("", "AUTO", "PROJECT", "foo", "-", "A" * 39):
            self.trace.write_text("")
            self.assertEqual(self.build(bad, expect=2), "lookup\n")

    def test_capture_fixture_does_not_use_real_certificate(self):
        out = self.build(IDENTITY, fixture=True)
        self.assertIn("-DSNOW_MACOS_CODESIGN_IDENTITY=- ", out)
        for term in ("lookup", IDENTITY, "sign --", "archive "):
            self.assertNotIn(term, out)

    def test_certificate_mismatch_prevents_packaging(self):
        out = self.build(IDENTITY, reject=True, expect=3)
        self.assertNotIn("archive ", out)
        self.assertNotIn("probe ", out)
        self.assertFalse(list(self.cache.glob("package.*/*.app")))


class FixedSigner(unittest.TestCase):
    def setUp(self):
        tmp = tempfile.TemporaryDirectory()
        self.addCleanup(tmp.cleanup)
        root = Path(tmp.name)
        self.pin = root / "signing/identity.pem"
        self.installed = root / APP
        self.addCleanup(patch.stopall)
        patch.dict(os.environ, {"CODEX_SHOT_SIGNING_IDENTITY": ""}).start()
        patch.object(signing, "PIN", self.pin).start()
        patch.object(signing, "INSTALLED", self.installed).start()
        self.pairs = (f'  1) {IDENTITY} "{signing.NAME}" (CSSMERR_TP_NOT_TRUSTED)\n').encode()
        self.run = patch.object(signing, "run", return_value=self.pairs).start()
        self.issue = patch.object(signing, "issue").start()
        patch.object(signing, "fingerprint", return_value=IDENTITY).start()
        self.rule = f'identifier "{signing.BUNDLE_ID}" and certificate leaf = H"{IDENTITY}"'

    def pin_key(self):
        self.pin.parent.mkdir()
        self.pin.touch()

    def test_only_explicit_first_setup_creates_one_identity(self):
        with self.assertRaises(ValueError):
            signing.identity()
        self.issue.assert_not_called()
        login = self.installed.parent / "login.keychain-db"
        login.touch()
        self.run.side_effect = [b"", f'"{login}"'.encode(), self.pairs, self.pairs]
        self.issue.side_effect = lambda unused, keychain: self.pin.touch()
        self.assertEqual(signing.initialize(), IDENTITY)
        self.assertEqual(signing.initialize(), IDENTITY)
        self.issue.assert_called_once()
        self.assertEqual(self.issue.call_args.args[1], login)
        self.assertNotIn("-v", self.run.call_args.args)

    def test_missing_pin_or_key_cannot_replace_local_signer(self):
        with self.assertRaisesRegex(ValueError, "already has a signing key"):
            signing.initialize()
        self.pin_key()
        self.run.return_value = b""
        with self.assertRaisesRegex(ValueError, "unavailable"):
            signing.initialize()
        self.pin.unlink()
        with self.assertRaises(ValueError):
            signing.initialize()
        self.issue.assert_not_called()

    def test_existing_installation_is_protected_if_local_state_is_lost(self):
        self.installed.mkdir()
        self.run.return_value = b""
        with patch.object(signing, "designated", return_value=self.rule):
            with self.assertRaisesRegex(ValueError, "already has a signer"):
                signing.initialize()
        self.issue.assert_not_called()

    def test_environment_cannot_override_pinned_certificate(self):
        self.pin_key()
        for bad in ("AUTO", "PROJECT", "0" * 40, "-"):
            os.environ["CODEX_SHOT_SIGNING_IDENTITY"] = bad
            with self.assertRaises(ValueError):
                signing.identity()
        self.issue.assert_not_called()

    def test_explicit_external_identity_requires_a_valid_pair(self):
        os.environ["CODEX_SHOT_SIGNING_IDENTITY"] = IDENTITY.lower()
        self.run.return_value = b""
        with self.assertRaises(ValueError):
            signing.identity()
        self.assertIn("-v", self.run.call_args.args)
        self.run.return_value = f'  1) {IDENTITY} "Developer ID"'.encode()
        self.assertEqual(signing.identity(), IDENTITY)
        self.issue.assert_not_called()

    def test_two_way_verification_and_rejection_of_unstable_requirements(self):
        self.pin_key()
        self.installed.mkdir()
        candidate = self.installed.parent / "next.app.saved"
        with patch.object(signing, "designated", return_value=self.rule):
            signing.verify_release(candidate)
        self.assertEqual(self.run.call_args_list[-2].args[-1], candidate)
        self.assertEqual(self.run.call_args_list[-1].args[-1], self.installed)
        for bad in ('cdhash H"' + "0" * 40 + '"', 'identifier "local.codexshot.app"',
                    self.rule + ' and info[CFBundleVersion] = "2.0.0"'):
            with patch.object(signing, "designated", return_value=bad):
                with self.assertRaises(ValueError):
                    signing.verify(candidate, IDENTITY)

    def test_only_initial_ad_hoc_predecessor_can_skip_mutual_check(self):
        self.pin_key()
        self.installed.mkdir()
        candidate = self.installed.parent / "next.app.saved"
        adhoc = 'cdhash H"' + ("a" * 40) + '"'
        with patch.object(signing, "designated", return_value=adhoc), \
                patch.object(signing, "verify") as verify, patch("sys.stderr"):
            signing.verify_release(candidate)
            verify.assert_called_once_with(candidate, IDENTITY, None)
            signing.verify_release(candidate, self.installed)
            verify.assert_called_with(candidate, IDENTITY, self.installed)

    def test_changed_previous_requirement_must_match_new_build(self):
        self.pin_key()
        old = self.rule + ' and info[CFBundleVersion] = "2.0.0"'
        candidate = self.installed.parent / "next.app.saved"
        self.run.side_effect = [b"", ValueError("incompatible release")]
        with patch.object(signing, "designated", side_effect=[self.rule, old]):
            with self.assertRaisesRegex(ValueError, "incompatible release"):
                signing.verify(candidate, IDENTITY, self.installed)
        self.assertEqual(self.run.call_args.args[-2:], ("-R=" + old, candidate))


class SavedBundle(unittest.TestCase):
    def test_zip_contains_normal_app_and_matches_saved_build(self):
        with tempfile.TemporaryDirectory() as tmp, patch.object(signing, "verify_release") as verify:
            stage = Path(tmp)
            saved = stage / (APP + ".saved")
            info = dict(CFBundleExecutable="codex_shot", CFBundleIdentifier="local.codexshot.app",
                        CFBundleShortVersionString="2.0.0")
            files = {"Contents/Info.plist": plistlib.dumps(info),
                     "Contents/MacOS/codex_shot": b"binary",
                     "Contents/_CodeSignature/CodeResources": b"manifest"}
            archive = stage / "Codex Shot.zip"
            with zipfile.ZipFile(archive, "x") as bundle:
                for name, data in files.items():
                    (saved / name).parent.mkdir(parents=True, exist_ok=True)
                    (saved / name).write_bytes(data)
                    bundle.writestr(APP + "/" + name, data)
            (stage / "SHA256SUMS").write_text(PACK["checksum"](archive) + "  Codex Shot.zip\n")
            self.assertEqual(PACK["verify_stage"](stage), (archive, "2.0.0"))
            verify.assert_called_once_with(saved)
            (saved / "Contents/MacOS/codex_shot").write_bytes(b"another build")
            with self.assertRaisesRegex(SystemExit, "Archive differs"):
                PACK["verify_stage"](stage)


if __name__ == "__main__":
    unittest.main()
