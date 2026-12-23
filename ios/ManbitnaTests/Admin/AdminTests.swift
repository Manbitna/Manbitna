import Foundation
import Testing
@testable import Manbitna

/// Administration logic (P16, P18, P19; 001 US3, US5, US6, US7; 015 FR-041): the support window on the school's
/// clock, and what the models keep after each answer of the school.
@MainActor
struct AdminTests {
    // MARK: Scripted service

    private final class Service: AdminService, @unchecked Sendable {
        private let lock = NSLock()
        private var _peopleCalls: [(query: String?, cursor: String?)] = []
        private var _created: [(operatorEmail: String, startsAt: Date, endsAt: Date)] = []
        private var _auditCalls: [(action: String?, from: String?, to: String?, cursor: String?)] = []
        var pages: [String?: Admin.PeoplePage] = [nil: Admin.PeoplePage(items: [], nextCursor: nil)]
        var inviteStatus = "pending"
        var supportFailure: APIError?
        var auditPages: [String?: Admin.AuditPage] = [nil: Admin.AuditPage(items: [], nextCursor: nil)]

        var peopleCalls: [(query: String?, cursor: String?)] { lock.withLock { _peopleCalls } }
        var created: [(operatorEmail: String, startsAt: Date, endsAt: Date)] { lock.withLock { _created } }
        var auditCalls: [(action: String?, from: String?, to: String?, cursor: String?)] { lock.withLock { _auditCalls } }

        func people(query: String?, cursor: String?) async throws(APIError) -> Admin.PeoplePage {
            lock.withLock { _peopleCalls.append((query, cursor)) }
            return pages[cursor] ?? Admin.PeoplePage(items: [], nextCursor: nil)
        }

        func createPerson(nameAr: String?, nameLatin: String?, email: String?) async throws(APIError) -> Admin.Person {
            Admin.Person(id: "p9", nameAr: nameAr, nameLatin: nameLatin, email: email, memberships: [])
        }

        func setEmail(personId: String, email: String?) async throws(APIError) -> Admin.Person {
            Admin.Person(id: personId, nameAr: nil, nameLatin: "X", email: email, memberships: [])
        }

        func invite(_ request: Admin.InvitationRequest) async throws(APIError) -> Admin.Invitation {
            Admin.Invitation(id: "i1", email: "a@example.org", role: request.role, status: inviteStatus)
        }

        func revokeInvitation(id: String, reason: String) async throws(APIError) -> Admin.Invitation {
            Admin.Invitation(id: id, email: "a@example.org", role: "teacher", status: "revoked")
        }

        func resendInvitation(id: String) async throws(APIError) -> Admin.Invitation {
            Admin.Invitation(id: "i2", email: "a@example.org", role: "teacher", status: "pending")
        }

        func endMembership(target: String, endsOn: String, reason: String) async throws(APIError) {}
        func endSessions(target: String, reason: String) async throws(APIError) {}
        func grants() async throws(APIError) -> [Admin.Grant] { [] }
        func createGrant(membershipId: String, permission: String, reason: String) async throws(APIError) {}
        func revokeGrant(id: String, reason: String) async throws(APIError) {}

        func audit(action: String?, from: String?, to: String?, cursor: String?) async throws(APIError) -> Admin.AuditPage {
            lock.withLock { _auditCalls.append((action, from, to, cursor)) }
            return auditPages[cursor] ?? Admin.AuditPage(items: [], nextCursor: nil)
        }

        func supportGrants() async throws(APIError) -> [Admin.SupportGrant] { [] }

        func createSupportGrant(operatorEmail: String, purpose: String, startsAt: Date, endsAt: Date) async throws(APIError) {
            if let supportFailure { throw supportFailure }
            lock.withLock { _created.append((operatorEmail, startsAt, endsAt)) }
        }

        func revokeSupportGrant(id: String, reason: String) async throws(APIError) {}
    }

    private static let paris = TimeZone(identifier: "Europe/Paris")!
    private static let refused = APIError.problem(
        APIProblem(status: 422, code: "validation_failed", title: "Refused", errors: ["purpose": "Too short"])
    )

    private static func person(_ id: String, memberships: [String]) -> Admin.Person {
        Admin.Person(
            id: id, nameAr: nil, nameLatin: "Person \(id)", email: nil,
            memberships: memberships.map { Admin.Membership(id: $0, role: "teacher", status: "active") }
        )
    }

    private func instant(_ iso: String) throws -> Date {
        try #require(try? Date(iso, strategy: .iso8601))
    }

    // MARK: Support window

