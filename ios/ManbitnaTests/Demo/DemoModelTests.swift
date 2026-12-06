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
        let calls = Calls()

        static let roles = [
            DemoPersona(key: "director", name: "Salma", role: "Director", summary: "Sees the whole school."),
            DemoPersona(key: "teacher", name: "Hana", role: "Teacher", summary: "Sees her groups."),
        ]
        static let entry = DemoEntry(sessionToken: "session-1", visitToken: "visit-1", membershipId: "m-1", persona: "teacher")

        func personas() async throws(APIError) -> [DemoPersona] { try personasResult.get() }

        func enter(persona: String, visitToken: String?) async throws(APIError) -> DemoEntry {
            calls.record(persona, visitToken)
            return try enterResult.get()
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
