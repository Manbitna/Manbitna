import CryptoKit
import Foundation
import Security
import os

// MARK: Content

/// Who a notice goes to, mirroring the generated `Inbox005` `Selection` (005 contract, `DraftContent.selection`).
struct NoticeDraftSelection: Codable, Equatable, Sendable {
    enum Mode: String, Codable, Sendable {
        case allStaff = "all_staff"
        case teachersOnly = "teachers_only"
        case selectedStaff = "selected_staff"
        case allGuardians = "all_guardians"
        case groups
        /// The guardians of named pupils (005 FR-029). Set on the web; a phone keeps it as it is (028 FR-016).
        case pupils
    }

    enum GroupRecipients: String, Codable, Sendable {
        case guardians
        case students
        case both
    }

    var mode: Mode
    var staffMembershipIds: [String]?
    var groupIds: [String]?
    var groupRecipients: GroupRecipients?
    /// Pupils mode only; kept as the school sent it so a saved text change never alters the audience.
    var studentIds: [String]?
}

/// Mirrors `Flags`. `pinUntil` is the contract's `yyyy-MM-dd` date as text.
struct NoticeDraftFlags: Codable, Equatable, Sendable {
    var important: Bool
    var requestAcknowledgement: Bool
    var pinUntil: String?
    var discussionEnabled: Bool?
}

/// Mirrors the generated `DraftContent` (`body` up to 4000 characters, `selection`, `flags`), so the
/// inbox screen maps it to and from the generated type field by field.
struct NoticeDraftContent: Codable, Equatable, Sendable {
    var body: String
    var selection: NoticeDraftSelection
    var flags: NoticeDraftFlags
    /// 050 FR-019: optional.
    var title: String? = nil
}

/// The one durable draft (data-model.md `NoticeDraft`, research R14): `content`, the server draft id
/// (`noticeId`, nil until the first save reaches the server), its `revision`, whether it has edits the
/// server has not seen (`dirty`) and when it was last written (`savedAt`).
struct NoticeDraft: Codable, Equatable, Sendable {
    var content: NoticeDraftContent
    var noticeId: String?
    var revision: Int?
    var dirty: Bool
    var savedAt: Date
}

// MARK: Scope

/// The session scope drafts live under: the session digest, the school and the membership (the
/// `navigationScope` without its role). A draft written under one scope is unreadable under any other.
struct DraftScope: Hashable, Sendable {
    /// Lowercase hex SHA-256 of the session token, as in `navigationScope`.
    let sessionDigest: String
    let schoolId: String
    let membershipId: String

    init(session: String, schoolId: String, membershipId: String) {
        self.init(
            sessionDigest: SHA256.hash(data: Data(session.utf8)).hexString,
            schoolId: schoolId,
            membershipId: membershipId
        )
    }

    init(sessionDigest: String, schoolId: String, membershipId: String) {
        self.sessionDigest = sessionDigest
        self.schoolId = schoolId
        self.membershipId = membershipId
    }

    /// From `navigationScope(...)`: `<digest>/<school>/<membership>/<role>`. Nil when it has fewer than three parts.
    init?(navigationScope: String) {
        let parts = navigationScope.split(separator: "/", omittingEmptySubsequences: false).map(String.init)
        guard parts.count >= 3, !parts[0].isEmpty, !parts[1].isEmpty, !parts[2].isEmpty else { return nil }
        self.init(sessionDigest: parts[0], schoolId: parts[1], membershipId: parts[2])
    }

    var identifier: String { "\(sessionDigest)/\(schoolId)/\(membershipId)" }

    /// Folder name for the school and membership (ids never become path components).
    fileprivate var folder: String {
        String(SHA256.hash(data: Data("manbitna/inbox/draft/scope/\(schoolId)/\(membershipId)".utf8)).hexString.prefix(32))
    }

    /// Keychain account of this scope's key; every key of a session starts with `sessionPrefix`.
    var keyAccount: String { "\(sessionDigest)/\(folder)" }
    fileprivate var sessionPrefix: String { Self.keyPrefix(sessionDigest: sessionDigest) }

