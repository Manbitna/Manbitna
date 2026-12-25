import Foundation
import Workspace001

// What the people, grants, support and audit pages read and write (001 US3, US5, US6, US7; port of the
// `ManbitnaApi` calls used by Android `admin/`). The pages and models only see the plain values below;
// `LiveAdminService` is the one place that knows the generated client, so tests script the service instead.

enum Admin {
    /// 001 `Grant`. `permission` is a 001 `Permission`; `state` is `active`, `expired` or `revoked` and is only
    /// in the grants list, not in the grants nested in a person's roles.
    struct Grant: Equatable, Sendable, Identifiable {
        var id: String
        var membershipId: String
        var permission: String
        var reason: String?
        var state: String?
        var revokedAt: Date?

        /// What the grant is now; a list answer without `state` reads as active until it was revoked.
        var effectiveState: String { state ?? (revokedAt == nil ? "active" : "revoked") }
        /// Only a grant still in force can be revoked.
        var canRevoke: Bool { revokedAt == nil && state != "revoked" && state != "expired" }
    }

    /// 001 `PersonMembership`. `status` is `invited`, `active` or `ended`.
    struct Membership: Equatable, Sendable, Identifiable {
        var id: String
        var role: String
        var status: String

        /// A role that can still be ended.
        var canManage: Bool { status == "active" || status == "invited" }
    }

    /// 001 `Person`. `email` is absent for a guardian unless the viewer holds `contact_visibility`.
    struct Person: Equatable, Sendable, Identifiable {
        var id: String
        var nameAr: String?
        var nameLatin: String?
        var email: String?
        var memberships: [Membership]
        var insured: Bool? = nil

        var displayName: String {
            if let nameAr, !nameAr.trimmingCharacters(in: .whitespacesAndNewlines).isEmpty { return nameAr }
            return nameLatin ?? ""
        }

        var hasEmail: Bool { !(email ?? "").trimmingCharacters(in: .whitespacesAndNewlines).isEmpty }
    }

    struct PeoplePage: Equatable, Sendable {
        var items: [Person]
        var nextCursor: String?
    }

    /// 001 `Invitation`. `status` is `queued`, `pending`, `accepted`, `expired` or `revoked`.
    struct Invitation: Equatable, Sendable, Identifiable {
        var id: String
        var email: String
        var role: String
        var status: String

        /// Only an invitation whose link may still be used can be sent again or revoked.
        var isOpen: Bool { status == "pending" || status == "queued" }
    }

    /// 001 `AuditEvent`. `actorKind` is `user`, `operator` or `system`.
    struct AuditEvent: Equatable, Sendable, Identifiable {
        let id = UUID()
        var occurredAt: Date
        var actorKind: String
        var actorName: String?
        var action: String
        var reason: String?
    }

    struct AuditPage: Equatable, Sendable {
        var items: [AuditEvent]
        var nextCursor: String?
    }

    /// 001 `SupportGrant`. `status` is `scheduled`, `active`, `expired` or `revoked`.
    struct SupportGrant: Equatable, Sendable, Identifiable {
        var id: String
        var operatorName: String
        var purpose: String
        var startsAt: Date
        var endsAt: Date
        var status: String
    }

    /// 001 `InvitationCreate`.
    struct InvitationRequest: Equatable, Sendable {
        var personId: String
        var role: String
        var grants: [String]
        var startsOn: String?
        var endsOn: String?
        var photo: String? = nil
    }
}

protocol AdminService: Sendable {
    func people(query: String?, cursor: String?) async throws(APIError) -> Admin.PeoplePage
    /// The people of the data view (046): `view`, `q`, `show`, `role`.
    func peopleList(_ query: [String: String], cursor: String?) async throws(APIError) -> MbDataPage<Admin.Person>
    func printPeople(_ state: MbDataViewState) async throws(APIError) -> Data
    func createPerson(nameAr: String?, nameLatin: String?, email: String?) async throws(APIError) -> Admin.Person
    func setEmail(personId: String, email: String?) async throws(APIError) -> Admin.Person
    func invite(_ request: Admin.InvitationRequest) async throws(APIError) -> Admin.Invitation
    func revokeInvitation(id: String, reason: String) async throws(APIError) -> Admin.Invitation
    func resendInvitation(id: String) async throws(APIError) -> Admin.Invitation
    func endMembership(target: String, endsOn: String, reason: String) async throws(APIError)
    func endSessions(target: String, reason: String) async throws(APIError)

