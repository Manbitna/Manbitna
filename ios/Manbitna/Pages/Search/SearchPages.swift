import SwiftUI

/// School page Search (parity P48; 017 FR-037).
@MainActor
enum SearchPages: PageArea {
    static func view(_ context: PageContext) -> AnyView? {
        guard context.route.page == .Search, let school = context.app.context, let access = context.app.access else { return nil }
        let service = LiveSearchService(
            students: StudentsService.live(context.app, membershipId: school.membershipId),
            scheduling: LiveSchedulingService(api: context.app.api, membershipId: school.membershipId),
            access: access,
            studentLine: { $0.schoolNumber }
        )
        return AnyView(GlobalSearchView(model: GlobalSearchModel(service: service), open: context.open))
    }
}