    fileprivate static func keyPrefix(sessionDigest: String) -> String { "\(sessionDigest)/" }
}

// MARK: Keys

/// Where the AES keys live: one per scope, never next to the files.
protocol DraftKeyStoring: Sendable {
    /// The key of `account`; with `creating`, a new random key when there is none, else nil.
    func key(for account: String, creating: Bool) throws -> SymmetricKey?
    /// Removes every key whose account starts with `prefix`; succeeds when there are none.
    func deleteKeys(withAccountPrefix prefix: String) throws
}

/// The Keychain implementation: one generic-password item per scope, 256-bit key, readable after the
/// first unlock so a notice can be restored after a restart, never in backups or on a new phone.
struct KeychainDraftKeyStore: DraftKeyStoring {
    /// The app's Keychain service for drafts (`ReinstallWipe.appServices` lists it).
    static let defaultService = "com.manbitna.app.drafts"

    let service: String

    init(service: String = KeychainDraftKeyStore.defaultService) {
        self.service = service
    }

    private func identity(_ account: String) -> [String: Any] {
        [
            kSecClass as String: kSecClassGenericPassword,
            kSecAttrService as String: service,
            kSecAttrAccount as String: account,
        ]
    }

    func key(for account: String, creating: Bool) throws -> SymmetricKey? {
        if let existing = try read(account) { return existing }
        guard creating else { return nil }

        let fresh = SymmetricKey(size: .bits256)
        var item = identity(account)
        item[kSecValueData as String] = fresh.withUnsafeBytes { Data($0) }
        item[kSecAttrAccessible as String] = kSecAttrAccessibleAfterFirstUnlockThisDeviceOnly
        let status = SecItemAdd(item as CFDictionary, nil)
        if status == errSecDuplicateItem, let raced = try read(account) { return raced }
        guard status == errSecSuccess else { throw SessionStoreError.keychain(status) }
        return fresh
    }

    private func read(_ account: String) throws -> SymmetricKey? {
        var query = identity(account)
        query[kSecReturnData as String] = true
        query[kSecMatchLimit as String] = kSecMatchLimitOne
        var result: CFTypeRef?
        let status = SecItemCopyMatching(query as CFDictionary, &result)
        if status == errSecItemNotFound { return nil }
        guard status == errSecSuccess else { throw SessionStoreError.keychain(status) }
        guard let data = result as? Data, data.count == 32 else {
            // Not a key this code wrote: remove it so a new one is made.
            SecItemDelete(identity(account) as CFDictionary)
            return nil
        }
        return SymmetricKey(data: data)
    }

    func deleteKeys(withAccountPrefix prefix: String) throws {
        let query: [String: Any] = [
            kSecClass as String: kSecClassGenericPassword,
            kSecAttrService as String: service,
            kSecReturnAttributes as String: true,
            kSecMatchLimit as String: kSecMatchLimitAll,
        ]
        var result: CFTypeRef?
        var status = SecItemCopyMatching(query as CFDictionary, &result)
        if status == errSecItemNotFound { return }
        guard status == errSecSuccess else { throw SessionStoreError.keychain(status) }

        let items = result as? [[String: Any]] ?? []
        for item in items {
            guard let account = item[kSecAttrAccount as String] as? String, account.hasPrefix(prefix) else { continue }
            status = SecItemDelete(identity(account) as CFDictionary)
            guard status == errSecSuccess || status == errSecItemNotFound else {
                throw SessionStoreError.keychain(status)
            }
        }
    }
}

/// For tests and previews: nothing touches the Keychain.
final class InMemoryDraftKeyStore: DraftKeyStoring {
    private let storage = OSAllocatedUnfairLock(initialState: [String: SymmetricKey]())

