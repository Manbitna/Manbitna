import Foundation
import Testing
@testable import Manbitna

/// Port of the offline-identity rules of Android `OfflineIdentity` and
/// `ContextViewModelOfflineTest` (015 FR-030, FR-031; 017 research R5, FR-010).
struct VerifiedContextTests {
    private let start = Date(timeIntervalSince1970: 1_800_000_000)
    private let clock = Clock()

    private final class Clock: @unchecked Sendable {
        private let lock = NSLock()
        private var current = Date(timeIntervalSince1970: 1_800_000_000)
        var now: Date {
            get { lock.withLock { current } }
            set { lock.withLock { current = newValue } }
        }
    }

    private let school = VerifiedSchool(
        name: "مدرسة السدر", nameLatin: "Sidr School", logoReference: "https://example.test/logo.svg",
        paletteId: "sidr", styleId: nil, typeface: "readex_pro", digitSystem: "arab",
        monthNames: "maghreb", calendarDisplay: "gregorian", timezone: "Africa/Algiers", language: "ar"
    )

    private func makeRoot() -> URL {
        FileManager.default.temporaryDirectory.appendingPathComponent("mb-context-\(UUID().uuidString)", isDirectory: true)
    }

    private func makeStore(root: URL) -> VerifiedContextStore {
        let clock = clock
        return VerifiedContextStore(root: root, now: { clock.now })
    }

    private func context(
        account: String = "account:a1", school schoolId: String = "school-sidr",
        membership: String = "m-teacher", role: String = "teacher", token: String = "tok-1",
        home: Data? = nil
    ) -> VerifiedContext {
        VerifiedContext(
            accountId: account, schoolId: schoolId, membershipId: membership, role: role,
            permissions: ["contact_visibility"], school: school, verifiedAt: start,
            homeSnapshot: home, sessionFingerprint: tokenFingerprint(token)
        )
    }

    // MARK: eligibility

