import SwiftUI

/// School page Search: Spotlight (043).
@MainActor
enum SearchPages: PageArea {
    static func view(_ context: PageContext) -> AnyView? {
        guard context.route.page == .Search, let school = context.app.context, let access = context.app.access else { return nil }
        let service = LiveSpotlightService(api: context.app.api, membershipId: school.membershipId)
        // Behaviour notes are written by teachers and the director (040).
        let notes = ["teacher", "director"].contains(access.role)
            ? BehaviourService(api: context.app.api, membershipId: school.membershipId) : nil
        return AnyView(SpotlightView(
            model: SpotlightModel(service: service), role: access.role, allows: access.allows, open: context.open, notes: notes
        ))
    }
}
