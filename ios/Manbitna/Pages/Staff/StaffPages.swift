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
            view.adding = route.relatedId == HomeAction.newStaff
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
            var detail = StaffDetailView(
                model: StaffModel(service: service), staffId: route.id, selfView: route.page == .OwnStaff, monthNames: monthNames,
                onOpenWeek: weekOf.map { id in { open(SubjectWeekRoute.route(.teacher, id: id)) } },
                onSavePhoto: savePhoto,
                onRecordAbsence: context.app.access?.allows(.ReportTeacherAbsence) == true
                    ? weekOf.map { id in { open(SchoolRoute(.ReportTeacherAbsence, id: id)) } } : nil,
                onOpenLeftSessions: context.app.access?.allows(.Changes) == true
                    ? weekOf.map { id in { open(SchoolRoute(.Changes, relatedId: id, date: $0)) } } : nil
            )
            if route.page == .StaffDetail, context.app.access?.allows(.Paper) == true {
                detail.paper = LiveQueueSource(api: context.app.api, membershipId: school.membershipId)
                detail.onPrintSheets = route.id.map { id in { open(SchoolRoute(.Paper, prefill: ["print": "1", "teacher": id])) } }
            }
            return AnyView(detail)
        case .Groups:
            return AnyView(GroupsListView(
                model: GroupsModel(service: service), teacherMode: teacherMode, monthNames: monthNames,
                onOpenWeek: { open(SubjectWeekRoute.route(.group, id: $0)) },
                onAddMissing: { needs in
                    switch needs {
                    case .year: open(SchoolRoute(.Calendar, relatedId: "years"))
                    case .programme: open(SchoolRoute(.Calendar, relatedId: "programmes"))
                    // The app has no form for a new group: the groups page of the web.
                    case .group:
                        if let home = school.officeWebUrl.flatMap(URL.init(string:)) { UIApplication.shared.open(home.appending(path: "office/groups")) }
                    }
                }
            ) { open(SchoolRoute(.GroupDetail, id: $0)) })
        case .GroupDetail:
            guard let id = route.id else { return nil }
            return AnyView(GroupDetailView(
                model: GroupsModel(service: service), groupId: id, teacherMode: teacherMode, monthNames: monthNames,
                zone: TimeZone(identifier: school.school.timezone) ?? .current,
                onOpenWeek: { open(SubjectWeekRoute.route(.group, id: id)) }, onOpenLesson: { open($0) },
                onAddExtra: context.app.access?.allows(.ExtraSessionForm) == true ? { open(SchoolRoute(.ExtraSessionForm, relatedId: id)) } : nil,
                onNotice: ["director", "administrator", "teacher"].contains(context.app.access?.role ?? "")
                    ? { open(SchoolRoute(.Inbox, relatedId: "compose", prefill: ["groups": id, "recipients": "guardians"])) } : nil,
                onRecite: context.app.access?.allows(.Recitation) == true ? { open(SchoolRoute(.Recitation, id: id)) } : nil,
                // 040 behaviour notes: a teacher or the director notes several pupils of the group at once.
                noteService: ["teacher", "director"].contains(context.app.access?.role ?? "")
                    ? BehaviourService(api: context.app.api, membershipId: school.membershipId) : nil
            ) { open(SchoolRoute(.StudentRecord, id: $0)) })
        case .Week where teacherMode:
            return AnyView(TeacherWeekPage(
                service: service, today: SchedDates.today(zone: school.school.timezone), weekendDays: weekendDays ?? [],
                monthNames: monthNames, date: route.date, open: open
            ))
        case .Week:
            return AnyView(OfficeDayView(
                model: LessonChangeModel(
                    service: service, today: SchedDates.iso(SchedDates.today(zone: school.school.timezone)), query: route.prefill
                ),
                monthNames: monthNames, canReportAbsence: context.app.access?.allows(.ReportTeacherAbsence) == true,
                extra: LiveExtraSessionsService(api: context.app.api, membershipId: school.membershipId), open: open
            ))
        case .Timetables:
            return AnyView(TimetablesView(model: TimetableEditorModel(service: service, weekendDays: weekendDays), source: LiveQueueSource(api: context.app.api, membershipId: school.membershipId), monthNames: monthNames, creating: route.prefill["new"] != nil) {
                open(SchoolRoute(.Timetable, id: $0, prefill: route.prefill))
            })
        case .Timetable:
            guard let id = route.id else { return nil }
            return AnyView(TimetableEditorView(model: TimetableEditorModel(service: service, weekendDays: weekendDays), timetableId: id, monthNames: monthNames, newForGroup: route.prefill["new"]) { open(SchoolRoute(.Groups)) })
        case .Calendar:
            return AnyView(CalendarView(model: CalendarModel(service: service), source: LiveQueueSource(api: context.app.api, membershipId: school.membershipId), monthNames: monthNames, section: route.relatedId, onPublish: { open(SchoolRoute(.Changes)) }) {
                open(SubjectWeekRoute.route(.room, id: $0))
            })
        case .Changes:
            let from = route.date ?? SchedDates.iso(SchedDates.today(zone: school.school.timezone))
            let to = SchedDates.addingDays(route.relatedId == nil ? 7 : StaffDetailView.leftSessionsDays, to: from) ?? from
            return AnyView(ChangesView(
                model: ChangesModel(service: service), from: from, to: to, initialSessionId: route.id, monthNames: monthNames, teacherId: route.relatedId,
                onCancelSession: { open(SchoolRoute(.SessionCancellation, id: $0)) }
            ))
        case .SubjectWeek:
            guard let id = route.id, let kind = SubjectKind(rawValue: route.relatedId ?? "") else { return nil }
            let editable = !teacherMode && [.group, .teacher, .room].contains(kind)
            let todayDate = SchedDates.today(zone: school.school.timezone)
            let lessonChange = editable ? LessonChangeModel(
                service: service, today: SchedDates.iso(todayDate), query: [kind.rawValue: id]
            ) : nil
            return AnyView(SubjectWeekView(
                model: SubjectWeekModel(
                    service: service, subject: WeekSubject(kind: kind, id: id), office: !teacherMode,
                    today: todayDate,
                    week: route.date.flatMap { LocalDate(iso: $0) }, weekendDays: weekendDays ?? []
                ),
                monthNames: monthNames,
                // 039: a teacher's own week (her Home's «جدولي») carries «+»; the office adds from «الجدول».
                onAddExtra: teacherMode && kind == .teacher ? { open(SchoolRoute(.ExtraSessionForm, date: $0)) } : nil,
                onAddLesson: teacherMode ? nil : { draft in
                    let new = ["new": kind == .group ? id : ""]
                    open(draft.map { SchoolRoute(.Timetable, id: $0, prefill: new) } ?? SchoolRoute(.Timetables, prefill: new))
                },
                lessonChange: lessonChange,
                canReportAbsence: context.app.access?.allows(.ReportTeacherAbsence) == true,
                onOpenRoute: open
            ) { open(SubjectWeekRoute.route($0.kind, id: $0.id)) })
        default:
            return nil
        }
    }
}

