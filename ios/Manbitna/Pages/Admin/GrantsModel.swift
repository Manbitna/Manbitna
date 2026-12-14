import Foundation
import Observation

/// What a saved change on the grants and support pages tells the person.
enum GrantsNotice: Equatable {
    case grantCreated, grantRevoked, supportCreated, supportRevoked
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

/// The audit trail with its filters and cursor paging (001 FR-020, FR-025). Read only: history is never rewritten.
@Observable @MainActor
final class AuditModel: Failing {
    var loading = false
    var failure: APIError?
    var action = ""
    var from: LocalDate?
    var to: LocalDate?
    private(set) var items: [Admin.AuditEvent] = []
    private(set) var nextCursor: String?
    private(set) var answered = false

    @ObservationIgnored private let service: any AdminService

    init(service: any AdminService) {
        self.service = service
    }

    /// The period ends before it begins: the school would refuse it, so it is not sent.
    var periodIsBackwards: Bool { adminEndsBeforeStart(start: from, end: to) }

    func load() async {
        await fetch(cursor: nil, append: false)
    }

    func loadMore() async {
        guard let nextCursor else { return }
        await fetch(cursor: nextCursor, append: true)
    }

    private func fetch(cursor: String?, append: Bool) async {
        let requestedAction = action
        let requestedFrom = from
        let requestedTo = to
        let ok = await attempt {
            let page = try await service.audit(
                action: requestedAction.adminNilIfBlank, from: requestedFrom?.absenceISO, to: requestedTo?.absenceISO, cursor: cursor
            )
            guard !Task.isCancelled, requestedAction == action, requestedFrom == from, requestedTo == to else { return }
            items = append ? items + page.items : page.items
            nextCursor = page.nextCursor
        }
        if ok { answered = true }
    }
}

/// Time-limited platform support grants (001 US7, FR-021, FR-022, FR-025). The seven-day limit and every other
/// check stay with the school, which rechecks each grant.
@Observable @MainActor
final class SupportModel: Failing {
    var loading = false
    var failure: APIError?
    private(set) var grants: [Admin.SupportGrant] = []
    private(set) var notice: GrantsNotice?
    private(set) var answered = false
    /// The refusal of the creation form, kept apart from the list's failure so the form shows it beside its button.
    private(set) var createFailure: APIError?
    private(set) var creating = false

    @ObservationIgnored private let service: any AdminService

    init(service: any AdminService) {
        self.service = service
    }

    func clearNotice() { notice = nil }

    func clearCreateFailure() { createFailure = nil }

    func load() async {
        if await attempt({ grants = try await service.supportGrants() }) { answered = true }
    }

    /// True when the grant was made; otherwise the form stays as it was and `createFailure` says why.
    @discardableResult
    func create(operatorEmail: String, purpose: String, window: SupportWindow) async -> Bool {
        creating = true
        createFailure = nil
        defer { creating = false }
        do throws(APIError) {
            try await service.createSupportGrant(
                operatorEmail: operatorEmail, purpose: purpose, startsAt: window.startsAt, endsAt: window.endsAt
            )
        } catch {
            createFailure = error
            return false
        }
        notice = .supportCreated
        await load()
        return true
    }

    @discardableResult
    func revoke(id: String, reason: String) async -> Bool {
        notice = nil
        let ok = await attempt {
            try await service.revokeSupportGrant(id: id, reason: reason.trimmingCharacters(in: .whitespacesAndNewlines))
            grants = try await service.supportGrants()
        }
        if ok { notice = .supportRevoked }
        return ok
    }
}