    func key(for account: String, creating: Bool) throws -> SymmetricKey? {
        storage.withLock { keys in
            if let existing = keys[account] { return existing }
            guard creating else { return nil }
            let fresh = SymmetricKey(size: .bits256)
            keys[account] = fresh
            return fresh
        }
    }

    func deleteKeys(withAccountPrefix prefix: String) throws {
        storage.withLock { keys in
            keys = keys.filter { !$0.key.hasPrefix(prefix) }
        }
    }
}

// MARK: Recovery

/// Durable notice drafts, ported from Android `inbox/DraftRecovery.kt` (research R14, 005): one
/// encrypted file per draft slot under the session scope, AES-GCM with a Keychain key, the scope and slot
/// bound in as authenticated data, expiring 24 hours after `savedAt`. Anything that cannot be read
/// (wrong scope, altered file, lost key, expired) reads as no draft and the file is removed.
///
/// `routeId` is the screen's route argument: the notice id of an existing draft, or nil for the
/// new-notice screen; each has its own slot, like Android's `slot(routeId)`.
struct DraftRecovery: Sendable {
    /// 24 hours after `savedAt`.
    static let lifetime: TimeInterval = 24 * 60 * 60

    private static let version: UInt8 = 1
    private static let fileExtension = "draft"

    private let keeps: Bool
    let scope: DraftScope
    private let keys: any DraftKeyStoring
    private let directory: URL
    private let now: @Sendable () -> Date

    /// `Application Support/drafts`, excluded from backups.
    static var defaultDirectory: URL {
        let base = (try? FileManager.default.url(
            for: .applicationSupportDirectory, in: .userDomainMask, appropriateFor: nil, create: true
        )) ?? FileManager.default.temporaryDirectory
        return base.appendingPathComponent("drafts", isDirectory: true)
    }

    init(
        scope: DraftScope,
        keys: any DraftKeyStoring = KeychainDraftKeyStore(),
        directory: URL = DraftRecovery.defaultDirectory,
        now: @escaping @Sendable () -> Date = { Date() },
        keeps: Bool = true
    ) {
        self.keeps = keeps
        self.scope = scope
        self.keys = keys
        self.directory = directory
        self.now = now
    }

    /// The saved draft, or nil when there is none, it expired, or it cannot be read under this scope.
    func load(routeId: String?) -> NoticeDraft? {
        let url = fileURL(routeId)
        guard let data = try? Data(contentsOf: url) else { return nil }
        let key: SymmetricKey?
        do {
            key = try keys.key(for: scope.keyAccount, creating: false)
        } catch {
            // The Keychain is unavailable right now (e.g. before the first unlock): keep the file.
            return nil
        }
        guard let key,
              data.first == Self.version,
              let box = try? AES.GCM.SealedBox(combined: data.dropFirst()),
              let plain = try? AES.GCM.open(box, using: key, authenticating: authenticatedData(routeId)),
              let draft = try? Self.decoder.decode(NoticeDraft.self, from: plain)
        else {
            remove(url)
            return nil
        }
        if draft.savedAt.addingTimeInterval(Self.lifetime) <= now() {
            remove(url)
            return nil
        }
        return draft
    }

    /// Writes the draft with `savedAt` set to now and returns it. Replaces the slot's previous draft.
    @discardableResult
    func save(
        content: NoticeDraftContent,
        noticeId: String?,
        revision: Int?,
        dirty: Bool,
        routeId: String?
    ) throws -> NoticeDraft {
        let milliseconds = (now().timeIntervalSince1970 * 1000).rounded()
        let draft = NoticeDraft(
            content: content,
            noticeId: noticeId,
            revision: revision,
            dirty: dirty,
            savedAt: Date(timeIntervalSince1970: milliseconds / 1000)
        )
        // 053: under an operator's session nothing is written to the phone.
        guard keeps else { return draft }
        guard let key = try keys.key(for: scope.keyAccount, creating: true) else {
            throw SessionStoreError.keychain(errSecItemNotFound)
        }
        let plain = try Self.encoder.encode(draft)
        let sealed = try AES.GCM.seal(plain, using: key, authenticating: authenticatedData(routeId))
        guard let combined = sealed.combined else { throw CocoaError(.coderInvalidValue) }

        let url = fileURL(routeId)
        try prepareFolder(url.deletingLastPathComponent())
        try (Data([Self.version]) + combined).write(to: url, options: [.atomic, .completeFileProtectionUntilFirstUserAuthentication])
        return draft
    }

