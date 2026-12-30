import SwiftUI

/// School page Search: Spotlight (044).
@MainActor
enum SearchPages: PageArea {
    static func view(_ context: PageContext) -> AnyView? {
        guard context.route.page == .Search, let school = context.app.context, let access = context.app.access else { return nil }
        let service = LiveSpotlightService(api: context.app.api, membershipId: school.membershipId)
        // Behaviour notes are written by teachers and the director (040).
        let notes = ["teacher", "director"].contains(access.role)
            ? BehaviourService(api: context.app.api, membershipId: school.membershipId) : nil
        let app = context.app
        // A note form chosen under another role: the switch is done, the form opens here.
        let resume = app.spotlightHandoff.flatMap { $0.membershipId == school.membershipId ? $0.target : nil }
        return AnyView(SpotlightView(
            model: SpotlightModel(service: service) {
                spotlightOpens($0, role: access.role, allows: access.allows, writesNotes: notes != nil)
            }, role: access.role, allows: access.allows, open: context.open, notes: notes,
            openAs: { handoff in
                app.spotlightHandoff = handoff
                Task {
                    await app.switchContext(to: handoff.membershipId)
                    // The role ended or could not be opened: nothing opens (FR-023).
                    if app.context?.membershipId != handoff.membershipId { app.spotlightHandoff = nil }
                }
            },
            resume: resume, resumed: { app.spotlightHandoff = nil }
        ))
    }
}
