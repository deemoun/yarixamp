"""Sample the packaged macOS player and a loopback control without root privileges."""

import http.server
import json
import os
from pathlib import Path
import signal
import subprocess
import tempfile
import threading
import time


class Control(http.server.BaseHTTPRequestHandler):
    def do_GET(self):
        time.sleep(6)  # Keep the connection visible across several samples.
        self.send_response(204)
        self.end_headers()


def suspended(home, *command):
    # Preserve the PID across exec so both monitors can filter before app startup.
    env = dict(os.environ, HOME=home, CFFIXED_USER_HOME=home, YARIXAMP_TEST_HOME=home)
    return subprocess.Popen(
        ["/bin/sh", "-c", 'kill -STOP $$; exec "$@"', "sh", *command], env=env
    )


def sample(home, port):
    root = Path(__file__).resolve().parents[1]
    app = root / "DerivedData/Build/Products/Release/YarixAmp.app/Contents/MacOS/YarixAmp"
    if not app.is_file():
        raise SystemExit("Build the app with ./build.sh release first.")
    player = suspended(home, app)
    control = suspended(home, "/usr/bin/curl", "-q", "--noproxy", "*", "--max-time", "10",
                        "-fsS", f"http://127.0.0.1:{port}/control")
    pids = [str(player.pid), str(control.pid)]
    print(f"Player PID {player.pid}, control PID {control.pid}", flush=True)
    try:
        with tempfile.TemporaryFile(mode="w+") as log:
            meter = subprocess.Popen(
                ["/usr/bin/nettop", "-n", "-L", "20", "-s", "1", "-p", pids[0],
                 "-p", pids[1], "-J", "bytes_in,bytes_out"], stdout=log
            )
            sockets = set()
            try:
                time.sleep(1)
                for process in (player, control):
                    process.send_signal(signal.SIGCONT)
                for _ in range(70):
                    result = subprocess.run(
                        ["/usr/sbin/lsof", "-nP", "-a", "-p", ",".join(pids), "-i"],
                        capture_output=True, text=True
                    )
                    if result.returncode not in (0, 1) or result.stderr:
                        raise SystemExit(f"lsof failed: {result.stderr}")
                    sockets.update(result.stdout.splitlines()[1:])
                    time.sleep(0.2)
                if control.wait(timeout=3) or player.poll() is not None:
                    raise SystemExit("Control failed or the app exited early.")
                player.terminate()
                if player.wait(timeout=6) or meter.wait(timeout=10):
                    raise SystemExit("The app or nettop exited abnormally.")
            finally:
                if meter.poll() is None:
                    meter.kill()
                    meter.wait()
            log.seek(0)
            rows = log.read().splitlines()
    finally:
        for process in (control, player):
            if process.poll() is None:
                process.kill()
                process.wait()

    profile = Path(home) / "Library/Application Support/YarixAmp"
    state = json.loads((profile / "session.json").read_text())
    track = json.loads((profile / "playlist.json").read_text())[0]
    if not state.get("networkOfflineStorage", True) or not track["url"].endswith("/demo.mp3") or track["duration"] <= 0:
        raise SystemExit("Expected the first-run offline profile and bundled demo.")

    def observations(pid):
        traffic = [row for row in rows if row.split(",")[0].endswith("." + pid)]
        opened = [row for row in sockets if row.split()[1] == pid]
        return traffic, opened

    traffic, opened = observations(pids[1])
    if not opened or not any(int(row.split(",")[2]) > 0 for row in traffic):
        raise SystemExit("Inconclusive: both monitors must detect the loopback control.")
    traffic, opened = observations(pids[0])
    if traffic or opened:
        raise SystemExit(f"Inspect player network activity: {traffic}, {opened}")
    print("Control detected. No player traffic or IP sockets observed. Sampling can miss brief connections.")


if __name__ == "__main__":
    with tempfile.TemporaryDirectory() as home, http.server.HTTPServer(("127.0.0.1", 0), Control) as server:
        threading.Thread(target=server.serve_forever, daemon=True).start()
        try:
            sample(home, server.server_port)
        finally:
            server.shutdown()
