#if DEMO
import Foundation
import Testing
@testable import Manbitna

/// The entrance's logic (010 US1, FR-004, FR-005): reading the roles, entering as one, remembering the
/// visit, and the words for each refusal. Runs in the `Demo` configuration only.
@MainActor
struct DemoModelTests {
    private final class Calls: @unchecked Sendable {
        private let lock = NSLock()
        private var seen: [(persona: String, visit: String?)] = []
        func record(_ persona: String, _ visit: String?) { lock.withLock { seen.append((persona, visit)) } }
        var all: [(persona: String, visit: String?)] { lock.withLock { seen } }
    }

    private struct StubService: DemoService {
        var personasResult: Result<[DemoPersona], APIError> = .success(StubService.roles)
        var enterResult: Result<DemoEntry, APIError> = .success(StubService.entry)
        var switchResult: Result<DemoEntry, APIError> = .success(StubService.switched)
        var startOverResult: Result<DemoEntry, APIError> = .success(StubService.restarted)
        let calls = Calls()
        let switches = Calls()
        let restarts = Calls()

        static let roles = [
            DemoPersona(key: "director", name: "Salma", role: "Director", summary: "Sees the whole school."),
            DemoPersona(key: "teacher", name: "Hana", role: "Teacher", summary: "Sees her groups."),
        ]
        static let entry = DemoEntry(sessionToken: "session-1", visitToken: "visit-1", membershipId: "m-1", persona: "teacher")
        static let switched = DemoEntry(sessionToken: "session-2", visitToken: "visit-2", membershipId: "m-2", persona: "director")
        static let restarted = DemoEntry(sessionToken: "session-3", visitToken: "visit-3", membershipId: "m-3", persona: "teacher")

        func personas() async throws(APIError) -> [DemoPersona] { try personasResult.get() }

        func enter(persona: String, visitToken: String?) async throws(APIError) -> DemoEntry {
            calls.record(persona, visitToken)
            return try enterResult.get()
        }

        func switchRole(persona: String, visitToken: String) async throws(APIError) -> DemoEntry {
            switches.record(persona, visitToken)
            return try switchResult.get()
        }

        func startOver(persona: String?, visitToken: String) async throws(APIError) -> DemoEntry {
            restarts.record(persona ?? "", visitToken)
            return try startOverResult.get()
        }
    }

    private final class Entered: @unchecked Sendable {
        private let lock = NSLock()
        private var entries: [DemoEntry] = []
        func add(_ entry: DemoEntry) { lock.withLock { entries.append(entry) } }
        var all: [DemoEntry] { lock.withLock { entries } }
    }

    private func problem(_ status: Int, _ code: String, title: String = "") -> APIError {
        .problem(APIProblem(status: status, code: code, title: title, errors: nil))
    }

    @Test func loadsThePersonasInTheServersOrder() async {
        let model = DemoModel(service: StubService(), visits: InMemoryDemoVisitStore()) { _ in }
        #expect(model.phase == .loading)

        await model.load()

        #expect(model.phase == .ready)
        #expect(model.personas.map(\.key) == ["director", "teacher"])
        #expect(model.notice == nil)
        #expect(!model.hasCopy)
    }

    @Test func aFailedLoadOffersARetry() async {
        let service = StubService(personasResult: .failure(.transport(.offline)))
        let model = DemoModel(service: service, visits: InMemoryDemoVisitStore()) { _ in }

        await model.load()

        #expect(model.phase == .failed)
        #expect(model.notice == DemoNotice(message: .fluent("offline-issue-offline"), isError: true))
    }

    @Test func enteringFirstTimeSendsNoVisitAndRemembersTheNewOne() async throws {
        let service = StubService()
        let visits = InMemoryDemoVisitStore()
        let entered = Entered()
        let model = DemoModel(service: service, visits: visits) { entered.add($0) }
        await model.load()

        await model.enter("teacher")

        #expect(service.calls.all.map(\.persona) == ["teacher"])
        #expect(service.calls.all.first?.visit == nil)
        #expect(entered.all == [StubService.entry])
        #expect(try visits.load() == DemoVisit(token: "visit-1", persona: "teacher"))
        #expect(model.hasCopy)
        #expect(model.activePersona == "teacher")
        #expect(!model.isBusy)
        #expect(model.notice == nil)
    }

