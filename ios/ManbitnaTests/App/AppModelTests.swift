import Foundation
import Testing
@testable import Manbitna

/// A scripted school: what `/me`, the contexts, the home and sign-out answer, and what was asked.
final class StubAccountService: AccountService, @unchecked Sendable {
    private let lock = NSLock()
    private var _me: Result<AccountProfile, APIError> = .failure(.transport(.offline))
    private var _contexts: [String: Result<ContextSnapshot, APIError>] = [:]
    private var _home: Result<Data, APIError> = .failure(.transport(.offline))
    private var _signOut: Result<Void, APIError> = .success(())
    private var _preferences: Result<AccountProfile, APIError> = .failure(.transport(.offline))
    private var _calls: [String] = []

    var me: Result<AccountProfile, APIError> {
        get { lock.withLock { _me } }
        set { lock.withLock { _me = newValue } }
    }
    var home: Result<Data, APIError> {
        get { lock.withLock { _home } }
        set { lock.withLock { _home = newValue } }
    }
    var signOutResult: Result<Void, APIError> {
        get { lock.withLock { _signOut } }
        set { lock.withLock { _signOut = newValue } }
    }
    var preferencesResult: Result<AccountProfile, APIError> {
        get { lock.withLock { _preferences } }
        set { lock.withLock { _preferences = newValue } }
    }
    var calls: [String] { lock.withLock { _calls } }

    func setContext(_ membershipId: String, _ result: Result<ContextSnapshot, APIError>) {
        lock.withLock { _contexts[membershipId] = result }
    }

    private func record(_ call: String) { lock.withLock { _calls.append(call) } }

    func requestCode(email: String) async throws(APIError) -> Int { 60 }
    func verifyCode(email: String, code: String, deviceLabel: String) async throws(APIError) -> SignInResult {
        throw .transport(.offline)
    }
    func acceptInvitation(token: String, deviceLabel: String) async throws(APIError) -> SignInResult {
        throw .transport(.offline)
    }

    func me() async throws(APIError) -> AccountProfile {
        record("me")
        return try lock.withLock { _me }.get()
    }

    func updatePreferences(language: LanguageChange, appearance: MbAppearance?) async throws(APIError) -> AccountProfile {
        record("preferences")
        return try lock.withLock { _preferences }.get()
    }

    func context(membershipId: String) async throws(APIError) -> ContextSnapshot {
        record("context:\(membershipId)")
        let result = lock.withLock { _contexts[membershipId] } ?? .failure(.problem(APIProblem(status: 403, code: "forbidden", title: "", errors: nil)))
        return try result.get()
    }

    func home(membershipId: String) async throws(APIError) -> Data {
        record("home:\(membershipId)")
        return try lock.withLock { _home }.get()
    }

    func signOut(everywhere: Bool) async throws(APIError) {
        record(everywhere ? "signOutAll" : "signOut")
        try lock.withLock { _signOut }.get()
    }
}

/// The account lifecycle (research R4, R5, R10, R14; 015 FR-030, FR-037): who is signed in, which school
/// and role is open, which language shows, and what survives a failure.
@MainActor
struct AppModelTests {
    private final class Clock: @unchecked Sendable {
        private let lock = NSLock()
        private var current = Date(timeIntervalSince1970: 1_800_000_000)
        var now: Date {
            get { lock.withLock { current } }
            set { lock.withLock { current = newValue } }
        }
    }

    private static let sidrTeacher = "m-sidr-teacher"
    private static let sidrGuardian = "m-sidr-guardian"
    private static let nourTeacher = "m-nour-teacher"

    /// Everything one model needs, so a second model can share the phone's storage.
    @MainActor private struct Phone {
        let service = StubAccountService()
        let sessions = InMemorySessionStore()
        let clock = Clock()
        let root = FileManager.default.temporaryDirectory.appendingPathComponent("mb-appmodel-\(UUID().uuidString)", isDirectory: true)
        let suite = "mb-appmodel-\(UUID().uuidString)"

        func model(override: AppLanguage? = nil) -> AppModel {
            let defaults = UserDefaults(suiteName: suite)!
            let clock = clock
            return AppModel(
                sessions: sessions, contexts: VerifiedContextStore(root: root, now: { clock.now }),
                preferences: AppPreferences(defaults: defaults), lastContext: LastContextPreference(defaults: defaults),
                service: service, languageOverride: override, reinstallWipe: { false }, now: { clock.now }
            )
        }

