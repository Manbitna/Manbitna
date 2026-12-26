import Foundation
import Testing
@testable import Manbitna

/// Device registration rules (017 research R7, data-model.md `PushRegistration`, FR-016, FR-019).
@MainActor
struct PushRegistrationTests {
    @Test func firstLoginOfferWaitsForOnlineContextAndNeverRepeatsAfterChoice() {
        #expect(PushOnboarding.shouldOffer(answered: false, offline: false, enrolled: false))
        #expect(!PushOnboarding.shouldOffer(answered: false, offline: true, enrolled: false))
        #expect(!PushOnboarding.shouldOffer(answered: true, offline: false, enrolled: false))
        #expect(!PushOnboarding.shouldOffer(answered: false, offline: false, enrolled: true))
    }
    private static let membership = "11111111-1111-4111-8111-111111111111"
    private static let other = "22222222-2222-4222-8222-222222222222"
    private static let tokenA = Data(repeating: 0xAB, count: 32)
    private static let hexA = String(repeating: "ab", count: 32)

    final class StubAPI: PushRegistrationAPI, @unchecked Sendable {
        struct Call: Equatable {
            var membershipId: String
            var device: PushDevice?
            var revoked: String?
        }
        private let lock = NSLock()
        private var _calls: [Call] = []
        private var _failure: APIError?
        private var _count = 0

        var calls: [Call] { lock.withLock { _calls } }
        var registers: [Call] { calls.filter { $0.revoked == nil } }
        var revokes: [Call] { calls.filter { $0.revoked != nil } }
        var failure: APIError? {
            get { lock.withLock { _failure } }
            set { lock.withLock { _failure = newValue } }
        }

        func register(membershipId: String, device: PushDevice, idempotencyKey: String) async throws(APIError) -> String {
            let (failure, id): (APIError?, String) = lock.withLock {
                _calls.append(Call(membershipId: membershipId, device: device))
                _count += 1
                return (_failure, "reg-\(_count)")
            }
            if let failure { throw failure }
            return id
        }

        func revoke(membershipId: String, registrationId: String, idempotencyKey: String) async throws(APIError) {
            let failure: APIError? = lock.withLock {
                _calls.append(Call(membershipId: membershipId, device: nil, revoked: registrationId))
                return _failure
            }
            if let failure { throw failure }
        }
    }

    final class StubSystem: PushSystem {
        var state: PushPermissionState
        var answer: Bool
        var token: Data?
        var requests = 0
        var tokenRequests = 0
        var settingsOpened = 0
        /// Wired to `PushRegistrations.didReceiveDeviceToken` like the app delegate does.
        var deliver: (@MainActor (Data) -> Void)?

        init(state: PushPermissionState = .allowed, answer: Bool = true, token: Data? = PushRegistrationTests.tokenA) {
            self.state = state
            self.answer = answer
            self.token = token
        }

        func authorizationState() async -> PushPermissionState { state }
        func requestAuthorization() async -> Bool {
            requests += 1
            state = answer ? .allowed : .denied
            return answer
        }
        func registerForRemoteNotifications() {
            tokenRequests += 1
            guard let token, let deliver else { return }
            Task { @MainActor in deliver(token) }
        }
        func openSystemSettings() { settingsOpened += 1 }
    }

    final class Clock: @unchecked Sendable {
        var date = Date(timeIntervalSince1970: 1_800_000_000)
        func advance(hours: Double) { date.addTimeInterval(hours * 3600) }
    }

    private struct Rig {
        let registrations: PushRegistrations
        let api: StubAPI
        let system: StubSystem
        let clock: Clock
        let defaults: UserDefaults
    }

    private func rig(
        state: PushPermissionState = .allowed, answer: Bool = true, token: Data? = tokenA,
        scope: String = "scope-a", defaults: UserDefaults? = nil, api: StubAPI = StubAPI()
    ) -> Rig {
        let defaults = defaults ?? UserDefaults(suiteName: "com.manbitna.tests.push.\(UUID().uuidString)")!
        let system = StubSystem(state: state, answer: answer, token: token)
        let clock = Clock()
        let registrations = PushRegistrations(
            scope: scope, api: api, system: system, defaults: defaults, now: { clock.date }, tokenTimeout: .milliseconds(150)
        )
        system.deliver = { [weak registrations] in registrations?.didReceiveDeviceToken($0) }
        return Rig(registrations: registrations, api: api, system: system, clock: clock, defaults: defaults)
    }

