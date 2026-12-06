import Foundation
import Security
import Testing
@testable import Manbitna

struct SessionStoreTests {
    private let session = Session(
        token: "tok-a", expiresAt: Date(timeIntervalSince1970: 1_800_000_000), accountId: "acc-1"
    )

    private func uniqueService() -> String {
        "com.manbitna.tests.session.\(UUID().uuidString)"
    }

    private func isolatedDefaults() -> (UserDefaults, String) {
        let suite = "com.manbitna.tests.defaults.\(UUID().uuidString)"
        return (UserDefaults(suiteName: suite)!, suite)
    }

    @Test func keychainRoundTripSaveLoadClear() throws {
        let store = KeychainSessionStore(service: uniqueService())
        defer { try? store.clear() }

        #expect(try store.load() == nil)
        try store.save(session)
        #expect(try store.load() == session)

        let renewed = Session(token: "tok-b", expiresAt: session.expiresAt.addingTimeInterval(3600), accountId: nil)
        try store.save(renewed)
        #expect(try store.load() == renewed, "save replaces the previous session")

        try store.clear()
        #expect(try store.load() == nil)
        try store.clear()
    }

    @Test func itemIsStoredAfterFirstUnlockThisDeviceOnly() throws {
        let service = uniqueService()
        let store = KeychainSessionStore(service: service)
        defer { try? store.clear() }
        try store.save(session)

        var result: CFTypeRef?
        let status = SecItemCopyMatching([
            kSecClass as String: kSecClassGenericPassword,
            kSecAttrService as String: service,
            kSecReturnAttributes as String: true,
            kSecMatchLimit as String: kSecMatchLimitOne,
        ] as CFDictionary, &result)
        #expect(status == errSecSuccess)
        let attributes = result as? [String: Any]
        #expect(attributes?[kSecAttrAccessible as String] as? String == kSecAttrAccessibleAfterFirstUnlockThisDeviceOnly as String)
    }

    @Test func servicesAreIndependent() throws {
        let one = KeychainSessionStore(service: uniqueService())
        let two = KeychainSessionStore(service: uniqueService())
        defer { try? one.clear(); try? two.clear() }

        try one.save(session)
        #expect(try two.load() == nil)
    }

    @Test func anUnreadableItemIsRemovedAndReadsAsSignedOut() throws {
        let service = uniqueService()
        let store = KeychainSessionStore(service: service)
        defer { try? store.clear() }
        let status = SecItemAdd([
            kSecClass as String: kSecClassGenericPassword,
            kSecAttrService as String: service,
            kSecAttrAccount as String: "session",
            kSecValueData as String: Data("not json".utf8),
        ] as CFDictionary, nil)
        #expect(status == errSecSuccess)

        #expect(try store.load() == nil)
        #expect(try store.load() == nil)
    }

    @Test func inMemoryStoreFollowsTheSameContract() throws {
        let store = InMemorySessionStore()
        #expect(try store.load() == nil)
        try store.save(session)
        #expect(try store.load() == session)
        try store.clear()
        #expect(try store.load() == nil)
    }

    @Test func firstLaunchWipesLeftoverItemsThenSetsTheMarker() throws {
        let service = uniqueService()
        let store = KeychainSessionStore(service: service)
        defer { try? store.clear() }
        let (defaults, suite) = isolatedDefaults()
        defer { defaults.removePersistentDomain(forName: suite) }

        try store.save(session)
        #expect(try ReinstallWipe.runIfNeeded(defaults: defaults, services: [service]))
        #expect(try store.load() == nil, "an item left by a previous install is gone")
        #expect(defaults.bool(forKey: ReinstallWipe.markerKey))

        try store.save(session)
        #expect(try !ReinstallWipe.runIfNeeded(defaults: defaults, services: [service]))
        #expect(try store.load() == session, "later launches keep the session")
    }

    @Test func wipeCoversEveryServiceAndLeavesOtherServicesAlone() throws {
        let first = KeychainSessionStore(service: uniqueService())
        let second = KeychainSessionStore(service: uniqueService())
        let unrelated = KeychainSessionStore(service: uniqueService())
        defer { try? first.clear(); try? second.clear(); try? unrelated.clear() }
        let (defaults, suite) = isolatedDefaults()
        defer { defaults.removePersistentDomain(forName: suite) }

        try first.save(session)
        try second.save(session)
        try unrelated.save(session)
        try ReinstallWipe.runIfNeeded(defaults: defaults, services: [first.service, second.service])

        #expect(try first.load() == nil)
        #expect(try second.load() == nil)
        #expect(try unrelated.load() == session)
    }

    @Test func theAppsSessionServiceIsWipedByDefault() {
        #expect(ReinstallWipe.appServices.contains("com.manbitna.app.session"))
        #expect(KeychainSessionStore().service == "com.manbitna.app.session")
    }

    @Test func fingerprintIsStableAndMatchesAndroid() {
        #expect(tokenFingerprint("tok-a") == "895d5c2f0b824e09327fe29b37a1bbcd")
        #expect(tokenFingerprint("tok-a") != tokenFingerprint("tok-b"))
        #expect(tokenFingerprint("tok-a").count == 32)
        #expect(tokenFingerprint("tok-a").allSatisfy { "0123456789abcdef".contains($0) })
        #expect(session.fingerprint == tokenFingerprint("tok-a"))
        #expect(!tokenFingerprint("tok-a").contains("tok-a"))
    }

    @Test func sessionExpiry() {
        #expect(session.isExpired(at: session.expiresAt))
        #expect(session.isExpired(at: session.expiresAt.addingTimeInterval(1)))
        #expect(!session.isExpired(at: session.expiresAt.addingTimeInterval(-1)))
    }
}