        func contexts() -> VerifiedContextStore {
            let clock = clock
            return VerifiedContextStore(root: root, now: { clock.now })
        }

        func cleanUp() {
            try? FileManager.default.removeItem(at: root)
            UserDefaults(suiteName: suite)?.removePersistentDomain(forName: suite)
        }
    }

    private static func school(_ name: String, language: String = "ar", palette: String = "sidr") -> VerifiedSchool {
        VerifiedSchool(
            name: name, nameLatin: nil, logoReference: nil, paletteId: palette, styleId: nil, typeface: "",
            digitSystem: "arab", monthNames: "maghreb", calendarDisplay: "gregorian", timezone: "Africa/Algiers", language: language
        )
    }

    private static func membership(_ id: String, school: String, schoolId: String, role: String) -> MembershipItem {
        MembershipItem(id: id, schoolId: schoolId, schoolName: school, role: role, personName: "أمينة بن علي", paletteId: "sidr")
    }

    private static func profile(
        _ memberships: [MembershipItem], language: AppLanguage? = nil, appearance: MbAppearance = .system
    ) -> AccountProfile {
        AccountProfile(accountId: "acc-1", email: "amina@example.test", preferredLanguage: language, appearance: appearance, memberships: memberships)
    }

    private static func snapshot(_ item: MembershipItem, language: String = "ar") -> ContextSnapshot {
        ContextSnapshot(
            membershipId: item.id, schoolId: item.schoolId, role: item.role, permissions: ["contact_visibility"],
            personName: item.personName, formOfAddress: "f", school: school(item.schoolName, language: language)
        )
    }

    private static let session = Session(token: "tok-1", expiresAt: Date(timeIntervalSince1970: 4_000_000_000), accountId: nil)

    private let sidrTeacherItem = membership(sidrTeacher, school: "مدرسة السدر", schoolId: "school-sidr", role: "teacher")
    private let sidrGuardianItem = membership(sidrGuardian, school: "مدرسة السدر", schoolId: "school-sidr", role: "guardian")
    private let nourTeacherItem = membership(nourTeacher, school: "مدرسة النور", schoolId: "school-nour", role: "teacher")

    private func prepare(_ phone: Phone, _ items: [MembershipItem], language: AppLanguage? = nil, schoolLanguage: String = "ar") {
        phone.service.me = .success(Self.profile(items, language: language))
        for item in items { phone.service.setContext(item.id, .success(Self.snapshot(item, language: schoolLanguage))) }
    }

    // MARK: effective language (015 FR-037, research R10)

    @Test func theEffectiveLanguageIsThePersonsThenTheSchoolsThenArabic() async {
        let phone = Phone(); defer { phone.cleanUp() }
        prepare(phone, [sidrTeacherItem], language: .fr, schoolLanguage: "en")
        let model = phone.model()
        await model.signIn(session: Self.session)
        #expect(model.phase == .inSchool)
        #expect(model.effectiveLanguage == .fr, "the person's preferred language wins")
        #expect(await model.credentials.language() == "fr", "and is what every request announces")

        let schoolDefault = Phone(); defer { schoolDefault.cleanUp() }
        prepare(schoolDefault, [sidrTeacherItem], language: nil, schoolLanguage: "en")
        let second = schoolDefault.model()
        await second.signIn(session: Self.session)
        #expect(second.effectiveLanguage == .en, "without a preference, the school's language")

        let none = Phone(); defer { none.cleanUp() }
        let signedOut = none.model()
        #expect(signedOut.effectiveLanguage == .ar, "outside a school, Arabic, never the phone's language")
    }

    @Test func theLaunchLanguageOnlyStandsInBeforeAnyPreferenceIsKnown() async {
        let phone = Phone(); defer { phone.cleanUp() }
        prepare(phone, [sidrTeacherItem], language: nil, schoolLanguage: "ar")
        let model = phone.model(override: .fr)
        #expect(model.effectiveLanguage == .fr, "a UI test starts in French")
        await model.signIn(session: Self.session)
        #expect(model.effectiveLanguage == .ar, "the school's language replaces it once known")
    }

    // MARK: operator access (053 T030)

