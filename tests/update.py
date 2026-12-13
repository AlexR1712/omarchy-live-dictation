"""Exercise the installed helper with real OpenSSH signatures and fake desktop/network tools."""
import json
import os
from pathlib import Path
import runpy
import shutil
import subprocess
import tempfile
import unittest
from unittest.mock import patch
import zipfile

ROOT = Path(__file__).resolve().parents[1]
HELPER = ROOT / "share/live-dictation-update"


class Update(unittest.TestCase):
    def setUp(self):
        temp = tempfile.TemporaryDirectory()
        self.addCleanup(temp.cleanup)
        home = self.home = Path(temp.name)
        self.env = dict(HOME=str(home), XDG_RUNTIME_DIR=str(home / "run"),
                        PATH=f"{home}/bin:/usr/bin:/bin")
        with patch.dict(os.environ, self.env, clear=True):
            self.u = runpy.run_path(str(HELPER))
        self.app = self.u["APP"]
        self.state = self.u["STATE"]
        self.auto = self.u["AUTO"]
        self.plugin = self.u["PLUGIN"]
        for folder in (home / "bin", home / "run/live-dictation", self.state,
                       self.plugin / "i18n", self.auto.parent):
            folder.mkdir(parents=True, exist_ok=True)
        self.stub("curl", """while [ "$1" != "-o" ]; do shift; done
if [ -f "$HOME/private" ]; then printf 404; exit; fi
cp "$HOME/$(basename "$2")" "$2"
printf 200""")
        self.stub("gh", """case "$*" in
  *releases/assets/1) cat "$HOME/$ASSET" ;;
  *releases/assets/2) cat "$HOME/$ASSET.sig" ;;
  *releases?per_page=100) cat "$HOME/releases.json" ;;
  *) exit 1 ;;
esac""")
        self.stub("notify-send", 'echo "$*" >> "$HOME/notifications"')
        self.stub("systemctl", 'echo "$*" >> "$HOME/systemctl"')
        self.stub("omarchy-shell", 'test "$2" = ping')
        self.stub("omarchy", """if [ "$1" = restart ] && [ -f "$HOME/fail" ]; then
  rm "$HOME/fail"; exit 1
fi""")
        subprocess.run(["ssh-keygen", "-q", "-t", "ed25519", "-N", "", "-f", home / "key"], check=True)
        signers = "live-dictation " + (home / "key.pub").read_text()
        self.files = self.u["layout"]()
        for dest in self.files.values():
            dest.parent.mkdir(parents=True, exist_ok=True)
            dest.write_text("original")
        (self.state / "release-signers").write_text(signers)
        (self.state / "installed").write_text("v3")
        shutil.copyfile(ROOT / "models.sha256", self.state / "models.sha256")
        (self.state / "language").write_text("es")
        (self.plugin / "Service.qml").write_text("original")
        (home / "status").write_text('{"state":"idle"}')
        self.binary = '#!/bin/sh\nif [ "$1" = status ]; then cat "$HOME/status"; else echo live-dictation 0.1.0; fi\n'
        self.app.write_text(self.binary.replace("0.1.0", "0.0.9"))
        self.app.chmod(0o755)
        self.asset = home / self.u["asset_name"]("v0.1.0")
        self.env["ASSET"] = self.asset.name
        self.package()

    def package(self, extra=None):
        with zipfile.ZipFile(self.asset, "w") as archive:
            for name, dest in self.files.items():
                if name == "live-dictation":
                    archive.writestr(name, self.binary)
                elif name == "share/release-signers":
                    archive.write(dest, name)
                else:
                    archive.write(ROOT / name, name)
            archive.write(ROOT / "models.sha256", "models.sha256")
            archive.writestr("plugin/manifest.json", json.dumps({"id": self.u["ID"], "version": "0.1.0"}))
            archive.writestr("plugin/Service.qml", "updated")
            if extra:
                archive.writestr(extra, "unexpected")
        self.sig = Path(str(self.asset) + ".sig")
        self.sig.unlink(missing_ok=True)
        subprocess.run(["ssh-keygen", "-q", "-Y", "sign", "-f", self.home / "key",
                        "-n", self.asset.name, self.asset], check=True)
        assets = [dict(name=p.name, size=p.stat().st_size, id=i)
                  for i, p in enumerate([self.asset, self.sig], 1)]
        releases = [dict(tag_name=tag, assets=assets, draft=draft, prerelease=pre)
                    for tag, draft, pre in [("v1.0.0", True, False), ("v2.0.0", False, True),
                                            ("junk", False, False), ("v0.1.0", False, False)]]
        (self.home / "releases.json").write_text(json.dumps(releases))

    def stub(self, tool, body):
        script = self.home / "bin" / tool
        script.write_text("#!/bin/sh\nset -eu\n" + body + "\n")
        script.chmod(0o755)

    def cli(self, *args, fails=False):
        result = subprocess.run([HELPER, *args], env=self.env, cwd=self.home,
                                capture_output=True, text=True, timeout=15)
        self.assertEqual(result.returncode, int(fails), result)
        return result.stdout + result.stderr

    def test_default_notification_and_private_auto_update(self):
        (self.home / "private").touch()
        self.assertIn("v0.1.0 available", self.cli("--check"))
        self.assertFalse((self.home / "notifications").exists())
        self.cli("--scheduled")
        self.cli("--scheduled")
        self.assertEqual(len((self.home / "notifications").read_text().splitlines()), 1)
        self.assertFalse((self.home / "systemctl").exists())
        self.cli("--auto", "on")
        self.cli("--scheduled")
        self.assertEqual(self.app.read_text(), self.binary)
        self.assertEqual((self.plugin / "Service.qml").read_text(), "updated")
        self.assertEqual((self.state / "language").read_text(), "es")
        self.assertIn("No newer", self.cli())
        self.cli("--auto", "off")
        self.assertFalse(self.auto.exists())

    def test_skip_incomplete_or_incompatible_releases(self):
        path = self.home / "releases.json"
        releases = json.loads(path.read_text())
        # Higher stable tags with no assets, a missing signature or a different CPU.
        for i, names in enumerate([[], [self.u["asset_name"]("v1.0.1")],
                                   ["live-dictation-v1.0.2-linux-other.zip",
                                    "live-dictation-v1.0.2-linux-other.zip.sig"]]):
            releases.append(dict(tag_name=f"v1.0.{i}", draft=False, prerelease=False,
                                 assets=[dict(name=name) for name in names]))
        path.write_text(json.dumps(releases))
        self.assertIn("v0.1.0 available", self.cli("--check"))
        path.write_text(json.dumps(releases[-3:]))
        self.assertIn("No newer", self.cli("--check"))

    def test_active_and_pending_sessions(self):
        self.cli("--auto", "on")
        for state in ("starting", "listening", "finalizing", "completed", "error"):
            (self.home / "status").write_text(json.dumps(dict(state=state)))
            self.assertIn("deferred", self.cli("--scheduled"))
        self.assertFalse((self.home / "systemctl").exists())

    def test_tampering(self):
        with self.asset.open("ab") as f:
            f.write(b"unexpected")
        self.assertIn("Update failed", self.cli(fails=True))
        self.assertFalse((self.home / "systemctl").exists())

    def test_unexpected_path(self):
        self.package("../outside")
        self.assertIn("Unexpected file", self.cli(fails=True))
        self.assertFalse((self.state / "outside").exists())

    def test_rollback_and_retry(self):
        original = {p: p.read_bytes() for p in self.files.values()}
        (self.home / "fail").touch()
        self.assertIn("Restored", self.cli(fails=True))
        for path, content in original.items():
            self.assertEqual(path.read_bytes(), content)
        self.assertEqual((self.plugin / "Service.qml").read_text(), "original")
        self.assertFalse((self.plugin / "manifest.json").exists())
        self.assertIn("Installed", self.cli())


if __name__ == "__main__":
    unittest.main()