    @Test func aTimeOnAnOrdinaryDayNamesOneMoment() throws {
        let choice = supportClockChoice(day: LocalDate(year: 2026, month: 12, day: 6), clock: AbsenceClock("10:00"), zone: Self.paris)
        #expect(choice == .at(try instant("2026-12-06T09:00:00Z")))
    }

    @Test func aTimeTheClocksSkipIsNeverMovedForward() {
        let choice = supportClockChoice(day: LocalDate(year: 2026, month: 3, day: 29), clock: AbsenceClock("02:30"), zone: Self.paris)
        #expect(choice == .unclear(.skipped))
    }

    @Test func aTimeTheClocksRepeatIsNeverGuessed() {
        let choice = supportClockChoice(day: LocalDate(year: 2026, month: 10, day: 25), clock: AbsenceClock("02:30"), zone: Self.paris)
        #expect(choice == .unclear(.repeated))
    }

    @Test func aMissingDayOrTimeIsIncomplete() {
        #expect(supportClockChoice(day: nil, clock: AbsenceClock("10:00"), zone: Self.paris) == .incomplete)
        #expect(supportClockChoice(day: LocalDate(year: 2026, month: 12, day: 6), clock: nil, zone: Self.paris) == .incomplete)
    }

    @Test func theWindowNeedsAnEndAfterItsStartAndNoUnclearTime() throws {
        let day = LocalDate(year: 2026, month: 12, day: 6)
        let window = supportWindow(startDay: day, startClock: AbsenceClock("10:00"), endDay: day, endClock: AbsenceClock("12:00"), zone: Self.paris)
        #expect(window == SupportWindow(startsAt: try instant("2026-12-06T09:00:00Z"), endsAt: try instant("2026-12-06T11:00:00Z")))
        #expect(supportWindow(startDay: day, startClock: AbsenceClock("12:00"), endDay: day, endClock: AbsenceClock("12:00"), zone: Self.paris) == nil)
        let skipped = LocalDate(year: 2026, month: 3, day: 29)
        #expect(supportWindow(startDay: skipped, startClock: AbsenceClock("02:30"), endDay: skipped, endClock: AbsenceClock("05:00"), zone: Self.paris) == nil)
    }

    @Test func theFormOpensOnTheCurrentQuarterHourForTwoHoursOfSchoolClock() throws {
        let first = defaultSupportWindow(now: try instant("2026-12-06T14:52:00Z"), zone: Self.paris)
        #expect(first.startDay == LocalDate(year: 2026, month: 12, day: 6))
        #expect(first.startClock.text == "15:45")
        #expect(first.endClock.text == "17:45")
    }

    @Test func theTwoHoursAreRealTimeAcrossAChangeOfTheClocks() throws {
        let first = defaultSupportWindow(now: try instant("2026-03-29T00:20:00Z"), zone: Self.paris)
        #expect(first.startClock.text == "01:15")
        #expect(first.endClock.text == "04:15")
    }

    // MARK: People

    @Test func aQueuedInvitationIsKeptFirstAndTheSendIsToldAsQueued() async {
        let service = Service()
        service.inviteStatus = "queued"
        let model = PeopleModel(service: service)
        #expect(await model.invite(personId: "p1", role: "teacher", grants: [], startsOn: " ", endsOn: nil))
        #expect(model.notice == .inviteQueued)
        #expect(model.recentInvitations.map(\.id) == ["i1"])
        #expect(model.data.phase == .ready)
    }

    @Test func sendingAnInvitationAgainReplacesTheOldOne() async {
        let service = Service()
        let model = PeopleModel(service: service)
        await model.invite(personId: "p1", role: "teacher", grants: [], startsOn: nil, endsOn: nil)
        #expect(await model.resendInvitation(id: "i1"))
        #expect(model.recentInvitations.map(\.id) == ["i2"])
        #expect(model.notice == .inviteResent)
    }

    @Test func aBlankSearchAsksForEveryoneAndTextIsTrimmedBeforeItIsSent() async {
        let service = Service()
        let model = PeopleModel(service: service)
        model.data.state.q = "  "
        await model.data.load()
        model.data.state.q = " amina "
        await model.data.load()
        #expect(service.peopleCalls.map(\.query) == [nil, "amina"])
        #expect(" ".adminNilIfBlank == nil)
        #expect("  a ".adminNilIfBlank == "a")
    }

    @Test func theRoleOfARouteIsFoundOnALaterPage() async throws {
        let service = Service()
        service.pages = [
            nil: Admin.PeoplePage(items: [Self.person("p1", memberships: ["m1"])], nextCursor: "c2"),
            "c2": Admin.PeoplePage(items: [Self.person("p2", memberships: ["m2", "m3"])], nextCursor: nil),
        ]
        let found = try #require(try await MembershipManageModel.find(personId: "p2", membershipId: "m3", in: service))
        #expect(found.0.id == "p2" && found.1.id == "m3")
        #expect(try await MembershipManageModel.find(personId: "p1", membershipId: "m3", in: service) == nil)
    }

