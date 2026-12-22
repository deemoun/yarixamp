import Foundation

// Minimal YarixAmp General Purpose plug-in (no window).
// Reads one JSON event per line from stdin and writes one JSON command per line to stdout.
// Blocks in readLine() when idle (zero polling, zero timers, ~0% CPU).
// Every event received and command sent is echoed to stderr, so YarixAmp's Show Log shows the whole conversation.

func log(_ message: String) {
    fputs("[gen_myplugin] \(message)\n", stderr)
    fflush(stderr)
}

func send(_ command: [String: Any]) {
    guard let data = try? JSONSerialization.data(withJSONObject: command),
          let line = String(data: data, encoding: .utf8) else { return }
    fputs(line + "\n", stdout)
    fflush(stdout)
    log("sent: \(line)")
}

func clampedStatus(_ text: String) -> String {
    String(text.prefix(200))
}

var greeting = "Now playing"
var supports: Set<String> = []

func applySettings(_ raw: Any?) {
    guard let dict = raw as? [String: Any] else { return }
    if let value = dict["greeting"] as? String {
        greeting = value
    }
}

while let line = readLine() {
    log("event: \(line.prefix(300))")
    guard let data = line.data(using: .utf8),
          let obj = try? JSONSerialization.jsonObject(with: data) as? [String: Any],
          let event = obj["event"] as? String else {
        continue
    }

    switch event {
    case "hello":
        if let list = obj["supports"] as? [String] {
            supports = Set(list)
        }
        applySettings(obj["settings"])
        let ready = greeting.isEmpty ? "My Plugin ready" : "\(greeting) — ready"
        send(["cmd": "status", "text": clampedStatus(ready)])

    case "settings":
        applySettings(obj["settings"])

    case "track":
        let title = (obj["title"] as? String ?? "").trimmingCharacters(in: .whitespacesAndNewlines)
        guard !title.isEmpty else { continue }
        let prefix = greeting.isEmpty ? "" : "\(greeting): "
        send(["cmd": "status", "text": clampedStatus("\(prefix)\(title)")])

    case "error":
        let code = obj["code"] as? String ?? "unknown"
        let cmd = obj["cmd"] as? String ?? "-"
        let message = obj["message"] as? String ?? ""
        log("host error [\(code)] cmd=\(cmd): \(message)")

    case "quit":
        exit(0)

    default:
        // Forward compatibility: ignore unknown events and fields.
        continue
    }
}
