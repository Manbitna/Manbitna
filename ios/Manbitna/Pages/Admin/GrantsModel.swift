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
            let page = try await service.people(query: nil, cursor: cursor)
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

    /// The roles a new grant can go to: only those in force.
    var activeMemberships: [(id: String, name: String, role: String)] {
        people.flatMap { person in
            person.memberships.filter { $0.status == "active" }.map { (id: $0.id, name: person.displayName, role: $0.role) }
        }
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
