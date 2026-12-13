"""Drive the real binary with isolated state, a fake recorder and delivery spies."""

import json
import os
from pathlib import Path
import socket
import stat
import subprocess
import tempfile
import time
import unittest

BIN = Path(__file__).resolve().parents[1] / "target/release/live-dictation"
FIXTURES = os.environ.get("SAMPLES")


class Service(unittest.TestCase):
    def setUp(self):
        work = tempfile.TemporaryDirectory()
        self.addCleanup(work.cleanup)
        self.root = Path(work.name)
        self.sock = self.root / "live-dictation/control.sock"
        self.env = dict(os.environ, XDG_RUNTIME_DIR=work.name, XDG_STATE_HOME=work.name,
                        PATH=f"{work.name}:{os.environ['PATH']}")
        self.env.pop("WAYLAND_DISPLAY", None)
        self.stub("hyprctl", """if [ "$1" = activewindow ]; then
            cat focus
        elif [ "$1 $2" = 'dispatch o.universal_paste' ]; then
            echo pasted >> deliveries
            echo ok
        else exit 1; fi""")
        self.stub("wl-copy", "test $# = 0; cat > clipboard; test ! -f fail")
        self.stub("pw-record", """echo $$ > pid
        if [ -e bad ]; then exit 1; fi
        if [ -e pcm ]; then cat pcm; fi
        dd if=/dev/zero bs=1280 count=2 2>/dev/null
        touch sent
        exec sleep 25""")
        self.focus(1)

    def focus(self, pid):
        (self.root / "focus").write_text(json.dumps(dict(pid=pid, address="0x123")))

    def stub(self, name, script):
        path = self.root / name
        path.write_text("#!/bin/sh\nset -eu\n" + script + "\n")
        path.chmod(0o700)

    def launch(self):
        self.proc = subprocess.Popen([BIN, "serve"], cwd=self.root, env=self.env,
                                     stdout=subprocess.PIPE, stderr=subprocess.PIPE)
        self.addCleanup(self.shutdown)
        self.wait(self.sock.exists)

    def shutdown(self):
        self.proc.terminate()
        out, err = self.proc.communicate(timeout=10)
        self.assertEqual((self.proc.returncode, out, err), (0, b"", b""))
        self.assertFalse(self.sock.exists())

    def cli(self, *args, ok=True):
        result = subprocess.run([BIN, *map(str, args)], env=self.env, cwd=self.root,
                                capture_output=True, text=True, timeout=30)
        self.assertEqual(result.returncode, 0 if ok else 1, result)
        return result.stdout if ok else result.stderr

    def status(self):
        return json.loads(self.cli("status"))

    def wait(self, check):
        deadline = time.monotonic() + 10
        while time.monotonic() < deadline:
            value = check()
            if value:
                return value
            time.sleep(.02)
        self.fail(f"Timed out waiting for {check}")

    def until(self, state):
        return self.wait(lambda: s if (s := self.status())["state"] == state else None)

    def test_private_service_and_failure_recovery(self):
        self.env["LIVE_DICTATION_MODELS"] = str(self.root)
        self.launch()
        self.assertEqual(stat.S_IMODE(self.sock.stat().st_mode), 0o600)
        self.assertEqual(stat.S_IMODE(self.sock.parent.stat().st_mode), 0o700)
        self.assertIn("already running", self.cli("serve", ok=False))
        with socket.socket(socket.AF_UNIX) as peer:
            peer.connect(str(self.sock))
            peer.sendall(b"{")
            self.assertEqual(self.status()["state"], "idle")
        self.cli("toggle")
        failed = self.until("error")
        self.assertIn("vad.bin", failed["error"])
        self.assertFalse((self.root / "pid").exists())
        self.cli("paste", ok=False)
        self.cli("dismiss")
        (self.root / "vad.bin").write_bytes(b"corrupt")
        self.cli("start")
        self.assertIn("checksum", self.until("error")["error"])
        self.cli("stop")
        self.cli("cancel")
        self.assertEqual(self.status()["state"], "idle")

    @unittest.skipUnless(FIXTURES, "set SAMPLES to the scripts/samples output")
    def test_languages_and_silence(self):
        for code in ("es", "en", "it", "pt"):
            with self.subTest(language=code):
                output = self.cli("transcribe", Path(FIXTURES).resolve() / f"{code}.wav", "--json")
                frames = list(map(json.loads, output.splitlines()))
                self.assertGreater(len(frames), 1)
                self.assertEqual(sum(f["final"] for f in frames), 1)
                final = frames[-1]
                self.assertTrue(final["confirmed"] and final["final"] and final["text"])
                self.assertEqual(final["language"], code)
        subprocess.run(["ffmpeg", "-loglevel", "error", "-f", "lavfi", "-i",
                        "anullsrc=r=16000:cl=mono", "-t", "2", self.root / "empty.wav"], check=True)
        self.assertIn("No speech", self.cli("transcribe", "empty.wav", ok=False))

    @unittest.skipUnless(FIXTURES, "set SAMPLES to the scripts/samples output")
    def test_session(self):
        self.launch()
        (self.root / "bad").touch()
        self.cli("start")
        self.assertIn("Microphone", self.until("error")["error"])
        (self.root / "bad").unlink()
        self.cli("start", "--language", "it")
        before = self.until("listening")
        self.assertTrue(before["confirmed"] and before["language"] == "it")
        self.cli("start", ok=False)
        self.cli("copy", ok=False)
        self.cli("dismiss", ok=False)
        self.cli("cancel")
        pid = (self.root / "pid").read_text().strip()
        self.wait(lambda: not Path(f"/proc/{pid}").exists())
        pcm = subprocess.check_output(["ffmpeg", "-loglevel", "error", "-i",
                                      Path(FIXTURES) / "en.wav", "-f", "s16le", "-"])
        (self.root / "pcm").write_bytes(pcm)
        for delivery in ("cancel", "paste", "copy"):
            (self.root / "sent").unlink(missing_ok=True)
            self.cli("toggle")
            self.cli("cancel", "--session", before["session"], ok=False)
            self.wait((self.root / "sent").exists)
            with socket.socket(socket.AF_UNIX) as watch:
                watch.settimeout(10)
                watch.connect(str(self.sock))
                watch.sendall(b'{"action":"watch"}\n')
                with watch.makefile() as stream:
                    current = json.loads(stream.readline())
                    self.assertEqual(current["state"], "listening")
                    self.cli("toggle")
                    if delivery == "cancel":
                        self.cli("cancel")
                        self.until("idle")
                        self.cli("paste", ok=False)
                        self.assertFalse((self.root / "clipboard").exists())
                        continue
                    frames = [current]
                    while frames[-1]["state"] != "completed":
                        frame = json.loads(stream.readline())
                        self.assertGreater(frame["seq"], frames[-1]["seq"])
                        self.assertEqual(frame["session"], current["session"])
                        if frame["state"] != "listening":
                            self.assertEqual(frame["level"], 0)
                        frames.append(frame)
            self.assertIn("finalizing", [f["state"] for f in frames])
            final = frames[-1]
            self.assertEqual(final["language"], "en")
            self.assertTrue(final["confirmed"] and final["final"] and final["can_paste"])
            self.assertEqual(final["text"].lower().count("satellite"), 1)
            if delivery == "paste":
                self.focus(2)
                self.assertIn("Focus changed", self.cli("paste", ok=False))
                self.assertFalse((self.root / "clipboard").exists())
                self.focus(1)
                (self.root / "fail").touch()
                self.cli("paste", ok=False)
                (self.root / "fail").unlink()
                self.assertFalse((self.root / "deliveries").exists())
            self.cli(delivery, "--session", current["session"])
            self.cli("paste", ok=False)
            self.assertEqual((self.root / "clipboard").read_text(), final["text"])
            self.assertEqual((self.root / "deliveries").read_text(), "pasted\n")
            self.assertEqual(self.status()["text"], "")
            self.assertEqual((self.root / "live-dictation/language").read_text(), "en")


if __name__ == "__main__":
    unittest.main(verbosity=2)
