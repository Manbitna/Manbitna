import SwiftUI

/// School pages Staff, StaffDetail, OwnStaff, Groups, GroupDetail, Timetables, Timetable, Calendar, Changes (US3).
/// Today (P31) belongs to the daily-operations area. `StaffDirectoryView` with `selectionOnly` is also the
/// teacher picker of PickAbsentTeacher.
@MainActor
enum StaffPages: PageArea {
    static func view(_ context: PageContext) -> AnyView? {
        guard let page = pageView(context) else { return nil }
        return AnyView(page.environment(\.schoolWeekendDays, context.app.weekendDays.map(Set.init)))
    }

    private static func pageView(_ context: PageContext) -> AnyView? {
        let route = context.route
        switch route.page {
        case .Staff, .Employees, .StaffDetail, .OwnStaff, .Groups, .GroupDetail, .Week, .Timetables, .Timetable, .Calendar, .Changes, .SubjectWeek: break
        default: return nil
        }
        guard let school = context.app.context else { return nil }
        let service = LiveSchedulingService(api: context.app.api, membershipId: school.membershipId)
        let monthNames = school.school.monthNames
        let weekendDays = school.school.weekendDays
        let open = context.open
        let teacherMode = !(context.app.access?.office ?? false)

        switch route.page {
        case .Staff, .Employees:
            let directory: Sched.StaffDirectory = route.page == .Staff ? .teachers : .employees
            var view = StaffDirectoryView(model: StaffModel(service: service, directory: directory, canInvite: context.app.access?.canInvite ?? false, canCreate: !teacherMode), monthNames: monthNames) {
                open(SchoolRoute(.StaffDetail, id: $0))
            }
            view.onOpenWeek = { open(SubjectWeekRoute.route(.teacher, id: $0)) }
            return AnyView(view)
        case .StaffDetail, .OwnStaff:
            let weekOf = route.page == .StaffDetail ? route.id : nil
            let savePhoto: ((String, String?) async throws(APIError) -> Void)?
            if !teacherMode, route.page == .StaffDetail {
                savePhoto = { (id: String, photo: String?) async throws(APIError) in
                    try await context.app.api.updateProfilePhoto(membershipId: school.membershipId, subject: .staff, id: id, jpeg: photo)
                }
            } else {
                savePhoto = nil
            }
            return AnyView(StaffDetailView(
                model: StaffModel(service: service), staffId: route.id, selfView: route.page == .OwnStaff, monthNames: monthNames,
                onOpenWeek: weekOf.map { id in { open(SubjectWeekRoute.route(.teacher, id: id)) } },
                onSavePhoto: savePhoto
            ))
        case .Groups:
            return AnyView(GroupsListView(
                model: GroupsModel(service: service), teacherMode: teacherMode, monthNames: monthNames,
                onOpenWeek: { open(SubjectWeekRoute.route(.group, id: $0)) }
            ) { open(SchoolRoute(.GroupDetail, id: $0)) })
        case .GroupDetail:
            guard let id = route.id else { return nil }
            return AnyView(GroupDetailView(
                model: GroupsModel(service: service), groupId: id, teacherMode: teacherMode, monthNames: monthNames,
                zone: TimeZone(identifier: school.school.timezone) ?? .current,
                onOpenWeek: { open(SubjectWeekRoute.route(.group, id: id)) }, onOpenLesson: { open($0) },
                onAddExtra: context.app.access?.allows(.ExtraSessionForm) == true ? { open(SchoolRoute(.ExtraSessionForm, relatedId: id)) } : nil,
                // 040 behaviour notes: a teacher or the director notes several pupils of the group at once.
                noteService: ["teacher", "director"].contains(context.app.access?.role ?? "")
                    ? BehaviourService(api: context.app.api, membershipId: school.membershipId) : nil
            ) { open(SchoolRoute(.StudentRecord, id: $0)) })
        case .Week:
            let attendance = LiveOfficeService(
                attendance: context.app.api.attendance, scheduling: context.app.api.scheduling,
                students: StudentsService.live(context.app, membershipId: school.membershipId), membershipId: school.membershipId
            )
            return AnyView(WeekAgendaView(service: service, registers: attendance, setting: AbsencePageSetting(context.app), open: open))
        case .Timetables:
            return AnyView(TimetablesView(model: TimetableEditorModel(service: service, weekendDays: weekendDays), source: LiveQueueSource(api: context.app.api, membershipId: school.membershipId), monthNames: monthNames) {
                open(SchoolRoute(.Timetable, id: $0))
            })
        case .Timetable:
            guard let id = route.id else { return nil }
            return AnyView(TimetableEditorView(model: TimetableEditorModel(service: service, weekendDays: weekendDays), timetableId: id, monthNames: monthNames))
        case .Calendar:
            return AnyView(CalendarView(model: CalendarModel(service: service), source: LiveQueueSource(api: context.app.api, membershipId: school.membershipId), monthNames: monthNames) {
                open(SubjectWeekRoute.route(.room, id: $0))
            })
        case .Changes:
            let from = route.date ?? SchedDates.iso(SchedDates.today(zone: school.school.timezone))
            let to = SchedDates.addingDays(7, to: from) ?? from
            return AnyView(ChangesView(
                model: ChangesModel(service: service), from: from, to: to, initialSessionId: route.id, monthNames: monthNames,
                onCancelSession: { open(SchoolRoute(.SessionCancellation, id: $0)) }
            ))
        case .SubjectWeek:
            guard let id = route.id, let kind = SubjectKind(rawValue: route.relatedId ?? "") else { return nil }
            return AnyView(SubjectWeekView(
                model: SubjectWeekModel(
                    service: service, subject: WeekSubject(kind: kind, id: id), office: !teacherMode,
                    today: SchedDates.today(zone: school.school.timezone),
                    week: route.date.flatMap { LocalDate(iso: $0) }, weekendDays: weekendDays ?? []
                ),
                monthNames: monthNames,
                // 039: a teacher's own week (her Home's «جدولي») carries «+»; the office adds from «الجدول».
                onAddExtra: teacherMode && kind == .teacher ? { open(SchoolRoute(.ExtraSessionForm, date: $0)) } : nil
            ) { open(SubjectWeekRoute.route($0.kind, id: $0.id)) })
        default:
            return nil
        }
    }
}