    func grants() async throws(APIError) -> [Admin.Grant]
    func createGrant(membershipId: String, permission: String, reason: String) async throws(APIError)
    func revokeGrant(id: String, reason: String) async throws(APIError)

    func audit(action: String?, from: String?, to: String?, cursor: String?) async throws(APIError) -> Admin.AuditPage

    func supportGrants() async throws(APIError) -> [Admin.SupportGrant]
    func createSupportGrant(operatorEmail: String, purpose: String, startsAt: Date, endsAt: Date) async throws(APIError)
    func revokeSupportGrant(id: String, reason: String) async throws(APIError)
}

// MARK: - Live

private typealias Wire = Workspace001.Components.Schemas

private extension Admin.Grant {
    init(_ g: Wire.Grant) {
        self.init(
            id: g.grantId, membershipId: g.membershipId, permission: g.permission.rawValue, reason: g.reason,
            state: g.state?.rawValue, revokedAt: g.revokedAt
        )
    }
}

private extension Admin.Person {
    init(_ p: Wire.Person) {
        self.init(
            id: p.personId, nameAr: p.nameAr, nameLatin: p.nameLatin, email: p.email,
            memberships: p.memberships.map { Admin.Membership(id: $0.membershipId, role: $0.role.rawValue, status: $0.status.rawValue) },
            insured: p.insured
        )
    }
}

private extension Admin.Invitation {
    init(_ i: Wire.Invitation) {
        self.init(id: i.invitationId, email: i.email, role: i.role.rawValue, status: i.status.rawValue)
    }
}

extension AdminService {
    func peopleList(_ query: [String: String], cursor: String?) async throws(APIError) -> MbDataPage<Admin.Person> {
        let page = try await people(query: query["q"], cursor: cursor)
        return MbDataPage(items: page.items, nextCursor: page.nextCursor, total: page.items.count)
    }
    func printPeople(_ state: MbDataViewState) async throws(APIError) -> Data { Data() }
}

struct LiveAdminService: AdminService {
    let client: Workspace001.Client
    let membershipId: String

    private var path: Operations.ListPeople.Input.Path { .init(membershipId: membershipId) }

    func people(query: String?, cursor: String?) async throws(APIError) -> Admin.PeoplePage {
        try await API.run {
            let page = try await client.listPeople(path: path, query: .init(q: query, cursor: cursor)).ok.body.json
            return Admin.PeoplePage(items: page.items.map(Admin.Person.init), nextCursor: page.nextCursor)
        }
    }

    func peopleList(_ q: [String: String], cursor: String?) async throws(APIError) -> MbDataPage<Admin.Person> {
        try await API.run {
            let page = try await client.listPeople(
                path: path,
                query: .init(
                    q: q["q"], role: q["role"].flatMap { .init(rawValue: $0) }, show: q["show"].flatMap { .init(rawValue: $0) },
                    insurance: q["insurance"].flatMap { .init(rawValue: $0) }, cursor: cursor,
                    view: q["view"].flatMap { .init(rawValue: $0) }
                )
            ).ok.body.json
            return MbDataPage(
                items: page.items.map(Admin.Person.init), nextCursor: page.nextCursor,
                views: (page.views ?? []).map { ($0.key, $0.count) }, total: page.total ?? page.items.count
            )
        }
    }

    func printPeople(_ state: MbDataViewState) async throws(APIError) -> Data {
        // The school's list opens on the staff; the API's default is everyone.
        var filters = state.filters
        if filters["show"] == nil && filters["role"] == nil { filters["show"] = "staff" }
        let body = Wire.ListPrint(
            view: state.view, q: state.q.isEmpty ? nil : state.q, sort: state.sort,
            filters: .init(additionalProperties: filters), ids: Array(state.ids), all: state.all
        )
        return try await API.run {
            let pdf = try await client.printPeople(path: .init(membershipId: membershipId), body: .json(body)).ok.body.pdf
            return try await Data(collecting: pdf, upTo: 16 << 20)
        }
    }

    func createPerson(nameAr: String?, nameLatin: String?, email: String?) async throws(APIError) -> Admin.Person {
        try await API.run {
            let body = Wire.PersonCreate(nameAr: nameAr, nameLatin: nameLatin, email: email)
            return Admin.Person(try await client.createPerson(path: .init(membershipId: membershipId), body: .json(body)).created.body.json)
        }
    }

    func setEmail(personId: String, email: String?) async throws(APIError) -> Admin.Person {
        try await API.run {
            Admin.Person(
                try await client.setPersonEmail(
                    path: .init(membershipId: membershipId, personId: personId), body: .json(.init(email: email))
                ).ok.body.json
            )
        }
    }

