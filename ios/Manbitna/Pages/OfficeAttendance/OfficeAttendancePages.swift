import SwiftUI

/// School pages Today, AttendanceSettings, Outstanding, ReleaseQueue, AbsentPupils, CallGuardian (US3; parity P31, P35,
/// P36, P40). Access is decided by `SchoolAccess` before a page is built and by the school on every read; nothing here
/// widens it.
@MainActor
enum OfficeAttendancePages: PageArea {
    static func view(_ context: PageContext) -> AnyView? {
        let route = context.route
        switch route.page {
        case .Today, .AttendanceSettings, .Outstanding, .ReleaseQueue, .AbsentPupils, .CallGuardian: break
        default: return nil
        }
        guard let membershipId = context.app.context?.membershipId else { return nil }
        let api = context.app.api
        let service = LiveOfficeService(
            attendance: api.attendance, scheduling: api.scheduling,
            students: StudentsService.live(context.app, membershipId: membershipId), membershipId: membershipId
        )
        let setting = AbsencePageSetting(context.app)
        let open = context.open
        switch route.page {
        case .Today:
            return AnyView(OfficeTodayView(service: service, registers: service, setting: setting, date: route.date, open: open))
        case .AttendanceSettings:
            return AnyView(OfficeSettingsView(service: service))
        case .Outstanding:
            return AnyView(LateRegistersView(source: LiveQueueSource(api: api, membershipId: membershipId), today: String(schoolNow(context.app).prefix(10)), open: open))
        case .ReleaseQueue:
            let source = LiveQueueSource(api: api, membershipId: membershipId)
            return AnyView(ReleaseQueueList(source: source) { open(SchoolRoute(.Register, id: $0)) })
        case .AbsentPupils:
            let canCall = context.app.access?.allows(.CallGuardian) ?? false
            let source = LiveQueueSource(api: api, membershipId: membershipId)
            return AnyView(AbsentPupilsList(source: AbsentPupilsSource(school: source), canCall: canCall, startView: route.prefill["view"], open: open))
        case .CallGuardian:
            guard let studentId = route.id else { return nil }
            return AnyView(CallGuardianView(service: service, setting: setting, studentId: studentId, topic: CallTopic(relatedId: route.relatedId)))
        default:
            return nil
        }
    }
}