    @Test func aSupportSessionSavesNothingAndLeavingReturnsToTheOperatorsOwn() async throws {
        let phone = Phone(); defer { phone.cleanUp() }
        phone.service.me = .success(Self.profile([]))
        let model = phone.model()
        await model.signIn(session: Self.session)
        phone.service.me = .success(Self.profile([sidrTeacherItem]))
        phone.service.setContext(Self.sidrTeacher, .success(Self.snapshot(sidrTeacherItem)))
        await model.enterSupport(token: "bound", membershipId: Self.sidrTeacher)
        #expect(model.inSupport && model.phase == .inSchool)
        #expect(try phone.sessions.load()?.token == "tok-1", "the phone keeps the operator's session only")
        #expect(await phone.contexts().usableContexts(accountId: model.accountKey!, sessionFingerprint: model.session!.fingerprint).isEmpty)

        // The school ends the access: the bound token is refused.
        phone.service.me = .success(Self.profile([]))
        await model.sessionRejected()
        await model.refresh()
        #expect(!model.inSupport && model.session?.token == "tok-1" && model.phase == .choosingContext)
    }

    // MARK: offline (015 FR-030, research R5)

    @Test func withoutTheSchoolTheStoredContextOfTheSameSessionOpens() async {
        let phone = Phone(); defer { phone.cleanUp() }
        prepare(phone, [sidrTeacherItem])
        let first = phone.model()
        await first.signIn(session: Self.session)
        let verified = first.context
        #expect(verified?.membershipId == Self.sidrTeacher)

        // A new launch with no connection: the school cannot be reached.
        phone.service.me = .failure(.transport(.offline))
        phone.clock.now = phone.clock.now.addingTimeInterval(3600)
        let second = phone.model()
        await second.launch()

        #expect(second.phase == .inSchool)
        #expect(second.isOffline)
        #expect(second.banner == .outage(.offline))
        #expect(second.context == verified, "the copy the school confirmed, unchanged")
        #expect(second.session != nil, "a network failure never signs anyone out")
        #expect(second.access?.allows(.Registers) == true)
        #expect(second.memberships.map(\.id) == [Self.sidrTeacher])
    }

    @Test func aCopyOlderThanSeventyTwoHoursAsksForARetryNeverForSignIn() async {
        let phone = Phone(); defer { phone.cleanUp() }
        prepare(phone, [sidrTeacherItem])
        await phone.model().signIn(session: Self.session)

        phone.service.me = .failure(.transport(.timeout))
        phone.clock.now = phone.clock.now.addingTimeInterval(offlineRetention + 1)
        let model = phone.model()
        await model.launch()
        #expect(model.phase == .unreachable(.timeout))
        #expect(model.session != nil)

        // The school answers again: the retry opens the school.
        phone.service.me = .success(Self.profile([sidrTeacherItem]))
        await model.refresh()
        #expect(model.phase == .inSchool)
        #expect(!model.isOffline)
    }

    @Test func aFirstStartWithNothingSavedAndNoConnectionOffersARetry() async {
        let phone = Phone(); defer { phone.cleanUp() }
        _ = try? phone.sessions.save(Self.session)
        phone.service.me = .failure(.problem(APIProblem(status: 503, code: "unavailable", title: "", errors: nil)))
        let model = phone.model()
        await model.launch()
        #expect(model.phase == .unreachable(.server))
        #expect(model.banner == nil)
    }

    // MARK: 401 (research R4)

    @Test func anEndedSessionReturnsToSignInAndKeepsWhatIsOnThePhone() async throws {
        let phone = Phone(); defer { phone.cleanUp() }
        prepare(phone, [sidrTeacherItem])
        let model = phone.model()
        await model.signIn(session: Self.session)
        let owner = try #require(model.context).owner

        phone.service.me = .failure(.unauthenticated)
        await model.refresh()

        #expect(model.phase == .signedOut)
        #expect(model.banner == .expired)
        #expect(try phone.sessions.load() == nil, "the token is removed")
        #expect(await model.credentials.bearerToken() == nil)
        let kept = await phone.contexts().usableContext(for: owner, sessionFingerprint: Self.session.fingerprint)
        #expect(kept != nil, "the verified context and offline work stay for the same account")
    }