/// «جدولي › الأسبوع» (051): the teacher's own week, once the school said who the teacher is.
private struct TeacherWeekPage: View {
    let service: LiveSchedulingService
    let today: LocalDate
    let weekendDays: [Int]
    let monthNames: String?
    /// 066 FR-033: the day a notification names; its week shows.
    var date: String?
    let open: (SchoolRoute) -> Void

    @State private var staffId: String?
    @State private var failed = false
    @Environment(\.l10n) private var l10n

    var body: some View {
        Group {
            if let staffId {
                SubjectWeekView(
                    model: SubjectWeekModel(
                        service: service, subject: WeekSubject(kind: .teacher, id: staffId), office: false,
                        today: today, week: date.flatMap { LocalDate(iso: $0) }, weekendDays: weekendDays
                    ),
                    monthNames: monthNames, onAddExtra: { open(SchoolRoute(.ExtraSessionForm, date: $0)) }, namesItself: false
                ) { open(SubjectWeekRoute.route($0.kind, id: $0.id)) }
            } else if failed {
                MbEmptyState(text: l10n.t("android-schedule-unavailable"), icon: "calendar-days")
            } else {
                MbSkeleton(rows: 4)
            }
        }
        .frame(maxWidth: .infinity, maxHeight: .infinity)
        .task {
            do { staffId = try await service.myStaff().id } catch { failed = true }
        }
    }
}
