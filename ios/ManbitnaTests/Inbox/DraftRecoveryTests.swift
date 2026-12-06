import CryptoKit
import Foundation
import Security
import Testing
import os
@testable import Manbitna

struct DraftRecoveryTests {
    private let session = "session-token-a"
    private let start = Date(timeIntervalSince1970: 1_800_000_000)

    private let content = NoticeDraftContent(
        body: "Réunion des parents jeudi — اجتماع أولياء الأمور",
        selection: NoticeDraftSelection(
            mode: .groups,
            staffMembershipIds: nil,
            groupIds: ["6f1f6c1e-0000-4000-8000-000000000001"],
            groupRecipients: .guardians
        ),
        flags: NoticeDraftFlags(important: true, requestAcknowledgement: false, pinUntil: "2027-01-31")
    )

    private func scope(
        session: String = "session-token-a",
        school: String = "school-a",
        membership: String = "membership-a"
    ) -> DraftScope {
        DraftScope(session: session, schoolId: school, membershipId: membership)
    }

    private func makeDirectory() -> URL {
        FileManager.default.temporaryDirectory.appendingPathComponent("drafts-\(UUID().uuidString)", isDirectory: true)
    }

    private func uniqueService() -> String {
        "com.manbitna.tests.drafts.\(UUID().uuidString)"
    }

    private func clock(_ date: Date) -> OSAllocatedUnfairLock<Date> {
        OSAllocatedUnfairLock(initialState: date)
    }

    private func recovery(
        _ scope: DraftScope,
        keys: any DraftKeyStoring,
        directory: URL,
        clock: OSAllocatedUnfairLock<Date>
    ) -> DraftRecovery {
        DraftRecovery(scope: scope, keys: keys, directory: directory, now: { clock.withLock { $0 } })
    }

    private func files(in directory: URL) -> [URL] {
        let enumerator = FileManager.default.enumerator(at: directory, includingPropertiesForKeys: nil)
        return (enumerator?.allObjects as? [URL] ?? []).filter { $0.pathExtension == "draft" }
    }

    // MARK: Round trip

