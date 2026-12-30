import SwiftUI

/// School pages PresenceRequest (the guardian's detail, or the office's tracking), PresenceGroup and PresenceCompose
/// (038; Android `presence/`).
@MainActor
enum PresencePages: PageArea {
    static func view(_ context: PageContext) -> AnyView? {
        let route = context.route
        guard [.PresenceRequest, .PresenceCompose, .PresenceGroup].contains(route.page),
              let id = route.id, let membershipId = context.app.context?.membershipId
        else { return nil }
        let service = LivePresenceService(api: context.app.api, membershipId: membershipId)
        let zone = context.app.context?.school.timezone
        switch route.page {
        case .PresenceRequest where context.app.access?.office == true:
            return AnyView(OfficeTrackingView(model: PresenceRequestModel(service: service, requestId: id, justSent: route.prefill["sent"] != nil), open: context.open, zone: zone))
        case .PresenceRequest:
            return AnyView(GuardianRequestView(model: PresenceRequestModel(service: service, requestId: id), open: context.open, zone: zone))
        case .PresenceGroup:
            return AnyView(GroupTrackingView(
                model: PresenceGroupModel(service: service, groupId: id),
                source: LiveQueueSource(api: context.app.api, membershipId: membershipId), open: context.open
            ))
        default:
            // relatedId: the guardian whose row asked (FR-022), selected alone.
            let model = PresenceComposeModel(service: service, studentId: id, urgency: .urgent, guardianId: route.relatedId)
            model.draft.zone = zone
            return AnyView(OfficeComposeView(model: model, showRequest: { requestId, sent in
                // The compose page gives way to the request's tracking, so back returns to the pupil.
                context.back()
                context.open(SchoolRoute(.PresenceRequest, id: requestId, prefill: sent ? ["sent": "1"] : [:]))
            }, openGuardian: { context.open(SchoolRoute(.GuardianRecord, id: $0)) }))
        }
    }
}