    @Test func aRejectedRequestOnAnyScreenEndsTheSession() async {
        let phone = Phone(); defer { phone.cleanUp() }
        prepare(phone, [sidrTeacherItem])
        let model = phone.model()
        await model.signIn(session: Self.session)

        await model.credentials.sessionRejected()

        #expect(model.phase == .signedOut)
        #expect(model.session == nil)
        #expect(model.banner == .expired)
    }

    // MARK: the explicit switch (FR-008, research R14)

    @Test func severalRolesAreNeverChosenForThePerson() async {
        let phone = Phone(); defer { phone.cleanUp() }
        prepare(phone, [sidrTeacherItem, sidrGuardianItem, nourTeacherItem])
        let model = phone.model()
        await model.signIn(session: Self.session)

        #expect(model.phase == .choosingContext)
        #expect(model.context == nil)
        #expect(model.navigationScopeID == nil)
        #expect(!phone.service.calls.contains { $0.hasPrefix("context:") }, "no school was asked for")
    }

    @Test func aSwitchIsTheOnlyWayToAnotherSchoolAndChangesTheNavigationScope() async throws {
        let phone = Phone(); defer { phone.cleanUp() }
        prepare(phone, [sidrTeacherItem, sidrGuardianItem, nourTeacherItem])
        let model = phone.model()
        await model.signIn(session: Self.session)

        await model.switchContext(to: Self.sidrTeacher)
        let first = try #require(model.navigationScopeID)
        #expect(model.phase == .inSchool)
        #expect(model.context?.role == "teacher")

        // The same school, another role: another scope.
        await model.switchContext(to: Self.sidrGuardian)
        let second = try #require(model.navigationScopeID)
        #expect(second != first)
        #expect(model.context?.role == "guardian")
        #expect(model.access?.allows(.Registers) == false, "the guardian never gets the teacher's pages")

        // Another school.
        await model.switchContext(to: Self.nourTeacher)
        let third = try #require(model.navigationScopeID)
        #expect(Set([first, second, third]).count == 3)
        #expect(model.context?.schoolId == "school-nour")

        // Asking the school again never moves the person.
        await model.refresh()
        #expect(model.context?.membershipId == Self.nourTeacher)
        #expect(model.navigationScopeID == third)
    }

    @Test func aNewSessionNeverSharesANavigationScope() async throws {
        let phone = Phone(); defer { phone.cleanUp() }
        prepare(phone, [sidrTeacherItem])
        let model = phone.model()
        await model.signIn(session: Self.session)
        let before = try #require(model.navigationScopeID)

        await model.signIn(session: Session(token: "tok-2", expiresAt: Self.session.expiresAt, accountId: nil))
        let after = try #require(model.navigationScopeID)
        #expect(before != after)
    }

    @Test func theLastRoleReopensAndAnEndedOneFallsBackToTheChooser() async {
        let phone = Phone(); defer { phone.cleanUp() }
        prepare(phone, [sidrTeacherItem, nourTeacherItem])
        let model = phone.model()
        await model.signIn(session: Self.session)
        await model.switchContext(to: Self.nourTeacher)

        // The next launch opens the role the person last chose, without asking again.
        let relaunched = phone.model()
        await relaunched.launch()
        #expect(relaunched.phase == .inSchool)
        #expect(relaunched.context?.membershipId == Self.nourTeacher)

        // The school ends that role: one role is left, so it opens; with two left the person would choose.
        phone.service.setContext(Self.nourTeacher, .failure(.problem(APIProblem(status: 403, code: "membership_ended", title: "انتهى دورك", errors: nil))))
        await relaunched.refresh()
        #expect(relaunched.phase == .inSchool)
        #expect(relaunched.context?.membershipId == Self.sidrTeacher)
    }

    @Test func aSingleRoleOpensWithoutAsking() async {
        let phone = Phone(); defer { phone.cleanUp() }
        prepare(phone, [sidrTeacherItem])
        let model = phone.model()
        await model.signIn(session: Self.session)
        #expect(model.phase == .inSchool)
        #expect(model.context?.membershipId == Self.sidrTeacher)
        #expect(model.themePaletteId == "sidr", "the school's look in a school")
        await model.signOut()
        #expect(model.themePaletteId == nil, "ink outside a school")
    }