    @Test func aDraftRoundTripsThroughTheKeychainAndIsNotStoredAsPlainText() throws {
        let service = uniqueService()
        let keys = KeychainDraftKeyStore(service: service)
        let directory = makeDirectory()
        let time = clock(start)
        let target = scope()
        defer {
            try? DraftRecovery.clearSession(session: session, keys: keys, directory: directory)
            try? FileManager.default.removeItem(at: directory)
        }
        let drafts = recovery(target, keys: keys, directory: directory, clock: time)

        #expect(drafts.load(routeId: nil) == nil)
        let saved = try drafts.save(content: content, noticeId: nil, revision: nil, dirty: true, routeId: nil)
        #expect(saved.savedAt == start)
        #expect(drafts.load(routeId: nil) == saved)

        let raw = try Data(contentsOf: try #require(files(in: directory).first))
        #expect(raw.range(of: Data("Réunion".utf8)) == nil)
        #expect(raw.range(of: Data("body".utf8)) == nil)

        // A second instance (a new process) reads the same file with the Keychain key.
        let again = recovery(target, keys: KeychainDraftKeyStore(service: service), directory: directory, clock: time)
        #expect(again.load(routeId: nil) == saved)
    }

    @Test func theNewSlotAndEachNoticeHaveTheirOwnDraft() throws {
        let directory = makeDirectory()
        defer { try? FileManager.default.removeItem(at: directory) }
        let drafts = recovery(scope(), keys: InMemoryDraftKeyStore(), directory: directory, clock: clock(start))

        var other = content
        other.body = "Autre"
        let newDraft = try drafts.save(content: content, noticeId: nil, revision: nil, dirty: true, routeId: nil)
        let existing = try drafts.save(content: other, noticeId: "n-1", revision: 3, dirty: false, routeId: "n-1")

        #expect(drafts.load(routeId: nil) == newDraft)
        #expect(drafts.load(routeId: "n-1") == existing)
        #expect(existing.noticeId == "n-1" && existing.revision == 3 && !existing.dirty)
        #expect(drafts.load(routeId: "n-2") == nil)

        drafts.clear(routeId: nil)
        #expect(drafts.load(routeId: nil) == nil)
        #expect(drafts.load(routeId: "n-1") == existing)

        let replaced = try drafts.save(content: content, noticeId: "n-1", revision: 4, dirty: true, routeId: "n-1")
        #expect(drafts.load(routeId: "n-1") == replaced)
    }

    @Test func theKeychainItemIsAfterFirstUnlockThisDeviceOnlyUnderTheDraftsService() throws {
        #expect(KeychainDraftKeyStore.defaultService == "com.manbitna.app.drafts")
        let service = uniqueService()
        let keys = KeychainDraftKeyStore(service: service)
        let directory = makeDirectory()
        defer {
            try? DraftRecovery.clearSession(session: session, keys: keys, directory: directory)
            try? FileManager.default.removeItem(at: directory)
        }
        try recovery(scope(), keys: keys, directory: directory, clock: clock(start))
            .save(content: content, noticeId: nil, revision: nil, dirty: false, routeId: nil)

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

    // MARK: Expiry

    @Test func aDraftExpiresTwentyFourHoursAfterItWasSaved() throws {
        let directory = makeDirectory()
        defer { try? FileManager.default.removeItem(at: directory) }
        let time = clock(start)
        let drafts = recovery(scope(), keys: InMemoryDraftKeyStore(), directory: directory, clock: time)
        let saved = try drafts.save(content: content, noticeId: nil, revision: nil, dirty: true, routeId: nil)

        time.withLock { $0 = start.addingTimeInterval(24 * 3600 - 1) }
        #expect(drafts.load(routeId: nil) == saved)

        time.withLock { $0 = start.addingTimeInterval(24 * 3600) }
        #expect(drafts.load(routeId: nil) == nil)
        #expect(files(in: directory).isEmpty, "an expired draft is deleted")

        // Saving again restarts the clock from the new save.
        time.withLock { $0 = start.addingTimeInterval(30 * 3600) }
        let renewed = try drafts.save(content: content, noticeId: nil, revision: nil, dirty: true, routeId: nil)
        time.withLock { $0 = start.addingTimeInterval(50 * 3600) }
        #expect(drafts.load(routeId: nil) == renewed)
    }

    // MARK: Scope

    @Test func anotherSessionSchoolOrMembershipCannotReadTheDraft() throws {
        let directory = makeDirectory()
        defer { try? FileManager.default.removeItem(at: directory) }
        let keys = InMemoryDraftKeyStore()
        let time = clock(start)
        let mine = recovery(scope(), keys: keys, directory: directory, clock: time)
        let saved = try mine.save(content: content, noticeId: nil, revision: nil, dirty: true, routeId: nil)

        for other in [
            scope(session: "session-token-b"),
            scope(school: "school-b"),
            scope(membership: "membership-b"),
        ] {
            #expect(recovery(other, keys: keys, directory: directory, clock: time).load(routeId: nil) == nil)
        }

        // Even with the file copied into another scope's folder, its key and authenticated data differ.
        let source = mine.fileURL(nil)
        let intruder = recovery(scope(membership: "membership-b"), keys: keys, directory: directory, clock: time)
        try intruder.save(content: content, noticeId: nil, revision: nil, dirty: false, routeId: nil)
        let destination = intruder.fileURL(nil)
        try FileManager.default.removeItem(at: destination)
        try FileManager.default.copyItem(at: source, to: destination)
        #expect(intruder.load(routeId: nil) == nil)

        #expect(mine.load(routeId: nil) == saved)
    }

    @Test func aFileMovedToAnotherSlotOfTheSameScopeIsRefused() throws {
        let directory = makeDirectory()
        defer { try? FileManager.default.removeItem(at: directory) }
        let drafts = recovery(scope(), keys: InMemoryDraftKeyStore(), directory: directory, clock: clock(start))
        try drafts.save(content: content, noticeId: nil, revision: nil, dirty: true, routeId: nil)
        try drafts.save(content: content, noticeId: "n-1", revision: 1, dirty: false, routeId: "n-1")
        #expect(files(in: directory).count == 2)
        try FileManager.default.removeItem(at: drafts.fileURL("n-1"))
        try FileManager.default.copyItem(at: drafts.fileURL(nil), to: drafts.fileURL("n-1"))
        #expect(drafts.load(routeId: "n-1") == nil)
        #expect(drafts.load(routeId: nil)?.content == content)
    }

    @Test func theScopeComesFromTheNavigationScope() throws {
        let navigation = navigationScope(session: session, schoolId: "school-a", membershipId: "membership-a", role: "teacher")
        let parsed = try #require(DraftScope(navigationScope: navigation))
        #expect(parsed == scope())
        #expect(parsed.sessionDigest == SHA256.hash(data: Data(session.utf8)).map { String(format: "%02x", $0) }.joined())
        #expect(DraftScope(navigationScope: "digest/school") == nil)
    }

    // MARK: Fail closed

    @Test func anAlteredFileReadsAsNoDraftAndIsRemoved() throws {
        let directory = makeDirectory()
        defer { try? FileManager.default.removeItem(at: directory) }
        let drafts = recovery(scope(), keys: InMemoryDraftKeyStore(), directory: directory, clock: clock(start))

        for alteration in [
            { (data: inout Data) in data[data.count / 2] ^= 0x01 },
            { (data: inout Data) in data[data.count - 1] ^= 0x80 },
            { (data: inout Data) in data[1] ^= 0x01 },
            { (data: inout Data) in data[0] = 2 },
            { (data: inout Data) in data.removeLast(3) },
            { (data: inout Data) in data = Data() },
        ] as [(inout Data) -> Void] {
            try drafts.save(content: content, noticeId: nil, revision: nil, dirty: true, routeId: nil)
            let url = try #require(files(in: directory).first)
            var data = try Data(contentsOf: url)
            alteration(&data)
            try data.write(to: url)
            #expect(drafts.load(routeId: nil) == nil)
            #expect(files(in: directory).isEmpty)
        }
    }

    @Test func aLostKeyReadsAsNoDraft() throws {
        let directory = makeDirectory()
        defer { try? FileManager.default.removeItem(at: directory) }
        let keys = InMemoryDraftKeyStore()
        let drafts = recovery(scope(), keys: keys, directory: directory, clock: clock(start))
        try drafts.save(content: content, noticeId: nil, revision: nil, dirty: true, routeId: nil)

        try keys.deleteKeys(withAccountPrefix: "")
        #expect(drafts.load(routeId: nil) == nil)

        try drafts.save(content: content, noticeId: nil, revision: nil, dirty: true, routeId: nil)
        #expect(drafts.load(routeId: nil)?.content == content, "a new key is made on the next save")
    }

    @Test func anUnavailableKeychainKeepsTheFileForLater() throws {
        struct LockedKeys: DraftKeyStoring {
            func key(for account: String, creating: Bool) throws -> SymmetricKey? { throw SessionStoreError.keychain(errSecInteractionNotAllowed) }
            func deleteKeys(withAccountPrefix prefix: String) throws {}
        }
        let directory = makeDirectory()
        defer { try? FileManager.default.removeItem(at: directory) }
        let keys = InMemoryDraftKeyStore()
        let target = scope()
        let time = clock(start)
        try recovery(target, keys: keys, directory: directory, clock: time)
            .save(content: content, noticeId: nil, revision: nil, dirty: true, routeId: nil)

        #expect(recovery(target, keys: LockedKeys(), directory: directory, clock: time).load(routeId: nil) == nil)
        #expect(files(in: directory).count == 1)
        #expect(recovery(target, keys: keys, directory: directory, clock: time).load(routeId: nil)?.content == content)
    }

    // MARK: Sign-out

    @Test func signOutRemovesEveryDraftAndKeyOfTheSessionOnly() throws {
        let service = uniqueService()
        let keys = KeychainDraftKeyStore(service: service)
        let directory = makeDirectory()
        let time = clock(start)
        defer {
            try? DraftRecovery.clearSession(session: "session-token-b", keys: keys, directory: directory)
            try? FileManager.default.removeItem(at: directory)
        }
        let mineA = recovery(scope(), keys: keys, directory: directory, clock: time)
        let mineB = recovery(scope(membership: "membership-b"), keys: keys, directory: directory, clock: time)
        let theirs = recovery(scope(session: "session-token-b"), keys: keys, directory: directory, clock: time)
        for drafts in [mineA, mineB, theirs] {
            try drafts.save(content: content, noticeId: nil, revision: nil, dirty: true, routeId: nil)
        }

        try DraftRecovery.clearSession(session: session, keys: keys, directory: directory)

        #expect(mineA.load(routeId: nil) == nil)
        #expect(mineB.load(routeId: nil) == nil)
        #expect(theirs.load(routeId: nil)?.content == content)
        #expect(files(in: directory).count == 1)
        #expect(try keys.key(for: scope().keyAccount, creating: false) == nil)
        #expect(try keys.key(for: scope(session: "session-token-b").keyAccount, creating: false) != nil)
    }

    @Test func clearingOneScopeLeavesTheOthers() throws {
        let directory = makeDirectory()
        defer { try? FileManager.default.removeItem(at: directory) }
        let keys = InMemoryDraftKeyStore()
        let time = clock(start)
        let a = recovery(scope(), keys: keys, directory: directory, clock: time)
        let b = recovery(scope(membership: "membership-b"), keys: keys, directory: directory, clock: time)
        try a.save(content: content, noticeId: nil, revision: nil, dirty: true, routeId: nil)
        try b.save(content: content, noticeId: nil, revision: nil, dirty: true, routeId: nil)
        try a.clearScope()
        #expect(a.load(routeId: nil) == nil)
        #expect(b.load(routeId: nil)?.content == content)
    }

    // MARK: Content

    @Test func theContentReadsAndWritesTheContractShape() throws {
        let json = """
        {"body":"Hello","selection":{"mode":"all_guardians","staffMembershipIds":["a"],"groupRecipients":null},\
        "flags":{"important":false,"requestAcknowledgement":true,"pinUntil":null}}
        """
        let decoded = try JSONDecoder().decode(NoticeDraftContent.self, from: Data(json.utf8))
        #expect(decoded.selection.mode == .allGuardians)
        #expect(decoded.selection.staffMembershipIds == ["a"])
        #expect(decoded.selection.groupIds == nil && decoded.selection.groupRecipients == nil)
        #expect(decoded.flags.requestAcknowledgement && decoded.flags.pinUntil == nil)

        let encoded = try JSONSerialization.jsonObject(with: JSONEncoder().encode(content)) as? [String: Any]
        let selection = encoded?["selection"] as? [String: Any]
        #expect(selection?["mode"] as? String == "groups")
        #expect(selection?["groupRecipients"] as? String == "guardians")
        #expect((encoded?["flags"] as? [String: Any])?["pinUntil"] as? String == "2027-01-31")
        #expect(throws: DecodingError.self) {
            try JSONDecoder().decode(NoticeDraftContent.self, from: Data(#"{"body":"x","selection":{"mode":"nobody"},"flags":{"important":false,"requestAcknowledgement":false}}"#.utf8))
        }
    }
}
