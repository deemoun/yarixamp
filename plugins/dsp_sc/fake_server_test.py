#!/usr/bin/env python3
"""Runs dsp_sc on a ring like YarixAmp's against fake Icecast 2 and SHOUTcast 1 servers on this Mac and checks what
reaches them: the source login, MP3 frames while playing and while paused, the track title, and the status line.
Usage: fake_server_test.py <path to dsp_sc>"""
import base64, json, math, mmap, os, socket, struct, subprocess, sys, tempfile, threading, time

FRAMES, CHANNELS, RATE = 65536, 2, 44100
MAGIC, DATA = 0x5244414D, 4096

def listen_pair():
    """Two listening sockets on ports P and P+1 (SHOUTcast 1 takes the source on P+1)"""
    while True:
        first = socket.socket()
        first.bind(("127.0.0.1", 0))
        port = first.getsockname()[1]
        second = socket.socket()
        try:
            second.bind(("127.0.0.1", port + 1))
        except OSError:
            first.close(); second.close(); continue
        for s in (first, second):
            s.listen(4)
            s.settimeout(10)
        return port, first, second

def read_head(conn):
    data = b""
    while b"\r\n\r\n" not in data and not (data.endswith(b"\r\n") and not data.startswith((b"PUT", b"GET", b"icy"))):
        chunk = conn.recv(1)
        if not chunk:
            break
        data += chunk
    return data.decode()

def read_audio(conn, count):
    data = b""
    while len(data) < count:
        chunk = conn.recv(65536)
        assert chunk, "the stream stopped"
        data += chunk
    return data

def is_mp3(data):
    return any(data[i] == 0xFF and data[i + 1] & 0xE0 == 0xE0 for i in range(min(len(data) - 1, 2000)))

def main(tool):
    folder = tempfile.mkdtemp(prefix="dsp_sc")
    ring_path = os.path.join(folder, "audio-1.ring")
    size = DATA + 2 * FRAMES * CHANNELS * 4
    with open(ring_path, "wb") as f:
        f.write(struct.pack("<6I", MAGIC, 1, RATE, CHANNELS, FRAMES, 4410).ljust(size, b"\0"))
    ring_file = open(ring_path, "r+b")
    ring = mmap.mmap(ring_file.fileno(), size)
    stop = threading.Event()

    def write_ring():
        """YarixAmp's side: a tone in real time, 10 ms at a time"""
        written, block = 0, RATE // 100
        while not stop.is_set():
            for n in range(written, written + block):
                value = 0.3 * math.sin(2 * math.pi * 440 * n / RATE)
                ring[DATA + (n % FRAMES) * 8: DATA + (n % FRAMES) * 8 + 8] = struct.pack("<ff", value, value)
            written += block
            ring[64:72] = struct.pack("<Q", written)
            time.sleep(0.01)
    threading.Thread(target=write_ring, daemon=True).start()

    port, icecast, shoutcast = listen_pair()
    plugin = subprocess.Popen([tool], stdin=subprocess.PIPE, stdout=subprocess.PIPE, text=True)
    lines = []
    threading.Thread(target=lambda: [lines.append(json.loads(l)) for l in plugin.stdout], daemon=True).start()

    def send(event):
        plugin.stdin.write(json.dumps(event) + "\n")
        plugin.stdin.flush()

    def statuses():
        return [l["value"] for l in lines if l.get("cmd") == "setting" and l.get("key") == "status"]

    def wait_status(text, timeout=10):
        until = time.time() + timeout
        while time.time() < until:
            if text in statuses():
                return
            time.sleep(0.05)
        raise AssertionError(f"status {text!r} never came: {statuses()}")

    settings = {"server": "Icecast 2", "address": "127.0.0.1", "port": port, "mount": "/live", "user": "source",
                "password": "wrong", "name": "Test FM", "bitrate": "128 kbps", "public": False, "status": ""}
    send({"event": "hello", "api": 1, "version": "test", "offline": False, "settings": settings,
          "supports": ["player", "settings", "settings.qr", "settings.secret", "audio.process"]})
    send({"event": "audio_ready", "stream": "process", "path": ring_path, "rate": RATE, "channels": CHANNELS, "format": "f32",
          "frames": FRAMES, "latency": 4410})
    send({"event": "track", "url": "/Music/a.mp3", "title": "Song & Co", "artist": "Кино", "duration": 200, "index": 1, "stream": False})
    send({"event": "state", "state": "playing", "position": 0})

    # A wrong password: refused, said so
    conn, _ = icecast.accept()
    head = read_head(conn)
    assert head.startswith("PUT /live HTTP/1.1\r\n"), head
    conn.sendall(b"HTTP/1.1 401 Unauthorized\r\n\r\n")
    conn.close()
    wait_status("Wrong user or password")

    # The right one: on air, MP3 flows, the title follows
    settings["password"] = "hackme"
    send({"event": "settings", "offline": False, "settings": settings})
    conn, _ = icecast.accept()
    conn.settimeout(10)
    head = read_head(conn)
    assert "Authorization: Basic " + base64.b64encode(b"source:hackme").decode() in head and "Ice-Name: Test FM" in head, head
    conn.sendall(b"HTTP/1.1 100 Continue\r\n\r\n")
    wait_status(f"On air: http://127.0.0.1:{port}/live")
    assert is_mp3(read_audio(conn, 8000)), "MP3 frames while playing"
    meta, _ = icecast.accept()
    meta.settimeout(10)
    request = read_head(meta)
    assert request.startswith("GET /admin/metadata?mount=/live&mode=updinfo&song=%D0%9A%D0%B8%D0%BD%D0%BE%20-%20Song%20%26%20Co&charset=UTF-8 HTTP/1.0"), request
    meta.sendall(b"HTTP/1.0 200 OK\r\n\r\n")
    meta.close()

    # Paused: silence keeps the stream going
    send({"event": "state", "state": "paused", "position": 3})
    time.sleep(0.3)
    read_audio(conn, 4000)

    # SHOUTcast 1: the source on port + 1, the password line, then the stream's headers
    settings["server"] = "SHOUTcast 1"
    send({"event": "settings", "offline": False, "settings": settings})
    source, _ = shoutcast.accept()
    source.settimeout(10)
    assert read_head(source) == "hackme\r\n"
    source.sendall(b"OK2\r\nicy-caps:11\r\n\r\n")
    head = read_head(source)
    assert "icy-name:Test FM\r\n" in head and "content-type:audio/mpeg" in head, head
    send({"event": "state", "state": "playing", "position": 3})
    assert is_mp3(read_audio(source, 8000)), "MP3 frames to SHOUTcast"
    wait_status(f"On air: http://127.0.0.1:{port}/")

    # Offline: off the air at once
    send({"event": "settings", "offline": True, "settings": settings})
    wait_status("Offline: Preferences ▸ Setup ▸ Internet settings")

    send({"event": "quit"})
    plugin.wait(timeout=1)
    assert plugin.returncode == 0, "quits at once"
    stop.set()
    conn.close(); source.close(); icecast.close(); shoutcast.close()
    ring.close(); ring_file.close()
    os.unlink(ring_path); os.rmdir(folder)
    print("fake servers: ok")

main(sys.argv[1])