    @Test func usableWithinSeventyTwoHoursOfTheSameSession() async throws {
        let root = makeRoot(); defer { try? FileManager.default.removeItem(at: root) }
        let store = makeStore(root: root)
        let c = context(home: Data(#"{"role":"teacher","sections":[]}"#.utf8))
        try await store.save(c)

        clock.now = start.addingTimeInterval(3600)
        #expect(await store.usableContext(for: c.owner, sessionFingerprint: tokenFingerprint("tok-1")) == c)

        clock.now = start.addingTimeInterval(offlineRetention)
        #expect(await store.usableContext(for: c.owner, sessionFingerprint: tokenFingerprint("tok-1")) == c,
                "exactly 72 h is still usable")
    }

    @Test func notUsableAfterSeventyTwoHours() async throws {
        let root = makeRoot(); defer { try? FileManager.default.removeItem(at: root) }
        let store = makeStore(root: root)
        let c = context()
        try await store.save(c)

        clock.now = start.addingTimeInterval(offlineRetention + 1)
        #expect(await store.usableContext(for: c.owner, sessionFingerprint: tokenFingerprint("tok-1")) == nil)
        #expect(await store.usableContexts(accountId: c.accountId, sessionFingerprint: tokenFingerprint("tok-1")).isEmpty)
    }

    @Test func notUsableWhenTheClockIsBeforeVerification() async throws {
        let root = makeRoot(); defer { try? FileManager.default.removeItem(at: root) }
        let store = makeStore(root: root)
        let c = context()
        try await store.save(c)

        clock.now = start.addingTimeInterval(-1)
        #expect(await store.usableContext(for: c.owner, sessionFingerprint: tokenFingerprint("tok-1")) == nil)
    }

    @Test func aCopyVerifiedForAnotherSessionIsNeverUsed() async throws {
        let root = makeRoot(); defer { try? FileManager.default.removeItem(at: root) }
        let store = makeStore(root: root)
        let c = context(token: "tok-a")
        try await store.save(c)

        #expect(await store.usableContext(for: c.owner, sessionFingerprint: tokenFingerprint("tok-b")) == nil)
        #expect(await store.usableContext(for: c.owner, sessionFingerprint: tokenFingerprint("tok-a")) == c)
    }

    @Test func theFileHoldsNoTokenOnlyItsFingerprint() async throws {
        let root = makeRoot(); defer { try? FileManager.default.removeItem(at: root) }
        let store = makeStore(root: root)
        try await store.save(context(token: "secret-token-value"))

        let files = try #require(FileManager.default.enumerator(at: root, includingPropertiesForKeys: nil))
            .compactMap { $0 as? URL }.filter { $0.pathExtension == "json" }
        let text = try String(contentsOf: #require(files.first), encoding: .utf8)
        #expect(!text.contains("secret-token-value"))
        #expect(text.contains(tokenFingerprint("secret-token-value")))
    }

    // MARK: replacing and the home snapshot

    @Test func theSchoolConfirmingAgainReplacesTheContextAndKeepsTheHome() async throws {
        let root = makeRoot(); defer { try? FileManager.default.removeItem(at: root) }
        let store = makeStore(root: root)
        let home = Data(#"{"role":"teacher","sections":[]}"#.utf8)
        try await store.save(context(home: home))

        clock.now = start.addingTimeInterval(10 * 3600)
        var again = context()
        again.verifiedAt = clock.now
        again.permissions = []
        try await store.save(again)

        let read = try #require(await store.usableContext(for: again.owner, sessionFingerprint: tokenFingerprint("tok-1")))
        #expect(read.permissions.isEmpty, "a permission the school no longer confirms is gone")
        #expect(read.verifiedAt == clock.now)
        #expect(read.homeSnapshot == home)
    }

    @Test func aChangedRoleDropsTheOldHome() async throws {
        let root = makeRoot(); defer { try? FileManager.default.removeItem(at: root) }
        let store = makeStore(root: root)
        try await store.save(context(home: Data("{}".utf8)))
        try await store.save(context(role: "administrator"))

        let read = try #require(await store.usableContext(
            for: ContextOwner(accountId: "account:a1", schoolId: "school-sidr", membershipId: "m-teacher"),
            sessionFingerprint: tokenFingerprint("tok-1")))
        #expect(read.role == "administrator")
        #expect(read.homeSnapshot == nil)
    }

    @Test func updatingTheHomeKeepsVerifiedAtAndNeedsAUsableContext() async throws {
        let root = makeRoot(); defer { try? FileManager.default.removeItem(at: root) }
        let store = makeStore(root: root)
        let c = context()
        try await store.save(c)
        let fp = tokenFingerprint("tok-1")

        clock.now = start.addingTimeInterval(3600)
        let home = Data(#"{"sections":[1]}"#.utf8)
        #expect(try await store.updateHomeSnapshot(home, for: c.owner, sessionFingerprint: fp))
        let read = try #require(await store.usableContext(for: c.owner, sessionFingerprint: fp))
        #expect(read.homeSnapshot == home)
        #expect(read.verifiedAt == start, "a home does not re-confirm the permissions")

        #expect(try await store.updateHomeSnapshot(home, for: c.owner, sessionFingerprint: tokenFingerprint("tok-b")) == false)
        clock.now = start.addingTimeInterval(offlineRetention + 1)
        #expect(try await store.updateHomeSnapshot(Data("{}".utf8), for: c.owner, sessionFingerprint: fp) == false)
    }

    // MARK: isolation

    @Test func twoAccountsNeverSeeEachOthersContext() async throws {
        let root = makeRoot(); defer { try? FileManager.default.removeItem(at: root) }
        let store = makeStore(root: root)
        let a = context(account: "account:a1")
        var b = context(account: "account:b2", token: "tok-2")
        b.permissions = []
        try await store.save(a)
        try await store.save(b)

        #expect(await store.usableContext(for: a.owner, sessionFingerprint: tokenFingerprint("tok-1")) == a)
        #expect(await store.usableContext(for: b.owner, sessionFingerprint: tokenFingerprint("tok-2")) == b)
        #expect(await store.usableContext(for: ContextOwner(accountId: "account:b2", schoolId: a.schoolId, membershipId: a.membershipId),
                                          sessionFingerprint: tokenFingerprint("tok-2")) == b)
        #expect(await store.usableContexts(accountId: "account:a1", sessionFingerprint: tokenFingerprint("tok-1")) == [a])

        try await store.removeAll(accountId: "account:a1")
        #expect(await store.usableContext(for: a.owner, sessionFingerprint: tokenFingerprint("tok-1")) == nil)
        #expect(await store.usableContext(for: b.owner, sessionFingerprint: tokenFingerprint("tok-2")) == b)
    }