    @Test func aReturningVisitorSendsTheirVisitToken() async {
        let service = StubService()
        let visits = InMemoryDemoVisitStore(DemoVisit(token: "old-visit", persona: "director"))
        let model = DemoModel(service: service, visits: visits) { _ in }
        #expect(model.hasCopy)
        #expect(model.activePersona == "director")

        await model.enter("teacher")

        #expect(service.calls.all.first?.visit == "old-visit")
    }

    @Test func aCopyThatEndedIsForgottenAndExplained() async throws {
        let service = StubService(enterResult: .failure(problem(409, "demo_copy_ended", title: "Gone")))
        let visits = InMemoryDemoVisitStore(DemoVisit(token: "old-visit", persona: "director"))
        let entered = Entered()
        let model = DemoModel(service: service, visits: visits) { entered.add($0) }

        await model.enter("teacher")

        #expect(try visits.load() == nil)
        #expect(!model.hasCopy)
        #expect(model.activePersona == nil)
        #expect(model.notice == DemoNotice(message: .fluent("demo-entrance-ended"), isError: false))
        #expect(entered.all.isEmpty)
    }

    @Test func aRefusalKeepsTheVisitAndSignsNobodyIn() async throws {
        let service = StubService(enterResult: .failure(problem(429, "demo_busy")))
        let visits = InMemoryDemoVisitStore(DemoVisit(token: "old-visit", persona: "director"))
        let entered = Entered()
        let model = DemoModel(service: service, visits: visits) { entered.add($0) }

        await model.enter("teacher")

        #expect(try visits.load()?.token == "old-visit")
        #expect(model.hasCopy)
        #expect(model.notice == DemoNotice(message: .fluent("demo-entrance-busy"), isError: true))
        #expect(entered.all.isEmpty)
        #expect(!model.isBusy)
    }

    @Test func changingRoleUsesTheVisitAndRemembersTheNewPersona() async throws {
        let service = StubService()
        let visits = InMemoryDemoVisitStore(DemoVisit(token: "visit-1", persona: "teacher"))
        let entered = Entered()
        let model = DemoModel(service: service, visits: visits) { entered.add($0) }

        await model.switchRole("director")

        #expect(service.switches.all.map(\.persona) == ["director"])
        #expect(service.switches.all.first?.visit == "visit-1")
        #expect(entered.all == [StubService.switched])
        #expect(try visits.load() == DemoVisit(token: "visit-2", persona: "director"))
        #expect(model.activePersona == "director")
        #expect(!model.isBusy)
    }

    @Test func changingToTheCurrentRoleDoesNothing() async {
        let service = StubService()
        let model = DemoModel(service: service, visits: InMemoryDemoVisitStore(DemoVisit(token: "v", persona: "teacher"))) { _ in }

        await model.switchRole("teacher")

        #expect(service.switches.all.isEmpty)
    }

    @Test func changingRoleWithoutACopyReturnsToTheEntrance() async {
        let service = StubService()
        let ended = Entered()
        let model = DemoModel(service: service, visits: InMemoryDemoVisitStore(), onEntered: { _ in }, onCopyEnded: { ended.add(StubService.entry) })

        await model.switchRole("director")

        #expect(service.switches.all.isEmpty)
        #expect(ended.all.count == 1)
        #expect(model.notice == DemoNotice(message: .fluent("demo-entrance-ended"), isError: false))
    }

    @Test func aCopyThatEndedDuringARoleChangeIsForgotten() async throws {
        let service = StubService(switchResult: .failure(problem(404, "demo_copy_ended")))
        let visits = InMemoryDemoVisitStore(DemoVisit(token: "visit-1", persona: "teacher"))
        let entered = Entered()
        let ended = Entered()
        let model = DemoModel(service: service, visits: visits, onEntered: { entered.add($0) }, onCopyEnded: { ended.add(StubService.entry) })

        await model.switchRole("director")

        #expect(try visits.load() == nil)
        #expect(!model.hasCopy)
        #expect(entered.all.isEmpty)
        #expect(ended.all.count == 1)
    }