    /// Removes the slot's draft.
    func clear(routeId: String?) {
        remove(fileURL(routeId))
    }

    /// Removes every draft and the key of this scope.
    func clearScope() throws {
        try? FileManager.default.removeItem(at: scopeFolder)
        try keys.deleteKeys(withAccountPrefix: scope.keyAccount)
    }

    /// Sign-out: removes the drafts and keys of every scope of the session (`sessionDigest`), like
    /// Android `clearSession`. Both parts are tried; the first failure is thrown.
    static func clearSession(
        sessionDigest: String,
        keys: any DraftKeyStoring = KeychainDraftKeyStore(),
        directory: URL = DraftRecovery.defaultDirectory
    ) throws {
        let folder = directory.appendingPathComponent(sessionFolder(sessionDigest), isDirectory: true)
        var failure: (any Error)?
        if FileManager.default.fileExists(atPath: folder.path) {
            do { try FileManager.default.removeItem(at: folder) } catch { failure = error }
        }
        do {
            try keys.deleteKeys(withAccountPrefix: DraftScope.keyPrefix(sessionDigest: sessionDigest))
        } catch {
            failure = failure ?? error
        }
        if let failure { throw failure }
    }

    /// `clearSession` for the session token.
    static func clearSession(
        session: String,
        keys: any DraftKeyStoring = KeychainDraftKeyStore(),
        directory: URL = DraftRecovery.defaultDirectory
    ) throws {
        try clearSession(
            sessionDigest: SHA256.hash(data: Data(session.utf8)).hexString,
            keys: keys,
            directory: directory
        )
    }

    // MARK: Internals

    /// Folder name for a session digest (it may come from a restored navigation scope, so it never becomes a path itself).
    private static func sessionFolder(_ digest: String) -> String {
        String(SHA256.hash(data: Data("manbitna/inbox/draft/session/\(digest)".utf8)).hexString.prefix(32))
    }

    private var scopeFolder: URL {
        directory
            .appendingPathComponent(Self.sessionFolder(scope.sessionDigest), isDirectory: true)
            .appendingPathComponent(scope.folder, isDirectory: true)
    }

    private func slot(_ routeId: String?) -> String { routeId ?? "new" }

    /// Where the slot's encrypted file lives (internal for tests).
    func fileURL(_ routeId: String?) -> URL {
        let name = SHA256.hash(data: Data("manbitna/inbox/draft/slot/\(slot(routeId))".utf8)).hexString.prefix(32)
        return scopeFolder.appendingPathComponent("\(name).\(Self.fileExtension)")
    }

    private func authenticatedData(_ routeId: String?) -> Data {
        Data("manbitna/inbox/draft/v\(Self.version)|\(scope.identifier)|\(slot(routeId))".utf8)
    }

    private func remove(_ url: URL) {
        try? FileManager.default.removeItem(at: url)
    }

    private func prepareFolder(_ folder: URL) throws {
        try FileManager.default.createDirectory(at: folder, withIntermediateDirectories: true)
        var root = directory
        var values = URLResourceValues()
        values.isExcludedFromBackup = true
        try? root.setResourceValues(values)
    }

    private static var encoder: JSONEncoder {
        let encoder = JSONEncoder()
        encoder.dateEncodingStrategy = .millisecondsSince1970
        return encoder
    }

    private static var decoder: JSONDecoder {
        let decoder = JSONDecoder()
        decoder.dateDecodingStrategy = .millisecondsSince1970
        return decoder
    }
}

private extension Digest {
    var hexString: String { map { String(format: "%02x", $0) }.joined() }
}
