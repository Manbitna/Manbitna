import Foundation
import Testing
@testable import Manbitna

/// Administration logic (P16, P18, P19; 001 US3, US5, US6, US7; 015 FR-041): the support window on the school's
/// clock, and what the models keep after each answer of the school.
@MainActor
struct AdminTests {
    // MARK: Scripted service

    fileprivate final class Service: AdminService, @unchecked Sendable {
        private let lock = NSLock()
        private var _peopleCalls: [(query: String?, cursor: String?)] = []
        private var _created: [(operatorEmail: String, startsAt: Date, endsAt: Date)] = []
        private var _auditCalls: [(action: String?, from: String?, to: String?, cursor: String?)] = []
        var pages: [String?: Admin.PeoplePage] = [nil: Admin.PeoplePage(items: [], nextCursor: nil)]
        var inviteStatus = "pending"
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

        func inviteMany(_ whom: InviteMany, preview: Bool) async throws(APIError) -> InviteManyResult { InviteManyResult() }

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

        func schoolAccesses() async throws(APIError) -> [Admin.SchoolAccess] { [] }
        func endSchoolAccess(id: String) async throws(APIError) {}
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

    // MARK: People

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

    /// 057 FR-016: only a role in force that a permission means something for, with those permissions.
    @Test func aNewGrantCanOnlyGoToARoleInForceThatAPermissionAppliesTo() async {
        let service = Service()
        var people = Self.person("p1", memberships: ["m1"])
        people.memberships[0].applicablePermissions = ["contact_visibility"]
        people.memberships.append(Admin.Membership(id: "m2", role: "teacher", status: "ended", applicablePermissions: ["contact_visibility"]))
        people.memberships.append(Admin.Membership(id: "m3", role: "guardian", status: "active"))
        service.pages = [nil: Admin.PeoplePage(items: [people], nextCursor: nil)]
        let model = GrantsModel(service: service)
        await model.load()
        #expect(model.grantable.map(\.id) == ["m1"] && model.grantable.first?.permissions == ["contact_visibility"])
        #expect(model.holders["m2"]?.name == "Person p1")
    }

    // MARK: Audit

    @Test func anAuditActionLabelIsLookedUpByItsFluentId() {
        #expect(AdminWords.auditActionKey("membership.ended") == "audit-action-membership-ended")
        #expect(AdminWords.auditActionKey("grant_created") == "audit-action-grant-created")
    }
}

extension AdminTests {
    /// 057 FR-008: one tap sends once; an earlier invitation is never offered for undo.
    @Test func oneTapSendsAndAsksOnlyWhenItMust() async {
        let inviter = Inviter(service: Service())
        let l10n = L10n(.en)
        let account = InviteAccount(state: "none")!
        await inviter.send(.init(personId: "p", name: "Wassim", account: account, role: "teacher"), role: "teacher", l10n: l10n)
        #expect(inviter.revision == 1)
        #expect(inviter.toast.current?.actionLabel != nil)
        inviter.tap(.init(personId: "p", name: "Wassim", account: account, role: nil), l10n)
        #expect(inviter.form != nil)
        #expect(inviteGrants(for: "guardian").isEmpty)
    }
}
