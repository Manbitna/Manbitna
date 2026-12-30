import Foundation

/// 038's card types in the office home's «يحتاج انتباهك» list (FR-046, 027 FR-033; Android `PresenceCards`). The
/// school builds each card for the viewer, words and order included: an escalated card's action is «اتصال»
/// (`presence_call`) only for a viewer holding the contact permission, otherwise «ردود الأولياء». The app maps
/// the kinds to icons and the routes to pages.
enum PresenceCards {
    static let icons: [String: String] = [
        "presence_escalated": "phone",
        "presence_urgent": "triangle-alert",
        "presence_follow_up": "calendar",
        "session_cancelled_by_teacher": "triangle-alert",
    ]

    /// `presence_call` opens the tracking page, whose guardian rows hold the call buttons. `presence_request` is the
    /// staff alert carrier's route of an escalation push (id = the request), which opens the office's tracking.
    static let routes: [String: @Sendable (String?) -> SchoolRoute?] = [
        "presence_request": { id in id.map { SchoolRoute(.PresenceRequest, id: $0) } },
        "presence_tracking": { id in id.map { SchoolRoute(.PresenceRequest, id: $0) } },
        "presence_call": { id in id.map { SchoolRoute(.PresenceRequest, id: $0) } },
        // FR-058: a lesson its teacher cancelled (review/cancel screen), and a dated session alert (register).
        "session_cancellation": { id in id.map { SchoolRoute(.SessionCancellation, id: $0) } },
        "session": { id in id.map { SchoolRoute(.Register, id: $0) } },
        // 059: fallback for teachers when no upcoming session exists.
        "student": { id in id.map { SchoolRoute(.StudentRecord, id: $0) } },
        "presence_group": { id in id.map { SchoolRoute(.PresenceGroup, id: $0) } },
    ]
}