    @Test func aReasonNeedsThreeCharactersOnceTrimmed() {
        #expect(!" ab ".isAdminReason)
        #expect(" abc ".isAdminReason)
    }

    // MARK: Grants

    @Test func aGrantInForceCanBeRevokedAndAListWithoutStateReadsFromItsRevocation() {
        let active = Admin.Grant(id: "g", membershipId: "m", permission: "tuition", reason: nil, state: nil, revokedAt: nil)
        #expect(active.effectiveState == "active" && active.canRevoke)
        var revoked = active
        revoked.revokedAt = Date()
        #expect(revoked.effectiveState == "revoked" && !revoked.canRevoke)
        var expired = active
        expired.state = "expired"
        #expect(!expired.canRevoke)
    }

    @Test func aPersonIsNamedInArabicFirstThenLatin() {
        #expect(Admin.Person(id: "p", nameAr: "أمينة", nameLatin: "Amina", email: nil, memberships: []).displayName == "أمينة")
        #expect(Admin.Person(id: "p", nameAr: " ", nameLatin: "Amina", email: nil, memberships: []).displayName == "Amina")
    }

    @Test func aNewGrantCanOnlyGoToARoleInForce() async {
        let service = Service()
        var people = Self.person("p1", memberships: ["m1"])
        people.memberships.append(Admin.Membership(id: "m2", role: "teacher", status: "ended"))
        service.pages = [nil: Admin.PeoplePage(items: [people], nextCursor: nil)]
        let model = GrantsModel(service: service)
        await model.load()
        #expect(model.activeMemberships.map(\.id) == ["m1"])
        #expect(model.holders["m2"]?.name == "Person p1")
    }

    // MARK: Audit

    @Test func theNextPageIsAddedAfterTheFirstAndTheFiltersAreSentAsEntered() async {
        let service = Service()
        func event(_ action: String) -> Admin.AuditEvent {
            Admin.AuditEvent(occurredAt: Date(), actorKind: "user", actorName: "A", action: action, reason: nil)
        }
        service.auditPages = [
            nil: Admin.AuditPage(items: [event("grant.created")], nextCursor: "c2"),
            "c2": Admin.AuditPage(items: [event("membership.ended")], nextCursor: nil),
        ]
        let model = AuditModel(service: service)
        model.action = " grant.created "
        model.from = LocalDate(year: 2026, month: 12, day: 1)
        await model.load()
        await model.loadMore()
        #expect(model.items.map(\.action) == ["grant.created", "membership.ended"])
        #expect(model.nextCursor == nil)
        #expect(service.auditCalls.first?.action == "grant.created")
        #expect(service.auditCalls.first?.from == "2026-12-01")
        #expect(service.auditCalls.last?.cursor == "c2")
    }

    @Test func aPeriodThatEndsBeforeItBeginsIsFlagged() {
        let model = AuditModel(service: Service())
        model.from = LocalDate(year: 2026, month: 12, day: 5)
        model.to = LocalDate(year: 2026, month: 12, day: 4)
        #expect(model.periodIsBackwards)
        model.to = LocalDate(year: 2026, month: 12, day: 5)
        #expect(!model.periodIsBackwards)
    }

    @Test func anAuditActionLabelIsLookedUpByItsFluentId() {
        #expect(AdminWords.auditActionKey("membership.ended") == "audit-action-membership-ended")
        #expect(AdminWords.auditActionKey("grant_created") == "audit-action-grant-created")
    }

    // MARK: Support

    @Test func aRefusedSupportGrantKeepsItsRefusalForTheFormAndMakesNoGrant() async throws {
        let service = Service()
        service.supportFailure = Self.refused
        let model = SupportModel(service: service)
        let day = LocalDate(year: 2026, month: 12, day: 6)
        let window = try #require(supportWindow(startDay: day, startClock: AbsenceClock("10:00"), endDay: day, endClock: AbsenceClock("12:00"), zone: Self.paris))
        #expect(await model.create(operatorEmail: "op@example.org", purpose: "Help", window: window) == false)
        #expect(model.createFailure == Self.refused)
        #expect(service.created.isEmpty)
        service.supportFailure = nil
        #expect(await model.create(operatorEmail: "op@example.org", purpose: "Help", window: window))
        #expect(model.createFailure == nil && model.notice == .supportCreated)
        #expect(service.created.first?.endsAt == window.endsAt)
    }
}
