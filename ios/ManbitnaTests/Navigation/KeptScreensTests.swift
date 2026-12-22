import Foundation
import HTTPTypes
import Testing
@testable import Manbitna

/// 028 FR-036: a screen loads again only when its inputs or the data changed, or its last load did not finish;
/// the bottom bar's pages keep their state while the shell lives.
@MainActor @Suite struct KeptScreensTests {
    // MARK: Load gate

    @Test func aScreenThatLoadedDoesNotLoadAgainWhenItReappears() {
        let gate = MbLoadGate()
        #expect(gate.shouldRun("week-1", revision: 4), "the first appearance loads")
        gate.finished("week-1", revision: 4, ok: true, cancelled: false)
        #expect(!gate.shouldRun("week-1", revision: 4), "back from a child page: nothing changed")
    }

    @Test func itLoadsAgainForOtherInputsOrAfterAWriteOfTheApp() {
        let gate = MbLoadGate()
        gate.finished("week-1", revision: 4, ok: true, cancelled: false)
        #expect(gate.shouldRun("week-2", revision: 4), "a changed filter, date or search")
        #expect(gate.shouldRun("week-1", revision: 5), "a write the school accepted meanwhile")
    }

    @Test func aFailedLoadRunsAgainAndAnInterruptedOneKeepsWhatWasKnown() {
        let gate = MbLoadGate()
        gate.finished("a", revision: 1, ok: false, cancelled: false)
        #expect(gate.shouldRun("a", revision: 1), "a failure is tried again on return")

        gate.finished("a", revision: 1, ok: true, cancelled: false)
        gate.finished("a", revision: 2, ok: true, cancelled: true)
        #expect(gate.shouldRun("a", revision: 2), "the interrupted load of revision 2 did not count")
        #expect(!gate.shouldRun("a", revision: 1), "the finished load of revision 1 still does")
    }

    @Test func aModelKeepsOneGatePerLoadForAsLongAsItLives() {
        let model = MbLoadAnchor()
        let gate = MbLoadGate.gate(owner: model, name: "list")
        #expect(MbLoadGate.gate(owner: model, name: "list") === gate)
        #expect(MbLoadGate.gate(owner: model, name: "detail") !== gate)
        #expect(MbLoadGate.gate(owner: MbLoadAnchor(), name: "list") !== gate, "a new model starts with a new gate")
    }

    // MARK: Data revision

    @Test func onlyAWriteRaisesTheRevision() {
        #expect(ManbitnaMiddleware.isWrite(.post))
        #expect(ManbitnaMiddleware.isWrite(.put))
        #expect(ManbitnaMiddleware.isWrite(.patch))
        #expect(ManbitnaMiddleware.isWrite(.delete))
        #expect(!ManbitnaMiddleware.isWrite(.get))
        #expect(!ManbitnaMiddleware.isWrite(.head))
    }

    private struct Credentials: APICredentials {
        func bearerToken() async -> String? { "fictional-token" }
        func language() async -> String? { "ar" }
        func sessionRejected() async {}
    }

    @Test func aWriteTheSchoolAcceptedRaisesTheRevision() async throws {
        let middleware = ManbitnaMiddleware(credentials: Credentials())
        let before = DataRevision.current
        _ = try await middleware.intercept(
            HTTPRequest(method: .post, scheme: nil, authority: nil, path: "/m/x/notices"), body: nil,
            baseURL: URL(string: "http://localhost")!, operationID: "fictional"
        ) { _, _, _ in (HTTPResponse(status: .created), nil) }
        #expect(DataRevision.current > before)
    }

    // MARK: Kept screens

    @Test func aBottomBarPageFindsItsStateAgainAndOtherPagesDoNot() {
        let store = MbScreenStore()
        let inbox = SchoolRoute(.Inbox)
        let first = store.screen(inbox).box("model", default: MbKeptBox(1))
        first.value = 7
        // Back on the tab: the page is built again with a fresh value, and the kept one wins.
        #expect(store.screen(inbox).box("model", default: MbKeptBox(1)).value == 7)
        #expect(store.screen(SchoolRoute(.Week)).box("model", default: MbKeptBox(1)).value == 1)
        #expect(store.screen(SchoolRoute(.FamilyWeek, id: "child-b")) !== store.screen(SchoolRoute(.FamilyWeek, id: "child-a")))
    }

    @Test func aNewShellStartsWithNothingKept() {
        let old = MbScreenStore()
        old.screen(SchoolRoute(.Inbox)).box("model", default: MbKeptBox("old school")).value = "old school"
        // Another sign-in, school, membership or role builds a new shell, and with it a new store.
        #expect(MbScreenStore().screen(SchoolRoute(.Inbox)).box("model", default: MbKeptBox("new")).value == "new")
    }
}
