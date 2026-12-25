import Foundation

/// Crash and backgrounding recovery for the unsaved screenplay draft.
///
/// One small JSON file in a folder the app owns (Application Support). Plain
/// Foundation only, so it can be compiled and tested without the app.
struct DraftRecovery {
    struct Record: Codable, Equatable {
        static let currentVersion = 1
        var version = Record.currentVersion
        /// File name shown to the user, for example `hello-emma.yaml`.
        var fileName: String
        /// Bookmark of the opened file, to reopen it (nil for bundled examples).
        var bookmark: Data?
        /// Path inside the app bundle's resources, for a bundled example.
        var bundleRelativePath: String?
        /// Unsaved screenplay text.
        var draft: String
        var savedAt: Date
    }

    enum Loaded: Equatable {
        case none
        case record(Record)
        /// The file could not be read; it was renamed to this URL and kept.
        case unreadable(keptAs: URL)
    }

    static let fileName = "recovery.json"

    let directory: URL
    var fileURL: URL { directory.appendingPathComponent(Self.fileName) }

    init(directory: URL) { self.directory = directory }

    /// The app's own recovery folder, created when missing.
    static func standard() -> DraftRecovery? {
        guard let base = FileManager.default.urls(for: .applicationSupportDirectory, in: .userDomainMask).first
        else { return nil }
        return DraftRecovery(directory: base.appendingPathComponent("Recovery", isDirectory: true))
    }

    /// Replaces the recovery file atomically: the data goes to a temporary
    /// file that then replaces the old one, so a crash leaves either version.
    func write(_ record: Record) throws {
        try FileManager.default.createDirectory(at: directory, withIntermediateDirectories: true)
        let encoder = JSONEncoder()
        encoder.dateEncodingStrategy = .iso8601
        let data = try encoder.encode(record)
        try data.write(to: fileURL, options: .atomic)
    }

    /// Reads the recovery file. A file that exists but cannot be decoded is
    /// renamed (never deleted or overwritten) so it can still be inspected.
    func load() -> Loaded {
        let manager = FileManager.default
        guard manager.fileExists(atPath: fileURL.path) else { return .none }
        let decoder = JSONDecoder()
        decoder.dateDecodingStrategy = .iso8601
        if let data = try? Data(contentsOf: fileURL),
           let record = try? decoder.decode(Record.self, from: data),
           record.version == Record.currentVersion {
            return .record(record)
        }
        if let kept = keepAside() { return .unreadable(keptAs: kept) }
        // Cannot move it away: report it as kept in place.
        return .unreadable(keptAs: fileURL)
    }

    /// Renames the recovery file to a name that is not used yet, so it is kept
    /// but no longer in the way. Returns the new URL, or nil when it cannot be moved.
    func keepAside() -> URL? {
        let manager = FileManager.default
        guard manager.fileExists(atPath: fileURL.path) else { return nil }
        let stamp = Int(Date().timeIntervalSince1970)
        var target = directory.appendingPathComponent("recovery-unreadable-\(stamp).json")
        var number = 2
        while manager.fileExists(atPath: target.path) {
            target = directory.appendingPathComponent("recovery-unreadable-\(stamp)-\(number).json")
            number += 1
        }
        do {
            try manager.moveItem(at: fileURL, to: target)
            return target
        } catch {
            return nil
        }
    }

    /// True when a (possibly unreadable) recovery file is still in place.
    var exists: Bool { FileManager.default.fileExists(atPath: fileURL.path) }

    /// Removes the recovery file after a save or an explicit discard.
    func clear() {
        try? FileManager.default.removeItem(at: fileURL)
    }
}
