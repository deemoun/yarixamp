#!/usr/bin/env python3
"""Runs gen_discord against a fake Discord socket and checks what it sends: handshake, the playing track, a clear on pause.
Usage: fake_discord_test.py <path to gen_discord>"""
import json, os, socket, struct, subprocess, sys, tempfile, time

CLIENT_ID = "1582395504904503298"

def read_frame(conn):
    header = conn.recv(8, socket.MSG_WAITALL)
    op, length = struct.unpack("<II", header)
    return op, json.loads(conn.recv(length, socket.MSG_WAITALL)) if length else {}

def write_frame(conn, op, payload):
    body = json.dumps(payload).encode()
    conn.sendall(struct.pack("<II", op, len(body)) + body)

def main(tool):
    # AF_UNIX paths are short: a folder under /tmp, not the long $TMPDIR
    folder = tempfile.mkdtemp(prefix="dsc", dir="/tmp")
    server = socket.socket(socket.AF_UNIX, socket.SOCK_STREAM)
    server.bind(os.path.join(folder, "discord-ipc-0"))
    server.listen(1)
    server.settimeout(5)
    env = {"TMPDIR": folder, "PATH": os.environ.get("PATH", "")}
    plugin = subprocess.Popen([tool], stdin=subprocess.PIPE, stdout=subprocess.PIPE, env=env, text=True)

    def send(event):
        plugin.stdin.write(json.dumps(event) + "\n")
        plugin.stdin.flush()

    send({"event": "hello", "api": 1, "version": "test", "offline": False, "settings": {}, "supports": ["player"]})
    send({"event": "track", "url": "/Music/Song.mp3", "title": "Группа крови", "artist": "Кино", "album": "Группа крови",
          "duration": 286, "index": 1, "stream": False})
    send({"event": "state", "state": "playing", "position": 10})

    conn, _ = server.accept()
    conn.settimeout(5)
    op, hello = read_frame(conn)
    assert op == 0 and hello == {"v": 1, "client_id": CLIENT_ID}, ("handshake", op, hello)
    write_frame(conn, 1, {"cmd": "DISPATCH", "evt": "READY", "data": {"v": 1}})

    op, command = read_frame(conn)
    activity = command["args"]["activity"]
    assert op == 1 and command["cmd"] == "SET_ACTIVITY" and command["args"]["pid"] == plugin.pid, command
    assert activity["type"] == 2 and activity["details"] == "Группа крови" and activity["state"] == "Кино", activity
    start, end = activity["timestamps"]["start"], activity["timestamps"]["end"]
    assert end - start == 286_000 and abs(time.time() * 1000 - 10_000 - start) < 3000, activity["timestamps"]
    write_frame(conn, 1, {"cmd": "SET_ACTIVITY", "data": activity, "nonce": command["nonce"]})

    # The same track again while playing: nothing new goes out; a pause clears the status
    send({"event": "track", "url": "/Music/Song.mp3", "title": "Группа крови", "artist": "Кино", "album": "Группа крови",
          "duration": 286, "index": 1, "stream": False})
    send({"event": "state", "state": "paused", "position": 12})
    op, command = read_frame(conn)
    assert op == 1 and command["cmd"] == "SET_ACTIVITY" and "activity" not in command["args"], command
    write_frame(conn, 1, {"cmd": "SET_ACTIVITY", "data": None, "nonce": command["nonce"]})

    # Playing again shows it again; Work offline clears it
    send({"event": "state", "state": "playing", "position": 12})
    op, command = read_frame(conn)
    assert "activity" in command["args"], command
    write_frame(conn, 1, {"cmd": "SET_ACTIVITY", "data": command["args"]["activity"], "nonce": command["nonce"]})
    send({"event": "settings", "offline": True, "settings": {}})
    op, command = read_frame(conn)
    assert "activity" not in command["args"], ("offline clears", command)
    write_frame(conn, 1, {"cmd": "SET_ACTIVITY", "data": None, "nonce": command["nonce"]})

    send({"event": "quit"})
    plugin.wait(timeout=1)
    assert plugin.returncode == 0 and plugin.stdout.read() == "", "quits at once and writes nothing to YarixAmp"
    conn.close()
    server.close()
    os.unlink(os.path.join(folder, "discord-ipc-0"))
    os.rmdir(folder)
    print("fake Discord: ok")

main(sys.argv[1])
