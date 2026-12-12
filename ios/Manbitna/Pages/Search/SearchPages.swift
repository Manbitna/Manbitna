import SwiftUI

/// School page Search (parity P48; 017 FR-037).
@MainActor
enum SearchPages: PageArea {
    static func view(_ context: PageContext) -> AnyView? {
        guard context.route.page == .Search, let school = context.app.context, context.app.access != nil else { return nil }
        let service = LiveSearchService(api: context.app.api, membershipId: school.membershipId)
        return AnyView(GlobalSearchView(model: GlobalSearchModel(service: service), open: context.open))
    }
}