    func invite(_ request: Admin.InvitationRequest) async throws(APIError) -> Admin.Invitation {
        try await API.run {
            guard let role = Wire.Role(rawValue: request.role) else { throw APIError.transport(.unrecognized) }
            let body = Wire.InvitationCreate(
                personId: request.personId, role: role, grants: request.grants.compactMap(Wire.Permission.init(rawValue:)),
                startsOn: request.startsOn, endsOn: request.endsOn, photo: request.photo
            )
            return Admin.Invitation(try await client.createInvitation(path: .init(membershipId: membershipId), body: .json(body)).created.body.json)
        }
    }

    func revokeInvitation(id: String, reason: String) async throws(APIError) -> Admin.Invitation {
        try await API.run {
            Admin.Invitation(
                try await client.revokeInvitation(
                    path: .init(membershipId: membershipId, invitationId: id), body: .json(.init(reason: reason))
                ).ok.body.json
            )
        }
    }

    func resendInvitation(id: String) async throws(APIError) -> Admin.Invitation {
        try await API.run {
            Admin.Invitation(
                try await client.resendInvitation(path: .init(membershipId: membershipId, invitationId: id)).created.body.json
            )
        }
    }

    func endMembership(target: String, endsOn: String, reason: String) async throws(APIError) {
        try await API.run {
            _ = try await client.endMembership(
                path: .init(membershipId: membershipId, targetMembershipId: target),
                body: .json(.init(endsOn: endsOn, reason: reason))
            ).ok
        }
    }

    func endSessions(target: String, reason: String) async throws(APIError) {
        try await API.run {
            _ = try await client.endMembershipSessions(
                path: .init(membershipId: membershipId, targetMembershipId: target), body: .json(.init(reason: reason))
            ).noContent
        }
    }

    func grants() async throws(APIError) -> [Admin.Grant] {
        try await API.run {
            try await client.listGrants(path: .init(membershipId: membershipId)).ok.body.json.items.map(Admin.Grant.init)
        }
    }

    func createGrant(membershipId target: String, permission: String, reason: String) async throws(APIError) {
        try await API.run {
            guard let permission = Wire.Permission(rawValue: permission) else { throw APIError.transport(.unrecognized) }
            _ = try await client.createGrant(
                path: .init(membershipId: membershipId),
                body: .json(.init(membershipId: target, permission: permission, reason: reason))
            ).created
        }
    }

    func revokeGrant(id: String, reason: String) async throws(APIError) {
        try await API.run {
            _ = try await client.revokeGrant(
                path: .init(membershipId: membershipId, grantId: id), body: .json(.init(reason: reason))
            ).ok
        }
    }

    func audit(action: String?, from: String?, to: String?, cursor: String?) async throws(APIError) -> Admin.AuditPage {
        try await API.run {
            let page = try await client.listAuditEvents(
                path: .init(membershipId: membershipId), query: .init(action: action, from: from, to: to, cursor: cursor)
            ).ok.body.json
            let items = page.items.map {
                Admin.AuditEvent(
                    occurredAt: $0.occurredAt, actorKind: $0.actorKind.rawValue, actorName: $0.actorName, action: $0.action,
                    reason: $0.reason
                )
            }
            return Admin.AuditPage(items: items, nextCursor: page.nextCursor)
        }
    }

    func supportGrants() async throws(APIError) -> [Admin.SupportGrant] {
        try await API.run {
            try await client.listSupportGrants(path: .init(membershipId: membershipId)).ok.body.json.map {
                Admin.SupportGrant(
                    id: $0.supportGrantId, operatorName: $0.operatorName, purpose: $0.purpose, startsAt: $0.startsAt,
                    endsAt: $0.endsAt, status: $0.status.rawValue
                )
            }
        }
    }

    func createSupportGrant(operatorEmail: String, purpose: String, startsAt: Date, endsAt: Date) async throws(APIError) {
        try await API.run {
            _ = try await client.createSupportGrant(
                path: .init(membershipId: membershipId),
                body: .json(.init(operatorEmail: operatorEmail, purpose: purpose, startsAt: startsAt, endsAt: endsAt))
            ).created
        }
    }

    func revokeSupportGrant(id: String, reason: String) async throws(APIError) {
        try await API.run {
            _ = try await client.revokeSupportGrant(
                path: .init(membershipId: membershipId, supportGrantId: id), body: .json(.init(reason: reason))
            ).ok
        }
    }
}