    @Test func aRefusedOnlyRoleAsksWithTheSchoolsOwnSentence() async {
        let phone = Phone(); defer { phone.cleanUp() }
        prepare(phone, [sidrTeacherItem])
        phone.service.setContext(Self.sidrTeacher, .failure(.problem(APIProblem(status: 403, code: "membership_ended", title: "انتهى دورك", errors: nil))))
        let model = phone.model()
        await model.signIn(session: Self.session)
        #expect(model.phase == .choosingContext)
        #expect(model.banner == .denied("انتهى دورك"))
        #expect(model.session != nil)
    }

    // MARK: sign out (R4)

    @Test func theHookCanCancelASignOut() async {
        let phone = Phone(); defer { phone.cleanUp() }
        prepare(phone, [sidrTeacherItem])
        let model = phone.model()
        await model.signIn(session: Self.session)
        model.beforeSignOut = { false }
        await model.signOut()
        #expect(model.phase == .inSchool)
        #expect(!phone.service.calls.contains("signOut"))

        model.beforeSignOut = { true }
        await model.signOut()
        #expect(model.phase == .signedOut)
        #expect(phone.service.calls.contains("signOut"))
        #expect((try? phone.sessions.load()) == nil)
    }

    @Test func anExplicitSignOutRemovesTheVerifiedContextButAnExpiryDoesNot() async throws {
        let phone = Phone(); defer { phone.cleanUp() }
        prepare(phone, [sidrTeacherItem])
        let model = phone.model()
        await model.signIn(session: Self.session)
        let owner = try #require(model.context).owner
        await model.signOut()
        let removed = await phone.contexts().usableContext(for: owner, sessionFingerprint: Self.session.fingerprint)
        #expect(removed == nil)
    }

    @Test func signingOutOfEveryDeviceTheSchoolCannotConfirmLeavesThePersonSignedIn() async {
        let phone = Phone(); defer { phone.cleanUp() }
        prepare(phone, [sidrTeacherItem])
        let model = phone.model()
        await model.signIn(session: Self.session)
        phone.service.signOutResult = .failure(.transport(.offline))

        await model.signOut(everywhere: true)
        #expect(model.phase == .inSchool)
        #expect(model.signOutEverywhereUnconfirmed)

        // This phone alone can still forget its credentials without a connection.
        await model.signOut(everywhere: false)
        #expect(model.phase == .signedOut)
    }

    // MARK: preferences (P05)

    @Test func appearanceIsSavedOnTheAccountAndAFailureChangesNothing() async {
        let phone = Phone(); defer { phone.cleanUp() }
        prepare(phone, [sidrTeacherItem])
        let model = phone.model()
        await model.signIn(session: Self.session)
        #expect(model.appearance == .system)

        phone.service.preferencesResult = .failure(.transport(.offline))
        #expect(await model.updatePreferences(appearance: .dark) == false)
        #expect(model.appearance == .system)
        #expect(model.preferencesFailure == .transport(.offline))

        phone.service.preferencesResult = .success(Self.profile([sidrTeacherItem], language: .fr, appearance: .dark))
        #expect(await model.updatePreferences(language: .set(.fr), appearance: .dark))
        #expect(model.appearance == .dark)
        #expect(model.effectiveLanguage == .fr)
        #expect(model.preferencesFailure == nil)
    }

    // MARK: home snapshot (data-model.md)

    @Test func theHomeIsKeptAsTheSnapshotAndDrawnFirstOnTheNextStart() async throws {
        let phone = Phone(); defer { phone.cleanUp() }
        prepare(phone, [sidrTeacherItem])
        let home = Data(#"{"role":"teacher","sections":[{"id":"next_session","items":[{"id":"s-1","group":{"label":"الصف الأول"},"start_time":"08:00","end_time":"09:00","session_date":"2026-12-06"}]}]}"#.utf8)
        phone.service.home = .success(home)
        let model = phone.model()
        await model.signIn(session: Self.session)
        #expect(model.cachedHome == nil)
        let fetched = try await model.fetchHome()
        #expect(fetched.section("next_session")?.items.count == 1)
        #expect(model.cachedHome == fetched)

        phone.service.me = .failure(.transport(.offline))
        let relaunched = phone.model()
        await relaunched.launch()
        #expect(relaunched.cachedHome == fetched, "the home renders before the network answers")
    }
}