    @Test func twoSchoolsAndTwoMembershipsAreKeptApart() async throws {
        let root = makeRoot(); defer { try? FileManager.default.removeItem(at: root) }
        let store = makeStore(root: root)
        let fp = tokenFingerprint("tok-1")
        let sidr = context(school: "school-sidr", membership: "m-1", role: "teacher")
        let nakhil = context(school: "school-nakhil", membership: "m-2", role: "guardian")
        let sameSchoolOther = context(school: "school-sidr", membership: "m-3", role: "guardian")
        for c in [sidr, nakhil, sameSchoolOther] { try await store.save(c) }

        #expect(await store.usableContext(for: sidr.owner, sessionFingerprint: fp) == sidr)
        #expect(await store.usableContext(for: nakhil.owner, sessionFingerprint: fp) == nakhil)
        #expect(await store.usableContext(for: sameSchoolOther.owner, sessionFingerprint: fp) == sameSchoolOther)
        #expect(await store.usableContext(
            for: ContextOwner(accountId: "account:a1", schoolId: "school-nakhil", membershipId: "m-1"),
            sessionFingerprint: fp) == nil, "a membership id is only read under its own school")
        #expect(await store.usableContexts(accountId: "account:a1", sessionFingerprint: fp).count == 3)

        try await store.remove(nakhil.owner)
        #expect(await store.usableContext(for: nakhil.owner, sessionFingerprint: fp) == nil)
        #expect(await store.usableContext(for: sidr.owner, sessionFingerprint: fp) == sidr)
        #expect(await store.usableContext(for: sameSchoolOther.owner, sessionFingerprint: fp) == sameSchoolOther)
    }

    @Test func identifiersCannotEscapeTheirFolder() async throws {
        let root = makeRoot(); defer { try? FileManager.default.removeItem(at: root) }
        let store = makeStore(root: root)
        let sneaky = context(account: "../../outside", school: "..", membership: "a/b")
        try await store.save(sneaky)

        #expect(await store.usableContext(for: sneaky.owner, sessionFingerprint: tokenFingerprint("tok-1")) == sneaky)
        let parent = root.deletingLastPathComponent()
        #expect(!FileManager.default.fileExists(atPath: parent.appendingPathComponent("outside").path))
    }

    @Test func aFileCopiedUnderAnotherOwnerIsNotRead() async throws {
        let root = makeRoot(); defer { try? FileManager.default.removeItem(at: root) }
        let store = makeStore(root: root)
        let a = context(account: "account:a1")
        try await store.save(a)
        let b = ContextOwner(accountId: "account:b2", schoolId: a.schoolId, membershipId: a.membershipId)

        let source = try #require(FileManager.default.enumerator(at: root, includingPropertiesForKeys: nil))
            .compactMap { $0 as? URL }.first { $0.pathExtension == "json" }
        let from = try #require(source)
        let toDirectory = root.appendingPathComponent("account%3Ab2/school-sidr", isDirectory: true)
        try FileManager.default.createDirectory(at: toDirectory, withIntermediateDirectories: true)
        try FileManager.default.copyItem(at: from, to: toDirectory.appendingPathComponent("m-teacher.json"))

        #expect(await store.usableContext(for: b, sessionFingerprint: tokenFingerprint("tok-1")) == nil)
    }

    // MARK: deletion

    @Test func endedMembershipsAreDeletedWhenTheSchoolReportsWhatIsHeld() async throws {
        let root = makeRoot(); defer { try? FileManager.default.removeItem(at: root) }
        let store = makeStore(root: root)
        let fp = tokenFingerprint("tok-1")
        let kept = context(membership: "m-1")
        let ended = context(school: "school-nakhil", membership: "m-2", role: "guardian")
        let other = context(account: "account:b2", membership: "m-2")
        for c in [kept, ended, other] { try await store.save(c) }

        let removed = try await store.removeEnded(accountId: "account:a1", held: ["m-1"])
        #expect(removed == [ended.owner])
        #expect(await store.usableContext(for: ended.owner, sessionFingerprint: fp) == nil)
        #expect(await store.usableContext(for: kept.owner, sessionFingerprint: fp) == kept)
        #expect(await store.usableContext(for: other.owner, sessionFingerprint: fp) == other, "another account is untouched")
    }

    @Test func explicitSignOutDeletesOneOwnersFilesAndRemoveAllClearsEverything() async throws {
        let root = makeRoot(); defer { try? FileManager.default.removeItem(at: root) }
        let store = makeStore(root: root)
        let a = context(account: "account:a1")
        let b = context(account: "account:b2")
        try await store.save(a)
        try await store.save(b)

        try await store.removeAll(accountId: "account:a1")
        try await store.removeAll(accountId: "account:a1") // nothing left: still succeeds
        #expect(await store.usableContext(for: a.owner, sessionFingerprint: tokenFingerprint("tok-1")) == nil)

        try await store.removeAll()
        #expect(await store.usableContext(for: b.owner, sessionFingerprint: tokenFingerprint("tok-1")) == nil)
        #expect(!FileManager.default.fileExists(atPath: root.path))
    }

    @Test func anUnreadableFileIsAbsentNotGuessedAt() async throws {
        let root = makeRoot(); defer { try? FileManager.default.removeItem(at: root) }
        let store = makeStore(root: root)
        let c = context()
        try await store.save(c)
        let file = try #require(FileManager.default.enumerator(at: root, includingPropertiesForKeys: nil))
            .compactMap { $0 as? URL }.first { $0.pathExtension == "json" }
        try Data("not json".utf8).write(to: #require(file))

        #expect(await store.usableContext(for: c.owner, sessionFingerprint: tokenFingerprint("tok-1")) == nil)
        #expect(!FileManager.default.fileExists(atPath: try #require(file).path))
    }

    // MARK: contact, rest days and person (017 T086)

    @Test func theSchoolPhoneRestDaysAndPersonSurviveTheFile() async throws {
        let root = makeRoot(); defer { try? FileManager.default.removeItem(at: root) }
        let store = makeStore(root: root)
        var c = context()
        c.school.contactPhone = "+213 21 00 00 00"
        c.school.weekendDays = [5, 6]
        c.personName = "أمينة بن علي"
        c.formOfAddress = "f"
        try await store.save(c)

        let read = try #require(await store.usableContext(for: c.owner, sessionFingerprint: tokenFingerprint("tok-1")))
        #expect(read == c)
    }

    @Test func aSnapshotSavedByAnOlderAppVersionStillDecodes() async throws {
        let root = makeRoot(); defer { try? FileManager.default.removeItem(at: root) }
        let store = makeStore(root: root)
        var c = context(home: Data(#"{"role":"teacher","sections":[]}"#.utf8))
        c.school.contactPhone = "0550 00 00 00"
        c.school.weekendDays = [5, 6]
        c.personName = "أمينة بن علي"
        c.formOfAddress = "f"
        try await store.save(c)

        // The file as an app version without these fields wrote it.
        let found = FileManager.default.enumerator(at: root, includingPropertiesForKeys: nil)?
            .compactMap { $0 as? URL }.first { $0.pathExtension == "json" }
        let file = try #require(found)
        let original = try JSONSerialization.jsonObject(with: Data(contentsOf: file))
        var json = try #require(original as? [String: Any])
        var stored = try #require(json["context"] as? [String: Any])
        var school = try #require(stored["school"] as? [String: Any])
        for key in ["contactPhone", "weekendDays"] { school.removeValue(forKey: key) }
        for key in ["personName", "formOfAddress"] { stored.removeValue(forKey: key) }
        stored["school"] = school
        json["context"] = stored
        try JSONSerialization.data(withJSONObject: json).write(to: file)

        let read = try #require(await store.usableContext(for: c.owner, sessionFingerprint: tokenFingerprint("tok-1")))
        #expect(read.school.contactPhone == nil)
        #expect(read.school.weekendDays == nil)
        #expect(read.personName == nil)
        #expect(read.formOfAddress == nil)
        #expect(read.school.name == c.school.name)
        #expect(read.homeSnapshot == c.homeSnapshot, "the rest of the copy is kept")
    }

    @Test func onlyARealNumberIsDialledAndItIsNormalised() {
        #expect(SchoolContact.dialTarget("+213 (21) 00-00-00") == "+21321000000")
        #expect(SchoolContact.dialTarget("٠٥٥٠ ١٢ ٣٤ ٥٦") == "0550123456")
        #expect(SchoolContact.dialTarget("۰۵۵۰۱۲۳۴۵۶") == "0550123456")
        #expect(SchoolContact.dialTarget("05+50 12") == "055012", "a plus is kept only at the start")
        #expect(SchoolContact.dialTarget("1234") == nil, "fewer than five digits is not a phone number")
        #expect(SchoolContact.dialTarget("   ") == nil)
        #expect(SchoolContact.dialTarget(nil) == nil)
        #expect(SchoolContact.dialURL("021 00 00 00")?.absoluteString == "tel:021000000")
    }

    // MARK: storage attributes

    @Test func theRootIsExcludedFromBackup() async throws {
        let root = makeRoot(); defer { try? FileManager.default.removeItem(at: root) }
        let store = makeStore(root: root)
        try await store.save(context())

        let values = try root.resourceValues(forKeys: [.isExcludedFromBackupKey])
        #expect(values.isExcludedFromBackup == true)
    }

    // MARK: owner key and preferences

    @Test func accountKeyNeverComesFromAnEmailAndFallsBackToTheSession() {
        #expect(offlineAccountKey(accountId: "a1", sessionFingerprint: "fp") == "account:a1")
        #expect(offlineAccountKey(accountId: nil, sessionFingerprint: "fp") == "session:fp")
        #expect(offlineAccountKey(accountId: "", sessionFingerprint: "fp") == "session:fp")
    }

    @Test func scopeKeyNamesAccountSchoolMembershipAndRole() {
        let scope = context().scope
        #expect(scope == OfflineScope(accountKey: "account:a1", schoolId: "school-sidr", membershipId: "m-teacher", role: "teacher"))
        #expect(scope.key == "account:a1/school-sidr/m-teacher/teacher")
        #expect(scope != context(role: "guardian").scope)
    }

    @Test func lastContextIsKeptInItsOwnDefaultsSuite() throws {
        let suite = "com.manbitna.tests.context.\(UUID().uuidString)"
        let defaults = try #require(UserDefaults(suiteName: suite))
        defer { defaults.removePersistentDomain(forName: suite) }
        let preference = LastContextPreference(defaults: defaults)

        #expect(preference.value == nil)
        preference.value = LastContext(schoolId: "school-sidr", membershipId: "m-1")
        #expect(LastContextPreference(defaults: defaults).value == LastContext(schoolId: "school-sidr", membershipId: "m-1"))
        preference.value = nil
        #expect(preference.value == nil)
    }
}
