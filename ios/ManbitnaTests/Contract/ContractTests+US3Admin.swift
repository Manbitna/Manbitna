import Foundation
import OpenAPIRuntime
import Testing
import Workspace001
@testable import Manbitna

private typealias Wire = Workspace001.Components.Schemas

/// US3 (T071), administration: every 001 operation the people, grants, support, audit and settings pages
/// call (`Pages/Admin`, `Pages/Settings`; parity P16 to P19). Everything is written to the director's own
/// demo copy and to records this suite creates itself (a person, an invitation, a grant, a campus), so
/// no other test depends on it.
extension ContractTests {
    // MARK: US3 people, invitations, grants (001)

    @Test func directorManagesAPersonAndTheirRole() async throws {
        let director = try await ContractHarness.shared.demo(.director)
        let membershipId = director.membershipId
        let tag = String(UUID().uuidString.prefix(8)).lowercased()

        let person = try await read("createPerson") {
            try await director.api.workspace.createPerson(
                path: .init(membershipId: membershipId),
                body: .json(.init(nameAr: "شخص العقد", email: "ctr-\(tag)@example.test"))
            ).created.body.json
        }
        let changed = try await read("setPersonEmail") {
            try await director.api.workspace.setPersonEmail(
                path: .init(membershipId: membershipId, personId: person.personId),
                body: .json(.init(email: "ctr2-\(tag)@example.test"))
            ).ok.body.json
        }
        #expect(changed.email == "ctr2-\(tag)@example.test")

        let invitation = try await read("createInvitation") {
            try await director.api.workspace.createInvitation(
                path: .init(membershipId: membershipId),
                body: .json(.init(personId: person.personId, role: .teacher, grants: []))
            ).created.body.json
        }
        // Sending again replaces the invitation: the new one is the one to revoke.
        let resent = try await read("resendInvitation") {
            try await director.api.workspace.resendInvitation(
                path: .init(membershipId: membershipId, invitationId: invitation.invitationId)
            ).created.body.json
        }
        #expect(resent.membershipId == invitation.membershipId)

        let grant = try await read("createGrant") {
            try await director.api.workspace.createGrant(
                path: .init(membershipId: membershipId),
                body: .json(.init(membershipId: invitation.membershipId, permission: .contactVisibility, reason: "contract test"))
            ).created.body.json
        }
        let grants = try await read("listGrants") {
            try await director.api.workspace.listGrants(path: .init(membershipId: membershipId)).ok.body.json
        }
        #expect(grants.items.contains { $0.grantId == grant.grantId })
        _ = try await read("revokeGrant") {
            try await director.api.workspace.revokeGrant(
                path: .init(membershipId: membershipId, grantId: grant.grantId), body: .json(.init(reason: "contract test"))
            ).ok.body.json
        }
        let revoked = try await read("revokeInvitation") {
            try await director.api.workspace.revokeInvitation(
                path: .init(membershipId: membershipId, invitationId: resent.invitationId),
                body: .json(.init(reason: "contract test"))
            ).ok.body.json
        }
        #expect(revoked.status == .revoked)

        let people = try await read("listPeople(search)") {
            try await director.api.workspace.listPeople(
                path: .init(membershipId: membershipId), query: .init(q: "شخص العقد")
            ).ok.body.json
        }
        #expect(people.items.contains { $0.personId == person.personId })
    }

