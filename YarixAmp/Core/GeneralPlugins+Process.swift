import Foundation

enum PluginSandbox {
    static func run(_ process: Process, network: Bool = false, input: URL? = nil) throws {
        guard let tool = process.executableURL else { throw CocoaError(.fileNoSuchFile) }
        let name = network ? "NetworkPluginHost" : "PluginHost"
        var helper = Bundle.main.bundleURL.appendingPathComponent("Contents/Helpers/").appendingPathComponent(name)
        #if DEBUG
        if Bundle.main.bundleURL.pathExtension != "app", let home = ProcessInfo.processInfo.environment["YARIXAMP_TEST_HOME"] {
            helper = URL(fileURLWithPath: home).appendingPathComponent(name)
        }
        #endif
        // secinitd cannot resolve executables in protected developer folders such as Documents.
        let fm = FileManager.default
        let directory = fm.temporaryDirectory.appendingPathComponent(UUID().uuidString, isDirectory: true)
        try fm.createDirectory(at: directory, withIntermediateDirectories: false, attributes: [.posixPermissions: 0o700])
        do {
            let staged = directory.appendingPathComponent(name)
            try fm.copyItem(at: helper, to: staged)
            process.executableURL = staged
            var arguments = process.arguments ?? []
            if let input {
                let source = input.resolvingSymlinksInPath()
                guard source.isFileURL, let index = arguments.firstIndex(of: input.path),
                      try source.resourceValues(forKeys: [.isRegularFileKey]).isRegularFile == true else {
                    throw CocoaError(.fileReadUnsupportedScheme)
                }
                let music = try fm.url(for: .musicDirectory, in: .userDomainMask, appropriateFor: nil, create: false)
                if !source.path.hasPrefix(music.path + "/") {
                    // The helper can read its own directory without access to the user's other files.
                    let copy = directory.appendingPathComponent("input." + input.pathExtension)
                    try fm.copyItem(at: source, to: copy)
                    arguments[index] = copy.path
                }
            }
            process.arguments = [network ? "1" : "0", tool.path] + arguments
            process.environment = ["PATH": "/usr/bin:/bin:/usr/sbin:/sbin", "LANG": "en_US.UTF-8"]
            let finished = process.terminationHandler
            process.terminationHandler = { child in
                try? FileManager.default.removeItem(at: directory)
                finished?(child)
            }
            try process.run()
        } catch {
            try? fm.removeItem(at: directory)
            throw error
        }
    }
}

final class GeneralPluginProcess: @unchecked Sendable {
    let plugin: PluginManager.General
    private let process = Process()
    private let input = Pipe()
    private let output = Pipe()
    private let errors = Pipe()
    private let lines = PluginLineBuffer()
    /// A plug-in that stops reading stdin blocks only this queue, never the player
    private let writes = DispatchQueue(label: "YarixAmp.GeneralPlugin.stdin")
    private let onLine: @Sendable (String, Bool) -> Void
    private let onStderr: @Sendable (String) -> Void
    private let onExit: @Sendable (Bool) -> Void
    private let lock = NSLock()
    private var stopping = false

    init(plugin: PluginManager.General,
         onLine: @escaping @Sendable (String, Bool) -> Void,
         onStderr: @escaping @Sendable (String) -> Void,
         onExit: @escaping @Sendable (Bool) -> Void) {
        self.plugin = plugin
        self.onLine = onLine
        self.onStderr = onStderr
        self.onExit = onExit
    }

    var isRunning: Bool { process.isRunning }
    var processIdentifier: Int32? { process.isRunning ? process.processIdentifier : nil }

    private(set) var network = false

    func start(network: Bool) throws {
        self.network = network
        process.executableURL = plugin.tool
        process.standardInput = input
        process.standardOutput = output
        process.standardError = errors
        output.fileHandleForReading.readabilityHandler = { [weak self] handle in
            guard let self else { return }
            let data = handle.availableData
            guard !data.isEmpty else { return }
            for item in self.lines.append(data) {
                self.onLine(item.line, item.oversized)
            }
        }
        errors.fileHandleForReading.readabilityHandler = { [onStderr] handle in
            let data = handle.availableData
            guard !data.isEmpty else { return }
            let text = String(decoding: data, as: UTF8.self).trimmingCharacters(in: .whitespacesAndNewlines)
            if !text.isEmpty { onStderr(text) }
        }
        process.terminationHandler = { [weak self] _ in
            guard let self else { return }
            self.output.fileHandleForReading.readabilityHandler = nil
            self.errors.fileHandleForReading.readabilityHandler = nil
            self.lock.lock(); let expected = self.stopping; self.lock.unlock()
            self.onExit(expected)
        }
        // A crashed plug-in must not take YarixAmp down with SIGPIPE: writes fail with EPIPE instead
        _ = fcntl(input.fileHandleForWriting.fileDescriptor, F_SETNOSIGPIPE, 1)
        try PluginSandbox.run(process, network: network)
    }

    func send(_ object: [String: Any]) {
        guard process.isRunning, JSONSerialization.isValidJSONObject(object),
              var data = try? JSONSerialization.data(withJSONObject: object, options: [.sortedKeys]) else { return }
        data.append(0x0a)
        writes.async { [input, plugin] in
            do { try input.fileHandleForWriting.write(contentsOf: data) }
            catch { print("General plug-in \(plugin.title): stdin closed") }
        }
    }

    func requestQuit() {
        lock.lock(); stopping = true; lock.unlock()
        send(["event": "quit"])
    }

    func terminate() {
        guard process.isRunning else { return }
        // A network process that ignored quit must not retain its grant by ignoring SIGTERM.
        if network { kill(process.processIdentifier, SIGKILL) } else { process.terminate() }
    }
}

final class PluginLineBuffer: @unchecked Sendable {
    private let lock = NSLock()
    private var data = Data()
    private var oversized = false

    func append(_ chunk: Data) -> [(line: String, oversized: Bool)] {
        lock.lock(); defer { lock.unlock() }
        var result: [(String, Bool)] = []
        var slice = chunk[...]
        let limit = GeneralPluginHost.Constants.maxLineBytes
        while let newline = slice.firstIndex(of: 0x0a) {
            if oversized {
                oversized = false
                data.removeAll(keepingCapacity: true)
                result.append(("", true))
            } else {
                data.append(slice[..<newline])
                if data.count > limit {
                    result.append(("", true))
                } else if !data.isEmpty {
                    result.append((String(decoding: data, as: UTF8.self), false))
                }
                data.removeAll(keepingCapacity: true)
            }
            slice = slice[slice.index(after: newline)...]
        }
        if !slice.isEmpty && !oversized {
            if data.count + slice.count > limit {
                oversized = true
                data.removeAll(keepingCapacity: true)
            } else {
                data.append(slice)
            }
        }
        return result
    }
}