    private func storedBytes(_ defaults: UserDefaults) -> String {
        defaults.dictionaryRepresentation().filter { $0.key.hasPrefix("com.manbitna.push.") }.values
            .compactMap { $0 as? Data }.map { String(decoding: $0, as: UTF8.self) }.joined()
    }

    // MARK: Never at launch

    @Test func nothingIsAskedOrRegisteredAtLaunch() async {
        let r = rig(state: .notDetermined)
        await r.registrations.renewEnrolled()
        await r.registrations.refreshPermissionState()
        #expect(r.system.requests == 0)
        #expect(r.system.tokenRequests == 0)
        #expect(r.api.calls.isEmpty)
        #if !DEMO
        #expect(r.registrations.permissionState == .notDetermined)
        #endif
    }

    #if !DEMO
    // MARK: Permission

    @Test func choosingEnableAsksAndRegistersApns() async throws {
        let r = rig(state: .notDetermined)
        #expect(try await r.registrations.enable(membershipId: Self.membership) == .enabled)
        #expect(r.system.requests == 1)
        #expect(r.api.registers.map(\.device) == [.apns(token: Self.hexA)])
        #expect(r.registrations.isEnrolled(Self.membership))
    }

    @Test func refusalDoesNotRegisterAndCanOpenSettings() async throws {
        let refused = rig(state: .notDetermined, answer: false)
        #expect(try await refused.registrations.enable(membershipId: Self.membership) == .permissionDenied)
        #expect(refused.api.calls.isEmpty)
        #expect(refused.registrations.permissionState == .denied)
        #expect(try await refused.registrations.enable(membershipId: Self.membership) == .permissionDenied)
        #expect(refused.system.requests == 1)
        refused.registrations.openSystemSettings()
        #expect(refused.system.settingsOpened == 1)
    }

    @Test func turningOnWhenDeniedReportsItAndNeverCallsTheSchool() async throws {
        let r = rig(state: .denied)
        let result = try await r.registrations.enable(membershipId: Self.membership)
        #expect(result == .permissionDenied)
        #expect(r.system.requests == 0, "the system does not ask twice")
        #expect(r.api.calls.isEmpty)
        r.registrations.openSystemSettings()
        #expect(r.system.settingsOpened == 1)
        r.system.state = .allowed
        await r.registrations.refreshPermissionState()
        #expect(try await r.registrations.enable(membershipId: Self.membership) == .enabled)
        #expect(r.registrations.isEnrolled(Self.membership))
    }

    @Test func noTokenInTimeIsUnavailable() async throws {
        let r = rig(token: nil)
        #expect(try await r.registrations.enable(membershipId: Self.membership) == .unavailable)
        #expect(r.api.calls.isEmpty)
    }

    @Test func tokenIsStoredAsHashOnly() async throws {
        let r = rig()
        #expect(try await r.registrations.enable(membershipId: Self.membership) == .enabled)
        let stored = storedBytes(r.defaults)
        #expect(stored.contains("registrationId"))
        #expect(stored.contains("tokenHash"))
        #expect(stored.contains("registeredAt"))
        #expect(!stored.contains(Self.hexA))
    }

    @Test func malformedTokenIsRefused() {
        #expect(!PushRegistrations.isValidToken("ABCD"))
        #expect(!PushRegistrations.isValidToken(String(repeating: "AB", count: 32)))
        #expect(!PushRegistrations.isValidToken(String(repeating: "ab", count: 101)))
        #expect(PushRegistrations.isValidToken(Self.hexA))
    }

    // MARK: Renewal

    @Test func renewsOnlyAfterADay() async throws {
        let r = rig()
        try await r.registrations.enable(membershipId: Self.membership)
        r.clock.advance(hours: 23)
        await r.registrations.renewEnrolled()
        #expect(r.api.registers.count == 1)
        r.clock.advance(hours: 2)
        await r.registrations.renewEnrolled()
        #expect(r.api.registers.count == 2)
        await r.registrations.renewEnrolled()
        #expect(r.api.registers.count == 2, "renewal restarts the day")
    }