    /// Ends a role and its sessions: the finance officer of the director's copy has no other part in
    /// this suite.
    @Test func directorEndsARoleAndItsSessions() async throws {
        let director = try await ContractHarness.shared.demo(.director)
        let membershipId = director.membershipId
        let page = try await read("listPeople(roles)") {
            try await director.api.workspace.listPeople(path: .init(membershipId: membershipId), query: .init(q: "خليفي")).ok.body.json
        }
        let target = try #require(
            page.items.flatMap(\.memberships).first { $0.role == .financeOfficer && $0.status == .active },
            "an active finance officer"
        )
        _ = try await read("endMembershipSessions") {
            try await director.api.workspace.endMembershipSessions(
                path: .init(membershipId: membershipId, targetMembershipId: target.membershipId),
                body: .json(.init(reason: "contract test"))
            ).noContent
        }
        _ = try await read("endMembership") {
            try await director.api.workspace.endMembership(
                path: .init(membershipId: membershipId, targetMembershipId: target.membershipId),
                body: .json(.init(endsOn: Self.isoDay(), reason: "contract test"))
            ).ok.body.json
        }
    }

    @Test func directorReadsTheAuditTrail() async throws {
        let director = try await ContractHarness.shared.demo(.director)
        let membershipId = director.membershipId
        let first = try await read("listAuditEvents") {
            try await director.api.workspace.listAuditEvents(path: .init(membershipId: membershipId), query: .init()).ok.body.json
        }
        #expect(!first.items.isEmpty)
        if let cursor = first.nextCursor {
            _ = try await read("listAuditEvents(next)") {
                try await director.api.workspace.listAuditEvents(
                    path: .init(membershipId: membershipId), query: .init(cursor: cursor)
                ).ok.body.json
            }
        }
        _ = try await read("listAuditEvents(filtered)") {
            try await director.api.workspace.listAuditEvents(
                path: .init(membershipId: membershipId),
                query: .init(action: "grant.created", from: Self.isoDay(offset: -30), to: Self.isoDay(offset: 1))
            ).ok.body.json
        }
    }

    // MARK: US3 settings, campuses, logo (001)

    @Test func directorChangesSettingsAndCampuses() async throws {
        let director = try await ContractHarness.shared.demo(.director)
        let membershipId = director.membershipId
        let catalog = try await read("getBrandingCatalog") {
            try await director.api.workspace.getBrandingCatalog().ok.body.json
        }
        #expect(!catalog.palettes.isEmpty)
        let settings = try await read("getSchoolSettings") {
            try await director.api.workspace.getSchoolSettings(path: .init(membershipId: membershipId)).ok.body.json
        }
        let palette = try #require(catalog.palettes.first { $0.status == .offered })
        let address = "عنوان العقد \(UUID().uuidString.prefix(4))"
        // `nil` must reach the school as an explicit JSON null (that is how a field is cleared), so the
        // optional fields travel as free-form values exactly as the settings page sends them.
        let saved = try await read("updateSchoolSettings") {
            try await director.api.workspace.updateSchoolSettings(
                path: .init(membershipId: membershipId),
                body: .json(.init(
                    nameAr: settings.value1.nameAr, paletteId: palette.id,
                    contactAddress: try OpenAPIValueContainer(unvalidatedValue: address)
                ))
            ).ok.body.json
        }
        #expect(saved.value3.contactAddress == address)
        #expect(saved.value1.palette.id == palette.id)

        let name = "حرم العقد \(UUID().uuidString.prefix(4))"
        let campus = try await read("createCampus") {
            try await director.api.workspace.createCampus(path: .init(membershipId: membershipId), body: .json(.init(name: name)))
                .created.body.json
        }
        let campuses = try await read("listCampuses") {
            try await director.api.workspace.listCampuses(path: .init(membershipId: membershipId)).ok.body.json
        }
        #expect(campuses.contains { $0.campusId == campus.campusId })
        let archived = try await read("archiveCampus") {
            try await director.api.workspace.archiveCampus(
                path: .init(membershipId: membershipId, campusId: campus.campusId), body: .json(.init(reason: "contract test"))
            ).ok.body.json
        }
        #expect(archived.archivedAt != nil)
    }

    /// The logo goes up as raw image bytes (not JSON): a 1 x 1 PNG is enough for the school to accept it.
    @Test func directorUploadsAndRemovesTheLogo() async throws {
        let director = try await ContractHarness.shared.demo(.director)
        let membershipId = director.membershipId
        let uploaded = try await read("uploadSchoolLogo") {
            try await director.api.workspace.uploadSchoolLogo(
                path: .init(membershipId: membershipId), body: .png(HTTPBody(Self.tinyPNG))
            ).ok.body.json
        }
        #expect(uploaded.logoUrl != nil)
        let removed = try await read("deleteSchoolLogo") {
            try await director.api.workspace.deleteSchoolLogo(path: .init(membershipId: membershipId)).ok.body.json
        }
        #expect(removed.logoUrl == nil)
    }

    /// A 1 x 1 opaque PNG.
    private static let tinyPNG = Data(base64Encoded:
        "iVBORw0KGgoAAAANSUhEUgAAAAEAAAABCAIAAACQd1PeAAAADElEQVR4nGP4z8AAAAMBAQDJ/pLvAAAAAElFTkSuQmCC"
    )!
}

extension ContractFixturesTests {
    // MARK: US3 support access (001), needs the platform operator the fixture schools have

    @Test func directorGrantsAndRevokesSupportAccess() async throws {
        let director = try await ContractHarness.shared.fixture(.sidrDirector)
        let membershipId = director.membershipId
        _ = try await read("listSupportGrants") {
            try await director.api.workspace.listSupportGrants(path: .init(membershipId: membershipId)).ok.body.json
        }
        let now = Date()
        _ = try await read("createSupportGrant") {
            try await director.api.workspace.createSupportGrant(
                path: .init(membershipId: membershipId),
                body: .json(.init(
                    operatorEmail: "operator@example.test", purpose: "contract test",
                    startsAt: now.addingTimeInterval(3600), endsAt: now.addingTimeInterval(7200)
                ))
            ).created.body.json
        }
        let grants = try await read("listSupportGrants(after)") {
            try await director.api.workspace.listSupportGrants(path: .init(membershipId: membershipId)).ok.body.json
        }
        let grant = try #require(grants.first { $0.purpose == "contract test" })
        #expect(grant.status == .scheduled)
        _ = try await read("revokeSupportGrant") {
            try await director.api.workspace.revokeSupportGrant(
                path: .init(membershipId: membershipId, supportGrantId: grant.supportGrantId),
                body: .json(.init(reason: "contract test"))
            ).ok.body.json
        }
    }
}
