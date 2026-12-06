import CryptoKit
import Foundation
import Security
import os

/// The 001 sign-in session kept on the phone (data-model.md `Session`). Holds the opaque bearer
/// token, so it is never logged and never written outside the Keychain.
struct Session: Codable, Equatable, Sendable {
    /// Opaque bearer token from 001 (`Authorization: Bearer`).
    let token: String
    /// From the sign-in response.
    let expiresAt: Date
    /// Owner key for offline work; nil for older servers that do not send it (the offline owner
    /// then falls back to the token fingerprint, as on Android). No profile data.
    let accountId: String?

    func isExpired(at now: Date = Date()) -> Bool {
        expiresAt <= now
    }

    /// Ties navigation, drafts and verified copies to this sign-in without storing the token again.
    var fingerprint: String {
        tokenFingerprint(token)
    }
}

/// SHA-256 of `manbitna-session:<token>` as lowercase hex, cut to 32 characters. Same value as
/// Android `tokenFingerprint` (`auth/OfflineIdentity.kt`).
func tokenFingerprint(_ token: String) -> String {
    let digest = SHA256.hash(data: Data("manbitna-session:\(token)".utf8))
    return String(digest.map { String(format: "%02x", $0) }.joined().prefix(32))
}

enum SessionStoreError: Error, Equatable {
    /// A Keychain call failed with this `OSStatus`.
    case keychain(OSStatus)
}

/// Where the session lives. Removed at sign-out, sign-out everywhere, a `401`, expiry and on the
/// first launch after a reinstall (data-model.md).
protocol SessionStoring: Sendable {
    /// The saved session, or nil when there is none (or the stored item cannot be read, in which
    /// case it is removed: the person signs in again).
    func load() throws -> Session?
    /// Replaces any saved session.
    func save(_ session: Session) throws
    /// Removes the saved session; succeeds when there is none.
    func clear() throws
}

/// The Keychain implementation (research R4): one generic-password item holding the session as
/// JSON, readable after the first unlock, never in backups or on a new phone.
struct KeychainSessionStore: SessionStoring {
    /// The app's Keychain service for the session (`ReinstallWipe.appServices` lists it).
    static let defaultService = "com.manbitna.app.session"
    private static let account = "session"

    let service: String

    init(service: String = KeychainSessionStore.defaultService) {
        self.service = service
    }

    private var identity: [String: Any] {
        [
            kSecClass as String: kSecClassGenericPassword,
            kSecAttrService as String: service,
            kSecAttrAccount as String: Self.account,
        ]
    }

    func load() throws -> Session? {
        var query = identity
        query[kSecReturnData as String] = true
        query[kSecMatchLimit as String] = kSecMatchLimitOne
        var result: CFTypeRef?
        let status = SecItemCopyMatching(query as CFDictionary, &result)
        if status == errSecItemNotFound { return nil }
        guard status == errSecSuccess else { throw SessionStoreError.keychain(status) }
        guard let data = result as? Data, let session = try? JSONDecoder().decode(Session.self, from: data) else {
            try clear()
            return nil
        }
        return session
    }

    func save(_ session: Session) throws {
        let data = try JSONEncoder().encode(session)
        let updated = SecItemUpdate(
            identity as CFDictionary,
            [
                kSecValueData as String: data,
                kSecAttrAccessible as String: kSecAttrAccessibleAfterFirstUnlockThisDeviceOnly,
            ] as CFDictionary
        )
        if updated == errSecSuccess { return }
        guard updated == errSecItemNotFound else { throw SessionStoreError.keychain(updated) }

        var item = identity
        item[kSecValueData as String] = data
        item[kSecAttrAccessible as String] = kSecAttrAccessibleAfterFirstUnlockThisDeviceOnly
        let added = SecItemAdd(item as CFDictionary, nil)
        guard added == errSecSuccess else { throw SessionStoreError.keychain(added) }
    }

    func clear() throws {
        let status = SecItemDelete(identity as CFDictionary)
        guard status == errSecSuccess || status == errSecItemNotFound else {
            throw SessionStoreError.keychain(status)
        }
    }
}

/// For tests and previews: nothing touches the Keychain.
final class InMemorySessionStore: SessionStoring {
    private let storage: OSAllocatedUnfairLock<Session?>

    init(_ session: Session? = nil) {
        storage = OSAllocatedUnfairLock(initialState: session)
    }

    func load() throws -> Session? {
        storage.withLock { $0 }
    }

    func save(_ session: Session) throws {
        storage.withLock { $0 = session }
    }

    func clear() throws {
        storage.withLock { $0 = nil }
    }
}

/// Keychain items survive an app deletion, so the first launch after an install (no marker in
/// `UserDefaults`) removes every leftover item of the app's services before anything reads them
/// (research R4, data-model.md `Preferences.installMarker`).
enum ReinstallWipe {
    /// `Preferences.installMarker`.
    static let markerKey = "installMarker"

    /// Every Keychain service the app writes to. Add a service here when a feature stores one.
    #if DEMO
    static let appServices = [KeychainSessionStore.defaultService, KeychainDraftKeyStore.defaultService, KeychainDemoVisitStore.defaultService]
    #else
    static let appServices = [KeychainSessionStore.defaultService, KeychainDraftKeyStore.defaultService]
    #endif

    /// Deletes all generic-password items of `services` and sets the marker, when the marker is
    /// absent. Returns whether it ran. If a delete fails the error is thrown and the marker stays
    /// unset, so the next launch tries again; the caller must treat the person as signed out.
    @discardableResult
    static func runIfNeeded(
        defaults: UserDefaults = .standard,
        services: [String] = appServices
    ) throws -> Bool {
        guard defaults.object(forKey: markerKey) == nil else { return false }
        for service in services {
            let status = SecItemDelete([
                kSecClass as String: kSecClassGenericPassword,
                kSecAttrService as String: service,
            ] as CFDictionary)
            guard status == errSecSuccess || status == errSecItemNotFound else {
                throw SessionStoreError.keychain(status)
            }
        }
        defaults.set(true, forKey: markerKey)
        return true
    }
}