    @Test func registersAgainWhenTheTokenChanged() async throws {
        let first = rig()
        try await first.registrations.enable(membershipId: Self.membership)
        // A new launch, another token, the same stored registration.
        let second = rig(token: Data(repeating: 0xCD, count: 32), defaults: first.defaults, api: first.api)
        #expect(second.registrations.isEnrolled(Self.membership))
        await second.registrations.renewEnrolled()
        #expect(first.api.registers.count == 2)
        #expect(first.api.registers.last?.device == .apns(token: String(repeating: "cd", count: 32)))
        await second.registrations.renewEnrolled()
        #expect(first.api.registers.count == 2)
    }

    @Test func failedRenewalIsRetriedAtTheNextCall() async throws {
        let r = rig()
        try await r.registrations.enable(membershipId: Self.membership)
        r.clock.advance(hours: 25)
        r.api.failure = .transport(.offline)
        await r.registrations.renewEnrolled()
        #expect(r.api.registers.count == 2)
        #expect(r.registrations.isEnrolled(Self.membership), "a blip keeps the registration")

        r.api.failure = nil
        await r.registrations.renewEnrolled()
        #expect(r.api.registers.count == 3, "retried even though no day passed")
        await r.registrations.renewEnrolled()
        #expect(r.api.registers.count == 3)
    }

    @Test func refusedMembershipIsDroppedOnRenewal() async throws {
        let r = rig()
        try await r.registrations.enable(membershipId: Self.membership)
        r.clock.advance(hours: 25)
        r.api.failure = .problem(APIProblem(status: 403, code: "forbidden", title: "", errors: nil))
        await r.registrations.renewEnrolled()
        #expect(!r.registrations.isEnrolled(Self.membership))
    }

