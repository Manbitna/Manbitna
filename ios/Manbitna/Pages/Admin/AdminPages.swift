import SwiftUI

/// School pages PeopleAdmin, MembershipManage, Grants, Support, Audit (US3). Settings and Campuses (P17) belong to
/// `Pages/Settings` and are answered `nil` here. Access is decided by `SchoolAccess` before a page is built and by
/// the school on every read; nothing here widens it.
@MainActor
enum AdminPages: PageArea {
    static func view(_ context: PageContext) -> AnyView? {
        guard let page = pageView(context) else { return nil }
        return AnyView(page.environment(\.schoolWeekendDays, context.app.weekendDays.map(Set.init)))
    }

    private static func pageView(_ context: PageContext) -> AnyView? {
        let route = context.route
        switch route.page {
        case .PeopleAdmin, .MembershipManage, .Grants, .Support, .Audit: break
        default: return nil
        }
        guard let membershipId = context.app.context?.membershipId else { return nil }
        let kit = AdminKit(context, membershipId: membershipId)
        switch route.page {
        case .PeopleAdmin:
            return AnyView(PeopleAdminView(kit: kit))
        case .MembershipManage:
            guard let personId = route.id, let targetId = route.relatedId else { return nil }
            return AnyView(AbsenceRouteLoad(load: { () async throws(APIError) -> AdminMembershipTarget in
                try await loadMembershipTarget(kit: kit, personId: personId, membershipId: targetId)
            }) { target in
                MembershipManageView(kit: kit, target: target)
            })
        case .Grants:
            return AnyView(GrantsView(kit: kit))
        case .Support:
            return AnyView(SupportView(kit: kit))
        case .Audit:
            return AnyView(AuditView(kit: kit))
        default:
            return nil
        }
    }
}
