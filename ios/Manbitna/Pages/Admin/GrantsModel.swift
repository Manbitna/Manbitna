import Foundation
import Observation

/// What a saved change on the grants and support pages tells the person.
enum GrantsNotice: Equatable {
    case grantCreated, grantRevoked, accessEnded
}

/// Permission grants (001 US6, FR-017, FR-020, FR-025): the school's grants, and the people who hold them.
@Observable @MainActor
final class GrantsModel: Failing {
    var loading = false
    var failure: APIError?
    private(set) var grants: [Admin.Grant] = []
    private(set) var people: [Admin.Person] = []
    private(set) var notice: GrantsNotice?
    private(set) var answered = false

    @ObservationIgnored private let service: any AdminService

    init(service: any AdminService) {
        self.service = service
    }

    func clearNotice() { notice = nil }

    func load() async {
        await attempt { try await reload() }
    }

    private func reload() async throws {
        let loadedGrants = try await service.grants()
        // Every page: a holder on a later page would otherwise read as unknown and could not be chosen.
        var loadedPeople: [Admin.Person] = []
        var cursor: String?
        repeat {
            // Grants go to staff only.
            let page = try await service.peopleList(["show": "staff"], cursor: cursor)
            loadedPeople += page.items
            cursor = page.nextCursor
        } while cursor != nil && loadedPeople.count < 2000
        grants = loadedGrants
        people = loadedPeople
        answered = true
    }

    /// Who holds a grant: the person's name and the role in words (never an id), nil when unknown.
    var holders: [String: (name: String, role: String)] {
        var result: [String: (name: String, role: String)] = [:]
        for person in people {
            for membership in person.memberships { result[membership.id] = (person.displayName, membership.role) }
        }
        return result
    }

    struct Holder: Equatable, Identifiable {
        var id: String
        var name: String
        var role: String
        var permissions: [String]
    }

    /// Whom a new grant can go to: the roles in force that at least one permission applies to, by name (057 FR-016).
    var grantable: [Holder] {
        people.flatMap { person in
            person.memberships.filter { $0.status == "active" && !$0.applicablePermissions.isEmpty }
                .map { Holder(id: $0.id, name: person.displayName, role: $0.role, permissions: $0.applicablePermissions) }
        }
        .sorted { $0.name.compare($1.name, locale: Locale(identifier: "ar")) == .orderedAscending }
    }

    @discardableResult
    func create(membershipId: String, permission: String, reason: String) async -> Bool {
        notice = nil
        let ok = await attempt {
            try await service.createGrant(
                membershipId: membershipId, permission: permission, reason: reason.trimmingCharacters(in: .whitespacesAndNewlines)
            )
            try await reload()
        }
        if ok { notice = .grantCreated }
        return ok
    }

    @discardableResult
    func revoke(id: String, reason: String) async -> Bool {
        notice = nil
        let ok = await attempt {
            try await service.revokeGrant(id: id, reason: reason.trimmingCharacters(in: .whitespacesAndNewlines))
            try await reload()
        }
        if ok { notice = .grantRevoked }
        return ok
    }
}

/// The operators who opened the school (053 US3).
@Observable @MainActor
final class SupportModel: Failing {
    var loading = false
    var failure: APIError?
    private(set) var accesses: [Admin.SchoolAccess] = []
    private(set) var notice: GrantsNotice?
    private(set) var answered = false

    @ObservationIgnored private let service: any AdminService

    init(service: any AdminService) {
        self.service = service
    }

    func clearNotice() { notice = nil }

    func load() async {
        if await attempt({ accesses = try await service.schoolAccesses() }) { answered = true }
    }

    @discardableResult
    func end(id: String) async -> Bool {
        notice = nil
        let ok = await attempt {
            try await service.endSchoolAccess(id: id)
            accesses = try await service.schoolAccesses()
        }
        if ok { notice = .accessEnded }
        return ok
    }
}
