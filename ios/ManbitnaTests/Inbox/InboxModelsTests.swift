import Inbox005
import Testing
@testable import Manbitna

@MainActor
struct InboxModelsTests {
    @Test func studentAgesParse() {
        #expect(InboxAges.parse("")?.isEmpty == true)
        #expect(InboxAges.parse("13-17, 10-12")?.map(\.minimumYears) == [10, 13])
        #expect(InboxAges.parse("١٠-١٢")?.first?.maximumYears == 12)
        #expect(InboxAges.parse("10-12, 12-14") == nil)
        #expect(InboxAges.parse("10-") == nil)
        #expect(InboxAges.parse("12-10") == nil)
    }

    @Test func pinDate() {
        #expect(ComposeModel.isValidPin(nil))
        #expect(ComposeModel.isValidPin("2026-12-31"))
        #expect(!ComposeModel.isValidPin("2026-02-31"))
        #expect(!ComposeModel.isValidPin("soon"))
    }

    @Test func backLeavesInboxOnlyFromTheEntryNotice() {
        #expect(InboxView.destination(from: .notice("n"), initialNotice: "n") == nil)
        #expect(InboxView.destination(from: .notice("n"), initialNotice: nil) == .list)
        #expect(InboxView.destination(from: .history("n"), initialNotice: "n") == .notice("n"))
        #expect(InboxView.destination(from: .compose(nil), initialNotice: nil) == .drafts)
    }

    // MARK: Link gate

    final class Host: LinkGateHost {
        var openMembershipId: String?
        var held: Set<String>
        var switched: [String] = []
        init(open: String?, held: Set<String>) {
            openMembershipId = open
            self.held = held
        }
        func holds(_ membershipId: String) -> Bool { held.contains(membershipId) }
        func switchContext(to membershipId: String) async {
            switched.append(membershipId)
            openMembershipId = membershipId
        }
        func noteFailure(_ error: APIError) {}
    }

    struct Resolver: InboxLinkResolving {
        var result: Result<InboxSchemas.LinkTarget, APIError>
        func resolve(locator: String) async throws(APIError) -> InboxSchemas.LinkTarget { try result.get() }
    }

    private static func target(_ membership: String) -> Result<InboxSchemas.LinkTarget, APIError> {
        .success(InboxSchemas.LinkTarget(membershipId: membership, noticeId: "notice"))
    }

    @Test func sameMembershipOpensWithoutSwitching() async {
        let host = Host(open: "a", held: ["a"])
        let model = LinkGateModel(locator: "x", resolver: Resolver(result: Self.target("a")), host: host)
        await model.resolve()
        #expect(model.state == .opened(noticeId: "notice"))
        #expect(host.switched.isEmpty)
    }

    @Test func otherMembershipAsksFirst() async {
        let host = Host(open: "a", held: ["a", "b"])
        let model = LinkGateModel(locator: "x", resolver: Resolver(result: Self.target("b")), host: host)
        await model.resolve()
        #expect(model.state == .confirming(membershipId: "b", noticeId: "notice"))
        #expect(host.switched.isEmpty)
        await model.confirm()
        #expect(host.switched == ["b"])
        #expect(model.state == .opened(noticeId: "notice"))
    }

    @Test func refusedOrUnheldIsUnavailable() async {
        let problem = APIProblem(status: 404, code: "not_found", title: "", errors: nil)
        let refused = LinkGateModel(
            locator: "x", resolver: Resolver(result: .failure(.problem(problem))), host: Host(open: "a", held: ["a"])
        )
        await refused.resolve()
        #expect(refused.state == .unavailable(denied: false))

        let unheld = LinkGateModel(locator: "x", resolver: Resolver(result: Self.target("z")), host: Host(open: "a", held: ["a"]))
        await unheld.resolve()
        #expect(unheld.state == .unavailable(denied: true))
    }

    @Test func openedHandsTheNoticeToTheShellOnlyWhenTheMembershipIsOpen() async {
        var opened: [String] = []
        let same = LinkGateModel(locator: "x", resolver: Resolver(result: Self.target("a")), host: Host(open: "a", held: ["a"]))
        same.onOpened = { membership, notice in opened.append("\(membership)/\(notice)") }
        await same.resolve()
        #expect(opened == ["a/notice"])

        let other = LinkGateModel(locator: "x", resolver: Resolver(result: Self.target("b")), host: Host(open: "a", held: ["a", "b"]))
        other.onOpened = { membership, notice in opened.append("\(membership)/\(notice)") }
        await other.resolve()
        #expect(opened == ["a/notice"])
        #expect(other.blocksShell)
        await other.confirm()
        #expect(opened == ["a/notice", "b/notice"])
    }

    @Test func pendingNoticeIsPushedOnTheStackThroughAccess() {
        let pending = PendingNotice(membershipId: "a", noticeId: "n")
        let home = SchoolNavigation(scope: "s")
        let pushed = pending.opening(in: home, access: SchoolAccess(role: "guardian", permissions: []))
        #expect(pushed?.current.route == SchoolRoute(.Inbox, id: "n"))
        #expect(pushed?.hasPrevious == true)
        #expect(pending.opening(in: home, access: SchoolAccess(role: "operator", permissions: [])) == nil)
    }
}