    @Test func aRefusedRoleChangeKeepsTheCopy() async throws {
        let service = StubService(switchResult: .failure(problem(429, "demo_busy")))
        let visits = InMemoryDemoVisitStore(DemoVisit(token: "visit-1", persona: "teacher"))
        let ended = Entered()
        let model = DemoModel(service: service, visits: visits, onEntered: { _ in }, onCopyEnded: { ended.add(StubService.entry) })

        await model.switchRole("director")

        #expect(try visits.load()?.token == "visit-1")
        #expect(model.activePersona == "teacher")
        #expect(model.notice == DemoNotice(message: .fluent("demo-entrance-busy"), isError: true))
        #expect(ended.all.isEmpty)
    }

    @Test func startingOverKeepsThePersonaAndReportsARestart() async throws {
        let service = StubService()
        let visits = InMemoryDemoVisitStore(DemoVisit(token: "visit-1", persona: "teacher"))
        let entered = Entered()
        let restarted = Entered()
        let model = DemoModel(service: service, visits: visits, onEntered: { entered.add($0) }, onRestarted: { restarted.add($0) })

        await model.startOver()

        #expect(service.restarts.all.map(\.persona) == ["teacher"])
        #expect(service.restarts.all.first?.visit == "visit-1")
        #expect(restarted.all == [StubService.restarted])
        #expect(entered.all.isEmpty)
        #expect(try visits.load() == DemoVisit(token: "visit-3", persona: "teacher"))
        #expect(!model.isBusy)
    }

    @Test func eachDemoCodeHasItsOwnSentence() {
        #expect(DemoModel.describe(problem(429, "demo_busy")).message == .fluent("demo-entrance-busy"))
        #expect(DemoModel.describe(problem(429, "demo_rate_limited")).message == .fluent("demo-entrance-limited"))
        #expect(DemoModel.describe(problem(422, "demo_unknown_persona")).message == .fluent("demo-entrance-unknown"))
        #expect(DemoModel.describe(problem(409, "demo_copy_ended")).message == .fluent("demo-entrance-ended"))
    }

    @Test func otherFailuresShowTheSchoolsSentenceOrOnlyTheKindOfFailure() {
        #expect(DemoModel.describe(problem(422, "invalid", title: "  Pick a role  ")).message == .sentence("Pick a role"))
        #expect(DemoModel.describe(problem(404, "not_found", title: "")).message == .fluent("android-failure-other"))
        #expect(DemoModel.describe(problem(403, "forbidden", title: "No")).message == .fluent("android-failure-denied"))
        #expect(DemoModel.describe(problem(503, "unavailable", title: "Down")).message == .fluent("offline-issue-server"))
        #expect(DemoModel.describe(problem(502, "http_502")).message == .fluent("offline-issue-unrecognized"))
        #expect(DemoModel.describe(.unauthenticated).message == .fluent("android-failure-session"))
        #expect(DemoModel.describe(.transport(.timeout)).message == .fluent("offline-issue-timeout"))
        #expect(DemoModel.describe(.transport(.unrecognized)).message == .fluent("offline-issue-unrecognized"))
    }

    @Test func theVisitStoreRoundTripsInTheKeychain() throws {
        let store = KeychainDemoVisitStore(service: "com.manbitna.tests.demo-visit.\(UUID().uuidString)")
        defer { try? store.clear() }

        #expect(try store.load() == nil)
        try store.save(DemoVisit(token: "a", persona: "teacher"))
        #expect(try store.load() == DemoVisit(token: "a", persona: "teacher"))
        try store.save(DemoVisit(token: "b", persona: "director"))
        #expect(try store.load() == DemoVisit(token: "b", persona: "director"))
        try store.clear()
        #expect(try store.load() == nil)
    }
}
#endif