    @Test func failedFirstRegistrationThrowsAndStoresNothing() async {
        let r = rig()
        r.api.failure = .transport(.timeout)
        await #expect(throws: APIError.transport(.timeout)) {
            try await r.registrations.enable(membershipId: Self.membership)
        }
        #expect(!r.registrations.isEnrolled(Self.membership))
        #expect(storedBytes(r.defaults).isEmpty)
    }

    /// 037 FR-015, T051: on resume the registration is only ever dropped for an OS refusal (below) or sign-out.
    @Test func renewalWithAlertsAllowedNeverRevokes() async throws {
        let r = rig()
        try await r.registrations.enable(membershipId: Self.membership)
        for _ in 0..<3 {
            r.clock.advance(hours: 25)
            await r.registrations.renewEnrolled()
        }
        #expect(r.api.revokes.isEmpty)
        #expect(r.registrations.isEnrolled(Self.membership))
    }

    /// The settings button switches the optional categories off and on, and leaves the registration and the
    /// mandatory categories alone.
    @Test func optionalAlertsButtonKeepsTheRegistrationAndTheMandatoryCategories() async throws {
        final class Categories: NotificationCategoryService, @unchecked Sendable {
            var all = [
                NotificationCategory(id: "urgent_presence_requests", mandatory: true, enabled: true),
                NotificationCategory(id: "teacher_notes", mandatory: false, enabled: true),
                NotificationCategory(id: "extra_sessions", mandatory: false, enabled: false),
            ]
            var puts: [String] = []
            func categories() async throws(APIError) -> NotificationCategories { .init(categories: all) }
            func set(category: String, channel: NotificationChannel, enabled: Bool, key: String) async throws(APIError) {
                #expect(channel == .push, "the button never touches email")
                puts.append("\(category)=\(enabled)")
                if let i = all.firstIndex(where: { $0.id == category }) { all[i].enabled = enabled }
            }
        }
        let r = rig()
        try await r.registrations.enable(membershipId: Self.membership)
        let service = Categories()
        let model = OptionalAlertsModel(service: service)
        try await model.load()
        #expect(model.offered && !model.allOff)

        try await model.toggle()
        #expect(service.puts == ["teacher_notes=false"], "only the optional category that was on is written")
        #expect(model.allOff)
        #expect(service.all.first { $0.mandatory }?.enabled == true)
        #expect(r.api.revokes.isEmpty && r.registrations.isEnrolled(Self.membership), "the registration stays")

        try await model.toggle()
        #expect(service.puts.suffix(2) == ["teacher_notes=true", "extra_sessions=true"])
        #expect(!model.allOff && !service.puts.contains { $0.hasPrefix("urgent_presence_requests") })
        #expect(r.api.revokes.isEmpty && r.registrations.isEnrolled(Self.membership))
    }

    @Test func alertsTurnedOffInSettingsRevokeOnRenewal() async throws {
        let r = rig()
        try await r.registrations.enable(membershipId: Self.membership)
        r.system.state = .denied
        await r.registrations.renewEnrolled()
        #expect(r.api.revokes.map(\.revoked) == ["reg-1"])
        #expect(!r.registrations.isEnrolled(Self.membership))
        #expect(r.registrations.permissionState == .denied)
    }

    // MARK: Removal

    @Test func disableRevokesAndForgets() async throws {
        let r = rig()
        try await r.registrations.enable(membershipId: Self.membership)
        try await r.registrations.disable(membershipId: Self.membership)
        #expect(r.api.revokes.map(\.revoked) == ["reg-1"])
        #expect(!r.registrations.isEnrolled(Self.membership))
        #expect(storedBytes(r.defaults).isEmpty)
    }

    @Test func disableKeepsTheRecordWhenRevocationFails() async throws {
        let r = rig()
        try await r.registrations.enable(membershipId: Self.membership)
        r.api.failure = .transport(.offline)
        await #expect(throws: APIError.transport(.offline)) {
            try await r.registrations.disable(membershipId: Self.membership)
        }
        #expect(r.registrations.isEnrolled(Self.membership))
    }

    @Test func signOutRevokesEveryRegistrationOfTheSessionOnly() async throws {
        let defaults = UserDefaults(suiteName: "com.manbitna.tests.push.\(UUID().uuidString)")!
        let mine = rig(scope: "scope-a", defaults: defaults)
        let theirs = rig(scope: "scope-b", defaults: defaults)
        try await mine.registrations.enable(membershipId: Self.membership)
        try await mine.registrations.enable(membershipId: Self.other)
        try await theirs.registrations.enable(membershipId: Self.membership)

        await mine.registrations.unregisterAll()
        #expect(Set(mine.api.revokes.map(\.membershipId)) == [Self.membership, Self.other])
        #expect(mine.registrations.enrolledMembershipIds.isEmpty)
        #expect(theirs.registrations.isEnrolled(Self.membership), "another account's registration stays")
        #expect(theirs.api.revokes.isEmpty)

        let reopened = rig(scope: "scope-a", defaults: defaults)
        #expect(reopened.registrations.enrolledMembershipIds.isEmpty)
    }

    @Test func signOutForgetsEvenWhenTheSchoolCannotBeReached() async throws {
        let r = rig()
        try await r.registrations.enable(membershipId: Self.membership)
        r.api.failure = .unauthenticated
        await r.registrations.unregisterAll()
        #expect(r.registrations.enrolledMembershipIds.isEmpty)
        #expect(storedBytes(r.defaults).isEmpty)
    }
    #endif

    // MARK: Demo build (FR-030)

    #if DEMO
    @Test func demoBuildRegistersKindDemoWithoutAskingOrAPNs() async throws {
        let r = rig(state: .notDetermined)
        #expect(r.registrations.permissionState == .allowed)
        #expect(try await r.registrations.enable(membershipId: Self.membership) == .enabled)
        #expect(r.api.registers.map(\.device) == [.demo])
        #expect(r.system.requests == 0)
        #expect(r.system.tokenRequests == 0)
        await r.registrations.renewEnrolled()
        #expect(r.system.requests == 0)
        #expect(r.system.tokenRequests == 0)
        try await r.registrations.disable(membershipId: Self.membership)
        #expect(r.api.revokes.count == 1)
    }
    #endif
}
