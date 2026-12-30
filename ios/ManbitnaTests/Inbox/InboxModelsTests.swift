import Foundation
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

    /// 028 FR-034: ages are added one group at a time, in order and without overlap (mirror of Android `AgeBandTest`).
    @Test func addsAndRefusesAgeGroups() {
        typealias Band = InboxSchemas.AgeBand
        let existing = [Band(minimumYears: 6, maximumYears: 10)]
        #expect(InboxAges.add(existing, from: "٣", to: "5")?.map(\.minimumYears) == [3, 6])
        #expect(InboxAges.add(existing, from: "11", to: "14")?.map(\.maximumYears) == [10, 14])
        #expect(InboxAges.add(existing, from: "12", to: "11") == nil)
        #expect(InboxAges.add(existing, from: "", to: "11") == nil)
        #expect(InboxAges.add(existing, from: "9", to: "12") == nil)
    }

    @Test func pinDate() {
        #expect(ComposeModel.isValidPin(nil))
        #expect(ComposeModel.isValidPin("2026-12-31"))
        #expect(!ComposeModel.isValidPin("2026-02-31"))
        #expect(!ComposeModel.isValidPin("soon"))
    }

    @Test func everyInboxScreenIsAPageOfTheStackAndComesBack() {
        let screens: [InboxRoute] = [
            .list, .drafts, .compose(nil), .compose("d"), .notice("n"), .history("n"), .status("n"), .threads,
            .thread("t", review: false, canAssign: false), .thread("t", review: true, canAssign: true), .preferences, .settings,
        ]
        for screen in screens { #expect(InboxRoute(screen.schoolRoute) == screen) }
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
        func resolve(locator: String, dispatchId: String?) async throws(APIError) -> InboxSchemas.LinkTarget { try result.get() }
    }

    private static func target(_ membership: String, childItem: Bool = false) -> Result<InboxSchemas.LinkTarget, APIError> {
        .success(InboxSchemas.LinkTarget(
            membershipId: membership, noticeId: "notice",
            childItem: childItem ? InboxSchemas.ChildItemRef(studentId: "child", itemType: "test_item") : nil
        ))
    }

    @Test func featureAlertRoutesMatchTheirAuthorizedDestinations() {
        let cases: [(InboxSchemas.LinkTarget, SchoolRoute)] = [
            (.init(membershipId: "m", destination: .conversation, destinationId: "room"), SchoolRoute(.ConversationDetail, id: "room")),
            (.init(membershipId: "m", destination: .thread, destinationId: "thread"), SchoolRoute(.Inbox, id: "thread", relatedId: "thread")),
            (.init(membershipId: "m", destination: .handover), SchoolRoute(.Inbox, relatedId: "handover")),
            (.init(membershipId: "m", destination: .suggestions), SchoolRoute(.Suggestions)),
            (.init(membershipId: "m", destination: .progress, destinationId: "pupil"), SchoolRoute(.StudentProgress, id: "pupil")),
            (.init(membershipId: "m", destination: .activity, destinationId: "act-1"), SchoolRoute(.Supervision, id: "act-1")),
            (.init(membershipId: "m", destination: .activityOffice, destinationId: "act-2"), SchoolRoute(.Activities, id: "act-2")),
            (.init(membershipId: "m", destination: .statement), SchoolRoute(.Statement)),
            (.init(membershipId: "m", destination: .register, destinationId: "sess-1"), SchoolRoute(.Register, id: "sess-1")),
            (.init(membershipId: "m", destination: .coverDesk, destinationDate: "2026-12-30"), SchoolRoute(.CoverDesk, date: "2026-12-30")),
            (.init(membershipId: "m", destination: .officeAbsence, destinationId: "abs-1"), SchoolRoute(.OfficeAbsence, id: "abs-1")),
            (.init(membershipId: "m", destination: .myAbsence, destinationId: "abs-2"), SchoolRoute(.MyAbsence, id: "abs-2")),
            (.init(membershipId: "m", destination: .familyAttendance, destinationId: "pupil-2"), SchoolRoute(.FamilyAttendance, id: "pupil-2")),
        ]
        for (link, route) in cases { #expect(link.schoolRoute == route) }
        #expect(InboxSchemas.LinkTarget(membershipId: "m", destination: .thread).schoolRoute == nil)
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
        same.onOpened = { membership, notice, _ in opened.append("\(membership)/\(notice)") }
        await same.resolve()
        #expect(opened == ["a/notice"])

        let other = LinkGateModel(locator: "x", resolver: Resolver(result: Self.target("b")), host: Host(open: "a", held: ["a", "b"]))
        other.onOpened = { membership, notice, _ in opened.append("\(membership)/\(notice)") }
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

    // 037 FR-021: a push for a child-specific item opens that item over Home, never inside الرسائل.
    @Test func childItemLinkOpensOutsideMessagesAndOverHome() async {
        var opened: [Bool] = []
        let gate = LinkGateModel(locator: "x", resolver: Resolver(result: Self.target("a", childItem: true)), host: Host(open: "a", held: ["a"]))
        gate.onOpened = { _, _, childItem in opened.append(childItem) }
        await gate.resolve()
        let ordinary = LinkGateModel(locator: "x", resolver: Resolver(result: Self.target("a")), host: Host(open: "a", held: ["a"]))
        ordinary.onOpened = { _, _, childItem in opened.append(childItem) }
        await ordinary.resolve()
        #expect(opened == [true, false])

        let pending = PendingNotice(membershipId: "a", noticeId: "n", childItem: true)
        let deep = SchoolNavigation(scope: "s").push(SchoolRoute(.Inbox)).push(SchoolRoute(.Inbox, id: "other"))
        let guardian = SchoolAccess(role: "guardian", permissions: [])
        let pushed = pending.opening(in: deep, access: guardian)
        #expect(pushed?.current.route == SchoolRoute(.ChildItem, id: "n"))
        #expect(pushed?.path.count == 1)
        #expect(pending.opening(in: deep, access: SchoolAccess(role: "teacher", permissions: [])) == nil)
    }

    // 037 T054: a staff alert link has no notice; its route goes through the registry, the foundation has none.
    private static func staffAlert(_ route: String) -> Result<InboxSchemas.LinkTarget, APIError> {
        .success(InboxSchemas.LinkTarget(membershipId: "a", staffAlert: InboxSchemas.StaffAlertRef(route: route, id: "item-1")))
    }

    @Test func aStaffAlertLinkGoesToTheStaffHandlerAndNeverToTheNoticeOne() async {
        var notices: [String] = []
        var alerts: [String] = []
        let gate = LinkGateModel(locator: "x", resolver: Resolver(result: Self.staffAlert("presence_request")), host: Host(open: "a", held: ["a"]))
        gate.onOpened = { _, notice, _ in notices.append(notice) }
        gate.onStaffAlert = { membership, route, id in alerts.append("\(membership)/\(route)/\(id)") }
        await gate.resolve()
        #expect(alerts == ["a/presence_request/item-1"] && notices.isEmpty)
        #expect(gate.state == .opened(noticeId: "item-1"))
    }

    @Test func anUnknownStaffAlertRouteOpensHomeAndARegisteredOneOpensItsPage() {
        let deep = SchoolNavigation(scope: "s").push(SchoolRoute(.Inbox)).push(SchoolRoute(.Inbox, id: "other"))
        let director = SchoolAccess(role: "director", permissions: [])
        let unknown = PendingStaffAlert(membershipId: "a", route: "unregistered_route", id: "item-1")
        // A route production does not register: Home, no error, nothing pushed.
        let home = unknown.opening(in: deep, access: director)
        #expect(home.current.route == SchoolRoute(.Home) && !home.hasPrevious)

        let registry = AttentionRoutes(registered: ["test_route": { id in id.map { SchoolRoute(.StudentProgress, id: $0) } }])
        let known = PendingStaffAlert(membershipId: "a", route: "test_route", id: "item-1")
        #expect(known.opening(in: deep, access: director, routes: registry).current.route == SchoolRoute(.StudentProgress, id: "item-1"))
        #expect(known.opening(in: deep, access: director, routes: registry).path.count == 1)
        // A registered route the role may not open falls back to Home as well.
        #expect(known.opening(in: deep, access: SchoolAccess(role: "operator", permissions: []), routes: registry).current.route == SchoolRoute(.Home))
        #expect(PendingStaffAlert(membershipId: "a", route: "other", id: "i").opening(in: deep, access: director, routes: registry).current.route == SchoolRoute(.Home))
    }

    @Test func aNoticeLinkIsUnchangedByTheStaffAlertPath() async {
        var alerts = 0
        var notices: [String] = []
        let gate = LinkGateModel(locator: "x", resolver: Resolver(result: Self.target("a")), host: Host(open: "a", held: ["a"]))
        gate.onOpened = { _, notice, childItem in notices.append("\(notice)/\(childItem)") }
        gate.onStaffAlert = { _, _, _ in alerts += 1 }
        await gate.resolve()
        #expect(notices == ["notice/false"] && alerts == 0)
        #expect(gate.state == .opened(noticeId: "notice"))
    }

    @Test func theSchoolsStaffAlertLinkDecodesWithoutANoticeId() throws {
        let json = #"{"membershipId":"a","staffAlert":{"route":"future_route","id":"item-1"}}"#
        let link = try JSONDecoder().decode(InboxSchemas.LinkTarget.self, from: Data(json.utf8))
        #expect(link.noticeId == nil && link.childItem == nil && link.staffAlert?.route == "future_route")
        let notice = try JSONDecoder().decode(InboxSchemas.LinkTarget.self, from: Data(#"{"membershipId":"a","noticeId":"n","childItem":null}"#.utf8))
        #expect(notice.noticeId == "n" && notice.staffAlert == nil)
    }
}
