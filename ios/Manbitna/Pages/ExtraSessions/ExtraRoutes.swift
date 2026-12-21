import Foundation

/// 039 R13, staff-alert carrier: where a staff push for an extra session opens (route key `extra_session`,
/// id = the session). The direction opens the list with that session's sheet; a teacher the dated session page.
/// `PendingStaffAlert.opening` calls it: the shared registry maps a key to one page, and this one depends on the role.
enum ExtraSessionAlert {
    static let routeKey = "extra_session"

    static func route(id: String?, access: SchoolAccess) -> SchoolRoute? {
        guard let id, !id.isEmpty else { return nil }
        if access.office { return SchoolRoute(.ExtraSessions, id: id) }
        return access.allows(.Register) ? SchoolRoute(.Register, id: id) : nil
    }
}
