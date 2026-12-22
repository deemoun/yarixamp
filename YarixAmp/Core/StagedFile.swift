import Foundation
import Darwin

/// A private working directory on the destination volume keeps the real filename and extension.
struct StagedFile {
    let url: URL
    private let directory: URL

    init(for destination: URL) throws {
        directory = destination.deletingLastPathComponent().appendingPathComponent(".yarixamp-\(UUID())", isDirectory: true)
        try FileManager.default.createDirectory(at: directory, withIntermediateDirectories: false,
                                                attributes: [.posixPermissions: 0o700])
        url = directory.appendingPathComponent(destination.lastPathComponent)
    }

    func discard() {
        try? FileManager.default.removeItem(at: directory)
    }

    /// Foundation's moveItem can overwrite a competing move to the same destination.
    func moveIfAvailable(to destination: URL) throws -> Bool {
        if renamex_np(url.path, destination.path, UInt32(RENAME_EXCL)) == 0 { return true }
        switch errno {
        case EEXIST: return false
        case ENOTSUP:
            // Volumes without exclusive rename still support reserving a name with exclusive create.
            let fd = open(destination.path, O_CREAT | O_EXCL | O_WRONLY, S_IRUSR | S_IWUSR)
            guard fd >= 0 else {
                if errno == EEXIST { return false }
                throw POSIXError(POSIXErrorCode(rawValue: errno) ?? .EIO)
            }
            defer { close(fd) }
            if rename(url.path, destination.path) == 0 { return true }
            let error = POSIXError(POSIXErrorCode(rawValue: errno) ?? .EIO)
            unlink(destination.path)
            throw error
        default:
            throw POSIXError(POSIXErrorCode(rawValue: errno) ?? .EIO)
        }
    }

    func install(at destination: URL, options: FileManager.ItemReplacementOptions = []) throws {
        let fm = FileManager.default
        if fm.fileExists(atPath: destination.path) {
            _ = try fm.replaceItemAt(destination, withItemAt: url, options: options)
        } else {
            try fm.moveItem(at: url, to: destination)
        }
    }
}
