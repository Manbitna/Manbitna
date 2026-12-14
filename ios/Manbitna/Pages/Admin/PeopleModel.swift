import Foundation
import Observation

// State holders of the administration pages (001 US3, US5, US6, US7; port of Android `PeopleViewModel` and the
// state the other `admin/` screens keep in `remember`). The school checks every rule again; what is checked
// here is only what lets the person see a mistake at the action.

extension String {
    /// The text without the spaces around it; nil when nothing is left, as the school reads an empty field.
    var adminNilIfBlank: String? {
        let trimmed = trimmingCharacters(in: .whitespacesAndNewlines)
        return trimmed.isEmpty ? nil : trimmed
    }

    /// A reason the school accepts: at least 3 characters once trimmed (001 FR-025).
    var isAdminReason: Bool { trimmingCharacters(in: .whitespacesAndNewlines).count >= 3 }
}

/// What a saved change tells the person (Fluent `person-created`, `invite-*`, `saved-notice`).
enum PeopleNotice: Equatable {
    case personCreated, inviteSent, inviteQueued, inviteRevoked, inviteResent, saved
}

/// Roles an invitation can offer, and the permissions it can start with, in the order the forms list them.
enum AdminChoices {
    static let roles = ["director", "administrator", "teacher", "finance_officer", "guardian", "student"]
    static let invitationGrants = ["manage_roles", "tuition", "salary_visibility", "contact_visibility", "cover_announcements"]
    /// The permissions the grants page can give (Android `SENSITIVE_PERMISSIONS`).
    static let grantPermissions = ["tuition", "salary_visibility", "contact_visibility", "cover_announcements", "manage_roles"]
}

/// Whether an optional end day falls before an optional start day, the one order mistake the forms flag.
func adminEndsBeforeStart(start: LocalDate?, end: LocalDate?) -> Bool {
    guard let start, let end else { return false }
    return end < start
}

/// People and invitations (001 FR-006, FR-007, FR-025).
@Observable @MainActor
final class PeopleModel: Failing {
    var loading = false
    var failure: APIError?
    private(set) var query = ""
    private(set) var people: [Admin.Person] = []
    private(set) var recentInvitations: [Admin.Invitation] = []
    private(set) var notice: PeopleNotice?
    /// The list has been asked for at least once, so "no people" is an answer and not a wait.
    private(set) var answered = false

    @ObservationIgnored private let service: any AdminService

    init(service: any AdminService) {
        self.service = service
    }

    func clearNotice() { notice = nil }

    func load(_ text: String? = nil) async {
        if let text { query = text }
        await attempt { try await reload() }
    }

    private func reload() async throws {
        let requested = query
        let result = try await service.people(query: requested.adminNilIfBlank, cursor: nil).items
        guard !Task.isCancelled, requested == query else { return }
        people = result
        answered = true
    }

    @discardableResult
    func createPerson(nameAr: String, nameLatin: String, email: String) async -> Bool {
        notice = nil
        let ok = await attempt {
            _ = try await service.createPerson(nameAr: nameAr.adminNilIfBlank, nameLatin: nameLatin.adminNilIfBlank, email: email.adminNilIfBlank)
            try await reload()
        }
        if ok { notice = .personCreated }
        return ok
    }

    @discardableResult
    func updateEmail(personId: String, email: String) async -> Bool {
        notice = nil
        let ok = await attempt {
            _ = try await service.setEmail(personId: personId, email: email.adminNilIfBlank)
            try await reload()
        }
        if ok { notice = .saved }
        return ok
    }

    @discardableResult
    func invite(personId: String, role: String, grants: [String], startsOn: String?, endsOn: String?, photo: String? = nil) async -> Bool {
        notice = nil
        let ok = await attempt {
            let sent = try await service.invite(Admin.InvitationRequest(
                personId: personId, role: role, grants: grants, startsOn: startsOn?.adminNilIfBlank,
                endsOn: endsOn?.adminNilIfBlank, photo: photo
            ))
            notice = sent.status == "queued" ? .inviteQueued : .inviteSent
            recentInvitations = [sent] + recentInvitations.filter { $0.id != sent.id }
            try await reload()
        }
        return ok
    }

    @discardableResult
    func revokeInvitation(id: String, reason: String) async -> Bool {
        notice = nil
        return await attempt {
            let updated = try await service.revokeInvitation(id: id, reason: reason.trimmingCharacters(in: .whitespacesAndNewlines))
            notice = .inviteRevoked
            recentInvitations = recentInvitations.map { $0.id == updated.id ? updated : $0 }
            try await reload()
        }
    }

    @discardableResult
    func resendInvitation(id: String) async -> Bool {
        notice = nil
        return await attempt {
            let replacement = try await service.resendInvitation(id: id)
            notice = .inviteResent
            recentInvitations = [replacement] + recentInvitations.filter { $0.id != id }
            try await reload()
        }
    }
}

/// Ending a role and its sessions (001 US5, FR-018, FR-019), with the person and role the route names.
@Observable @MainActor
final class MembershipManageModel: Failing {
    var loading = false
    var failure: APIError?
    /// What went wrong with the end-role request, and with the end-sessions request, each beside its own button.
    private(set) var endFailure: APIError?
    private(set) var sessionsFailure: APIError?
    private(set) var sessionsEnded = false
    private(set) var ended = false

    @ObservationIgnored private let service: any AdminService

    init(service: any AdminService) {
        self.service = service
    }

    /// The person and the role a route names: the school's people are read page by page until both are found.
    static func find(personId: String, membershipId: String, in service: any AdminService) async throws(APIError) -> (Admin.Person, Admin.Membership)? {
        var cursor: String?
        repeat {
            let page = try await service.people(query: nil, cursor: cursor)
            if let person = page.items.first(where: { $0.id == personId }),
               let target = person.memberships.first(where: { $0.id == membershipId }) {
                return (person, target)
            }
            cursor = page.nextCursor
        } while cursor != nil
        return nil
    }

    @discardableResult
    func end(target: String, endsOn: String, reason: String) async -> Bool {
        endFailure = nil
        sessionsFailure = nil
        sessionsEnded = false
        let ok = await attempt {
            try await service.endMembership(target: target, endsOn: endsOn, reason: reason.trimmingCharacters(in: .whitespacesAndNewlines))
        }
        endFailure = failure
        if ok { ended = true }
        return ok
    }

    @discardableResult
    func endSessions(target: String, reason: String) async -> Bool {
        endFailure = nil
        sessionsFailure = nil
        sessionsEnded = false
        let ok = await attempt {
            try await service.endSessions(target: target, reason: reason.trimmingCharacters(in: .whitespacesAndNewlines))
        }
        sessionsFailure = failure
        sessionsEnded = ok
        return ok
    }
}
