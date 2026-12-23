import SwiftUI

/// School pages Settings and Campuses (P17; 001 US2, 012, 015 FR-011, FR-022). The school decides who may
/// change what; nothing here widens it.
@MainActor
enum SettingsPages: PageArea {
    static func view(_ context: PageContext) -> AnyView? {
        let page = context.route.page
        guard page == .Settings || page == .Campuses, let school = context.app.context else { return nil }
        let app = context.app
        let model = SettingsModel(
            service: LiveSettingsService(api: app.api, membershipId: school.membershipId),
            // Looks at the school again, so its new palette and name show everywhere at once.
            onBrandingChanged: { await app.refresh() }
        )
        switch page {
        case .Settings:
            return AnyView(SettingsView(model: model, personName: app.personName ?? ""))
        default:
            return AnyView(CampusesView(model: model, source: LiveQueueSource(api: app.api, membershipId: school.membershipId)))
        }
    }
}
