import SwiftUI

/// What a school page gets from the shell: the app (session, context, API), its route, and navigation.
/// Pages never open a page the role may not open (`open` checks `SchoolAccess` again).
@MainActor
struct PageContext {
    let app: AppModel
    let route: SchoolRoute
    let open: (SchoolRoute) -> Void
    let back: () -> Void
}

/// One area of school pages (parity contract rows). Each area answers only for its own pages.
@MainActor
protocol PageArea {
    static func view(_ context: PageContext) -> AnyView?
}

/// Routes a page to the area that owns it; a page no area builds yet stays `PendingPageView`.
@MainActor
enum SchoolPageRouter {
    static let areas: [any PageArea.Type] = [
        RegisterPages.self, InboxPages.self, FamilyPages.self, StudentPages.self, StaffPages.self,
        AbsenceCoverPages.self, OfficeAttendancePages.self, AdminPages.self, SettingsPages.self, DemoPages.self,
        TuitionPages.self,
        SearchPages.self,
        InventoryPages.self,
        ActivitiesPages.self,
        SuggestionsPages.self,
        ScanPages.self,
        PaperPages.self, // 059
        ConversationsPages.self,
        ExtraSessionPages.self,
        PresencePages.self, // 038
        SessionCancelPages.self, // 038
        NotificationCenterPages.self,
        BehaviourPages.self, // 040 behaviour notes
        AbsenceNoticesPages.self,
    ]

    static func view(_ context: PageContext) -> AnyView? {
        for area in areas { if let view = area.view(context) { return view } }
        return nil
    }
}
