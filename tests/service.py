"""Drive the real binary with isolated state, a fake recorder and delivery spies."""

import fcntl
import json
import os
from pathlib import Path
import socket
import stat
import subprocess
import tempfile
from textwrap import dedent
import time
import unittest

BIN = Path(__file__).resolve().parents[1] / "target/release/live-dictation"
FIXTURES = os.environ.get("SAMPLES")


class License(unittest.TestCase):
    def test_offline_notices(self):
        root = BIN.parents[2]
        with tempfile.TemporaryDirectory() as tmp:
            output = subprocess.check_output([BIN, "license"], cwd=tmp, env={"HOME": tmp}, timeout=5)
        self.assertIn(b"GPL-3.0-or-later", output)
        self.assertIn((root / "LICENSE").read_bytes(), output)
        self.assertIn((root / "THIRD-PARTY-NOTICES.txt").read_bytes(), output)


class Service(unittest.TestCase):
    def setUp(self):
        work = tempfile.TemporaryDirectory()
        self.addCleanup(work.cleanup)
        self.root = Path(work.name)
        self.sock = self.root / "live-dictation/control.sock"
        self.env = dict(os.environ, XDG_RUNTIME_DIR=work.name, XDG_STATE_HOME=work.name,
                        XDG_CONFIG_HOME=str(self.root / "config"),
                        PATH=f"{work.name}:{os.environ['PATH']}")
        self.env.pop("WAYLAND_DISPLAY", None)
        self.config = self.root / "config/live-dictation"
        self.config.mkdir(parents=True)
        self.permission = self.config / "microphone-allowed"
        self.permission.touch()
        self.stub("hyprctl", """if [ "$1" = activewindow ]; then
            cat focus
        elif [ "$1 $2" = 'dispatch o.universal_paste' ]; then
            echo pasted >> deliveries
            echo ok
        else exit 1; fi""")
        self.stub("omarchy-shell", """if [ "$1 $2" = 'alexr1712.live-dictation observing' ]; then
            if [ -f hidden ]; then echo false
            elif [ "$3" = ready ]; then echo true
            else echo "$3" > observed; echo true; fi
            exit 0
        fi
        test "$*" = 'lock isLocked'
        if [ -f broken ]; then exit 1; fi
        if [ -f locked ]; then echo true; else echo false; fi""")
        self.stub("busctl", """if [ -f sleep ]; then echo b true; else echo b false; fi""")
        self.stub("wl-copy", """test "$1" = --sensitive
        test ! -e "/proc/$(cat pid)"
        echo "$*" > flags
        cat > clipboard
        test ! -f fail""")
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
        self.addCleanup(self.shutdown, self.proc)
        self.wait(self.sock.exists)

    def shutdown(self, proc=None):
        if proc and proc != self.proc:
            return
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
        return json.loads(self.cli("status", "--include-text"))

    def wait(self, check, timeout=10):
        deadline = time.monotonic() + timeout
        while time.monotonic() < deadline:
            value = check()
            if value:
                return value
            time.sleep(.02)
        self.fail(f"Timed out waiting for {check}")

    def until(self, state):
        return self.wait(lambda: s if (s := self.status())["state"] == state else None)

    def long_recording(self):
        # All English speech comes after the former two-minute cutoff.
        wav = self.root / "long.wav"
        subprocess.run(["ffmpeg", "-loglevel", "error",
                        "-i", Path(FIXTURES) / "es.wav", "-i", Path(FIXTURES) / "en.wav",
                        "-filter_complex", "[0:a]apad=pad_dur=120[a];[a][1:a]concat=n=2:v=0:a=1",
                        wav], check=True)
        return wav

    def assert_long_transcript(self, text):
        text = text.lower()
        self.assertEqual(text.count("aristarco"), 1)
        self.assertEqual(text.count("satellite"), 1)
        self.assertLess(text.index("aristarco"), text.index("satellite"))
        self.assertIn("milenios", text)
        self.assertIn("sistema solar", text)
        self.assertIn("when you call someone", text)

    @unittest.skipUnless(FIXTURES, "set SAMPLES to the scripts/samples output")
    def test_long_file(self):
        output = self.cli("transcribe", self.long_recording(), "--json")
        frames = list(map(json.loads, output.splitlines()))
        self.assertEqual(sum(frame["final"] for frame in frames), 1)
        self.assertTrue(frames[-1]["final"])
        self.assertEqual(frames[-1]["language"], "en")
        self.assert_long_transcript(frames[-1]["text"])

    @unittest.skipUnless(FIXTURES, "set SAMPLES to the scripts/samples output")
    def test_phrase_crossing_window(self):
        # In manual mode, the 30 s window ends mid-sentence. Its replayed
        # tail must join the frozen prefix without repeating or losing words.
        wav = self.root / "edge.wav"
        subprocess.run(["ffmpeg", "-loglevel", "error", "-i", Path(FIXTURES) / "en.wav",
                        "-af", "adelay=26000", wav], check=True)
        text = self.cli("transcribe", wav, "--language", "en").lower()
        self.assertIn("when you call someone who is thousands of miles away", text)
        self.assertEqual(text.count("someone"), 1)
        self.assertEqual(text.count("satellite"), 1)

    @unittest.skipUnless(FIXTURES, "set SAMPLES to the scripts/samples output")
    def test_long_recording_pastes_only_on_stop(self):
        self.long_recording()
        # Feed 400 ms chunks at 1x for speech and 4x for silence to avoid
        # flooding the bounded live queue. Keep stdout open until stopped.
        self.stub("pw-record", dedent("""\
            echo $$ > pid
            exec python3 - <<'PY'
            import pathlib, sys, time, wave
            with wave.open('long.wav') as wav:
                while pcm := wav.readframes(6400):
                    sys.stdout.buffer.write(pcm)
                    sys.stdout.buffer.flush()
                    time.sleep(.4 if any(pcm) else .1)
            pathlib.Path('sent').touch()
            time.sleep(25)
            PY"""))
        self.launch()
        self.cli("start", "--auto-paste")
        session = self.until("listening")["session"]
        sent = self.root / "sent"
        pid = (self.root / "pid").read_text().strip()
        self.wait(lambda: sent.exists() or not Path(f"/proc/{pid}").exists(), timeout=90)
        current = self.status()
        self.assertEqual(current["state"], "listening", current)
        self.assertTrue(sent.exists())
        self.assertEqual(current["session"], session)
        self.assertFalse((self.root / "clipboard").exists())
        self.assertFalse((self.root / "deliveries").exists())
        self.cli("stop", "--session", session)
        self.until("idle")
        self.assertEqual((self.root / "deliveries").read_text(), "pasted\n")
        self.assert_long_transcript((self.root / "clipboard").read_text())

    @unittest.skipUnless(FIXTURES, "run in the fixture stage with installed models")
    def test_lock_sleep_and_hidden_overlay_cancel(self):
        self.stub("pw-record", """echo $$ > pid
        exec python3 -u -c 'import sys, time
while True:
    sys.stdout.buffer.write(bytes(1280))
    time.sleep(.04)'""")
        self.launch()
        for flag in ("locked", "sleep", "broken", "hidden"):
            with self.subTest(flag=flag):
                marker = self.root / flag
                pidfile = self.root / "pid"
                pidfile.unlink(missing_ok=True)
                marker.touch()
                self.cli("start", ok=False)
                self.assertFalse(pidfile.exists())
                marker.unlink()
                self.cli("start", "--auto-paste")
                session = self.until("listening")["session"]
                pid = int(pidfile.read_text())
                observed = self.root / "observed"
                self.wait(lambda: observed.exists() and observed.read_text().strip() == str(session))
                marker.touch()
                self.assertEqual(self.until("idle")["text"], "")
                self.wait(lambda: not Path(f"/proc/{pid}").exists())
                marker.unlink()
                self.assertFalse((self.root / "clipboard").exists())
                self.assertFalse((self.root / "deliveries").exists())

    def test_hidden_consent_cannot_grant_access(self):
        self.permission.unlink()
        self.launch()
        self.cli("start")
        session = self.until("consent")["session"]
        (self.root / "hidden").touch()
        self.cli("confirm", "--session", session, ok=False)
        self.until("idle")
        self.assertFalse(self.permission.exists())
        self.assertFalse((self.root / "pid").exists())

    def private_mode(self):
        self.permission.unlink()
        (self.config / "private").touch()

    @unittest.skipUnless(FIXTURES, "run in the fixture stage with installed models")
    def test_one_time_permission(self):
        self.permission.unlink()
        self.launch()
        self.cli("toggle", "--auto-paste")
        pending = self.until("consent")
        self.assertTrue(pending["auto_paste"])
        self.assertFalse((self.root / "pid").exists())
        self.cli("confirm", "--session", pending["session"])
        self.until("listening")
        self.assertEqual(stat.S_IMODE(self.permission.stat().st_mode), 0o600)
        self.cli("cancel")
        self.shutdown()
        self.launch()
        self.cli("start")
        self.until("listening")
        self.cli("revoke")
        self.until("idle")
        self.assertFalse(self.permission.exists())
        self.cli("start")
        self.until("consent")
        self.cli("cancel")
        self.assertFalse(self.permission.exists())

    @unittest.skipUnless(FIXTURES, "run in the fixture stage with installed models")
    def test_sensitive_app_review(self):
        (self.config / "review-apps").write_text("# Only these apps\nEditor\n")
        self.launch()
        for name, expected in [("editor", False), ("", False), ("Other", True)]:
            (self.root / "focus").write_text(json.dumps({"address": "0x123", "pid": 1, "class": name}))
            self.cli("start", "--auto-paste")
            self.assertEqual(self.until("listening")["auto_paste"], expected)
            self.cli("cancel")

    def test_consent_lifecycle(self):
        self.private_mode()
        self.launch()
        for action in ("stop", "toggle", "dismiss", "cancel"):
            self.cli("start", "--auto-paste")
            pending = self.until("consent")
            self.assertFalse(pending["auto_paste"])
            self.cli("confirm", ok=False)
            self.cli("confirm", "--session", pending["session"] - 1, ok=False)
            self.cli(action)
            self.until("idle")
            self.cli("confirm", "--session", pending["session"], ok=False)
        self.cli("toggle")
        self.until("consent")
        (self.root / "locked").touch()
        self.until("idle")
        self.assertFalse((self.root / "pid").exists())

    @unittest.skipUnless(FIXTURES, "set SAMPLES to the scripts/samples output")
    def test_private_delivery_and_redaction(self):
        self.private_mode()
        self.launch()
        pcm = subprocess.check_output(["ffmpeg", "-loglevel", "error", "-i",
                                      Path(FIXTURES) / "en.wav", "-f", "s16le", "-"])
        (self.root / "pcm").write_bytes(pcm)
        self.cli("toggle", "--auto-paste")
        session = self.until("consent")["session"]
        self.assertFalse((self.root / "pid").exists())
        self.cli("confirm", "--session", session)
        self.wait((self.root / "sent").exists)
        self.until("listening")
        with socket.socket(socket.AF_UNIX) as watch:
            watch.settimeout(12)
            watch.connect(str(self.sock))
            watch.sendall(b'{"action":"watch"}\n')
            with watch.makefile() as stream:
                self.assertEqual(json.loads(stream.readline())["text"], "")
                self.cli("stop")
                for line in stream:
                    frame = json.loads(line)
                    self.assertEqual(frame["text"], "")
                    if frame["state"] == "completed":
                        break
        result = self.until("completed")
        self.assertTrue(result["text"])
        self.assertEqual(json.loads(self.cli("status"))["text"], "")
        self.assertFalse((self.root / "clipboard").exists())
        self.assertFalse((self.root / "deliveries").exists())
        self.cli("paste", "--session", session)
        self.assertEqual((self.root / "flags").read_text().strip(), "--sensitive --paste-once")
        self.assertEqual((self.root / "deliveries").read_text(), "pasted\n")

    def test_update_lock_excludes_new_capture(self):
        self.launch()
        with (self.sock.parent / "update.lock").open("a") as lock:
            fcntl.flock(lock, fcntl.LOCK_EX)
            for action in ("start", "toggle"):
                self.assertIn("Update in progress", self.cli(action, ok=False))
            self.assertEqual(self.status()["state"], "idle")
            self.assertFalse((self.root / "pid").exists())
        self.cli("start")
        self.cli("cancel")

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
    def test_uncertain_phrase_does_not_end_dictation(self):
        # tinylid labels this 800 ms excerpt of the Spanish clip as "other"
        # even though the streaming recognizer already has words for it.
        wav = self.root / "mixed.wav"
        subprocess.run(["ffmpeg", "-loglevel", "error",
                        "-i", Path(FIXTURES) / "es.wav", "-i", Path(FIXTURES) / "en.wav",
                        "-filter_complex",
                        "[0:a]atrim=start=1.6:end=2.4,asetpts=PTS-STARTPTS,apad=pad_dur=1[short];"
                        "[0:a][short][1:a]concat=n=3:v=0:a=1", wav], check=True)
        frames = list(map(json.loads, self.cli("transcribe", wav, "--json").splitlines()))
        self.assertEqual(sum(frame["final"] for frame in frames), 1)
        final = frames[-1]
        self.assertTrue(final["final"] and final["confirmed"])
        self.assertEqual(final["language"], "en")
        text = final["text"].lower()
        self.assertEqual(text.count("aristarco"), 1)
        self.assertEqual(text.count("satellite"), 1)
        self.assertIn("milenios", text[text.index("aristarco"):text.index("satellite")])

    @unittest.skipUnless(FIXTURES, "set SAMPLES to the scripts/samples output")
    def test_stop_during_uncertain_phrase(self):
        pcm = subprocess.check_output(["ffmpeg", "-loglevel", "error", "-ss", "1.6", "-t", "0.8",
                                       "-i", Path(FIXTURES) / "es.wav", "-f", "s16le", "-"])
        (self.root / "pcm").write_bytes(pcm)
        self.launch()
        self.cli("start")
        self.wait((self.root / "sent").exists)
        self.cli("stop")
        result = self.until("completed")
        self.assertFalse(result["error"] or result["confirmed"])
        self.assertEqual(result["language"], "auto")
        self.assertTrue(result["final"] and result["text"].strip())

    @unittest.skipUnless(FIXTURES, "set SAMPLES to the scripts/samples output")
    def test_switch_within_one_recording(self):
        for first, second, short in (("es", "en", False), ("en", "es", False), ("es", "en", True)):
            with self.subTest(first=first, short=short):
                mixed = self.root / f"{first}-{second}-{short}.wav"
                # Keep about 320 ms of silence between the phrases in the short case.
                join = ("[0:a]atrim=end=7.03,asetpts=PTS-STARTPTS[s];"
                        "[1:a]atrim=start=0.98,asetpts=PTS-STARTPTS[e];[s][e]" if short else "[0:a][1:a]")
                subprocess.run(["ffmpeg", "-loglevel", "error", "-i", Path(FIXTURES) / f"{first}.wav",
                                "-i", Path(FIXTURES) / f"{second}.wav", "-filter_complex",
                                join + "concat=n=2:v=0:a=1", mixed], check=True)
                frames = list(map(json.loads, self.cli("transcribe", mixed, "--json").splitlines()))
                detected = [f["language"] for f in frames if f["confirmed"]]
                self.assertIn(first, detected)
                self.assertEqual(detected[-1], second)
                text = frames[-1]["text"].lower()
                self.assertIn("when you call someone", text)
                self.assertIn("sistema solar", text)
                self.assertEqual(text.count("aristarco"), 1)
                self.assertEqual(text.count("satellite"), 1)
                self.assertEqual(text.index("aristarco") < text.index("satellite"), first == "es")

    @unittest.skipUnless(FIXTURES, "set SAMPLES to the scripts/samples output")
    def test_shortcuts(self):
        self.launch()
        adapter = BIN.parents[2] / "share/omarchy-dictation-live-dictation"
        self.env["PATH"] = f"{BIN.parent}:{self.env['PATH']}"
        self.env["XDG_CONFIG_HOME"] = str(self.root / "config")
        pcm = subprocess.check_output(["ffmpeg", "-loglevel", "error", "-i",
                                      Path(FIXTURES) / "en.wav", "-f", "s16le", "-"])
        (self.root / "pcm").write_bytes(pcm)
        for case in ("cancel", "changed", "toggle", "hold", "review"):
            with self.subTest(case=case):
                self.focus(1)
                (self.root / "sent").unlink(missing_ok=True)
                (self.root / "deliveries").unlink(missing_ok=True)
                (self.root / "clipboard").unlink(missing_ok=True)
                if case == "review":
                    flag = self.root / "config/live-dictation/review"
                    flag.touch()
                self.assertEqual(self.status()["language"], "auto")
                action = "start" if case == "hold" else "toggle"
                subprocess.run([adapter, action], check=True, env=self.env)
                self.wait((self.root / "sent").exists)
                state = self.status()
                self.assertEqual(state["mode"], "auto")
                self.assertEqual(state["auto_paste"], case != "review")
                if case == "changed":
                    self.focus(2)
                subprocess.run([adapter, "stop" if case == "hold" else "toggle"], check=True, env=self.env)
                if case == "cancel":
                    self.cli("cancel")
                if case in ("changed", "review"):
                    result = self.until("completed")
                    self.assertIn("satellite", result["text"].lower())
                    self.assertEqual(bool(result["error"]), case == "changed")
                    self.cli("dismiss")
                self.until("idle")
                if case in ("toggle", "hold"):
                    self.assertEqual((self.root / "deliveries").read_text(), "pasted\n")
                    self.assertIn("satellite", (self.root / "clipboard").read_text().lower())
                else:
                    self.assertFalse((self.root / "deliveries").exists())
                    self.assertFalse((self.root / "clipboard").exists())

    @unittest.skipUnless(FIXTURES, "set SAMPLES to the scripts/samples output")
    def test_shortcuts_reach_a_service_started_before_the_desktop(self):
        # systemd can start the service before Hyprland exports its environment
        # to the user manager. Delivery must use the shortcut's own desktop.
        for key in ("HYPRLAND_INSTANCE_SIGNATURE", "WAYLAND_DISPLAY"):
            self.env.pop(key, None)
        self.stub("hyprctl", """test "${HYPRLAND_INSTANCE_SIGNATURE:-}" = instance_1
        if [ "$1" = activewindow ]; then
            cat focus
        elif [ "$1 $2" = 'dispatch o.universal_paste' ]; then
            echo pasted >> deliveries
            echo ok
        else exit 1; fi""")
        self.stub("wl-copy", 'test "${WAYLAND_DISPLAY:-}" = wayland-7; cat > clipboard')
        self.launch()
        adapter = BIN.parents[2] / "share/omarchy-dictation-live-dictation"
        shortcut = dict(self.env, PATH=f"{BIN.parent}:{self.env['PATH']}",
                        XDG_CONFIG_HOME=str(self.root / "config"),
                        HYPRLAND_INSTANCE_SIGNATURE="instance_1", WAYLAND_DISPLAY="wayland-7")
        pcm = subprocess.check_output(["ffmpeg", "-loglevel", "error", "-i",
                                      Path(FIXTURES) / "en.wav", "-f", "s16le", "-"])
        (self.root / "pcm").write_bytes(pcm)
        # Alt + Space toggles. Right Alt starts on press and stops on release.
        for begin, end in (("toggle", "toggle"), ("start", "stop")):
            with self.subTest(shortcut=begin):
                for name in ("sent", "deliveries", "clipboard"):
                    (self.root / name).unlink(missing_ok=True)
                subprocess.run([adapter, begin], check=True, env=shortcut)
                self.wait((self.root / "sent").exists)
                self.assertTrue(self.status()["auto_paste"])
                subprocess.run([adapter, end], check=True, env=shortcut)
                result = self.wait(lambda: s if (s := self.status())["state"] in ("idle", "completed")
                                   else None, timeout=30)
                self.assertEqual(result["state"], "idle", result["error"])
                self.assertEqual((self.root / "deliveries").read_text(), "pasted\n")
                self.assertIn("satellite", (self.root / "clipboard").read_text().lower())
        # Without any desktop the text stays for review and the overlay says why.
        for name in ("sent", "deliveries", "clipboard"):
            (self.root / name).unlink(missing_ok=True)
        self.cli("start", "--auto-paste")
        self.wait((self.root / "sent").exists)
        self.cli("stop")
        result = self.until("completed")
        self.assertTrue(result["auto_paste"])
        self.assertFalse(result["can_paste"])
        self.assertIn("Original window unavailable", result["error"])
        self.assertFalse((self.root / "deliveries").exists())
        self.cli("dismiss")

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
                watch.sendall(b'{"action":"watch","include_text":true}\n')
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
