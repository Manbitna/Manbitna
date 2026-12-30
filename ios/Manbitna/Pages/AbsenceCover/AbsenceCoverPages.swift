import SwiftUI

/// School pages ReportMyAbsence, MyAbsences, MyAbsence, OfficeAbsences, OfficeAbsence, PickAbsentTeacher, ReportTeacherAbsence, CoverDesk, CoverOptions, CoverHistory (US3).
/// Access is decided by `SchoolAccess` before a page is built and by the school on every read; nothing here widens it.
@MainActor
enum AbsenceCoverPages: PageArea {
    static func view(_ context: PageContext) -> AnyView? {
        guard let membershipId = context.app.context?.membershipId else { return nil }
        let kit = AbsenceKit(context, membershipId: membershipId)
        let route = context.route
        switch route.page {
        case .ReportMyAbsence:
            guard let id = route.id else { return AnyView(ReportAbsenceView(kit: kit, staff: nil)) }
            return AnyView(AbsenceRouteLoad(load: { () async throws(APIError) -> AbsenceRecord in try await kit.absences.detail(id: id) }) { absence in
                ReportAbsenceView(kit: kit, staff: nil, editing: absence)
            })
        case .ReportTeacherAbsence:
            guard let id = route.id else { return nil }
            let day = route.date.flatMap { LocalDate(iso: $0) }
            // From Spotlight: the server names the teacher, since a coordinator may not read her staff record.
            if let name = route.prefill["staffName"] {
                return AnyView(ReportAbsenceView(kit: kit, staff: AbsenceStaffRef(id: id, name: name), day: day))
            }
            return AnyView(AbsenceRouteLoad(load: { () async throws(APIError) -> AbsenceStaffRef in try await kit.staff.staff(id: id) }) { staff in
                ReportAbsenceView(kit: kit, staff: staff, day: day)
            })
        case .MyAbsences:
            return AnyView(MyAbsencesPage(kit: kit))
        case .OfficeAbsences:
            return AnyView(OfficeAbsenceList(source: kit.queue, setting: kit.setting, canEnter: kit.isOffice, open: context.open))
        case .PickAbsentTeacher:
            return AnyView(PickAbsentTeacherView(kit: kit))
        case .MyAbsence, .OfficeAbsence:
            guard let id = route.id else { return nil }
            return AnyView(AbsenceDetailView(kit: kit, absenceId: id, canConfirm: route.page == .OfficeAbsence))
        case .CoverDesk:
            return AnyView(CoverDeskList(source: kit.queue, date: route.date, setting: kit.setting, office: kit.isOffice, open: context.open))
        case .CoverOptions:
            return AnyView(CoverOptionsPage(kit: kit, route: route))
        case .CoverHistory:
            guard let id = route.id else { return nil }
            return AnyView(CoverHistoryView(kit: kit, sessionId: id))
        default:
            return nil
        }
    }
}
