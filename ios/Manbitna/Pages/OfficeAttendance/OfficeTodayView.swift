import SwiftUI

// Today (feature 017 T069 family; parity P31; 028 M02; Android `schedule/ScheduleScreens.kt` `OfficeTodayScreen`):
// what waits, the current and coming intervals, then the earlier ones. A row opens its dated session.

struct OfficeTodayView: View {
    let setting: AbsencePageSetting
    let date: String?
    let registers: any OfficeRegistersService
    let open: (SchoolRoute) -> Void
    @State private var model: OfficeTodayModel
    /// 051 FR-009: the one day chosen; nil is today.
    @State private var chosen: LocalDate?
    /// nil until read, so nothing is claimed late or done.
    @State private var outstanding: [OutstandingRegister]?
    @State private var toast = MbToastState()

    @Environment(\.l10n) private var l10n
    @Environment(\.schoolDigits) private var digits
    @Environment(\.mbTheme) private var theme

    init(
        service: any OfficeTodayService, registers: any OfficeRegistersService, setting: AbsencePageSetting, date: String?,
        open: @escaping (SchoolRoute) -> Void
    ) {
        self.registers = registers
        self.setting = setting
        self.date = date
        self.open = open
        _model = State(initialValue: OfficeTodayModel(service: service))
    }

    var body: some View {
        ScrollView {
            VStack(alignment: .leading, spacing: Tokens.Space.s3) {
                if let problem = model.problem {
                    AbsenceProblemBanner(error: problem) { Task { await load() } }
                }
                MbDatePicker(label: l10n.t("ui-col-date"), value: chosen ?? model.today.flatMap { LocalDate(iso: $0.date) }) { day in
                    chosen = day
                    Task { await load() }
                }
                if let today = model.today {
                    content(today)
                } else if !model.loaded {
                    MbSkeleton(rows: 4)
                }
            }
            .padding(Tokens.Space.s4)
        }
        .background(theme.colors.bg)
        .overlay(alignment: .bottom) { MbToastHost(state: toast) }
        .mbLoad(owner: model) { await load(); return model.problem == nil }
    }

    private func load() async {
        await model.load(date: chosen.map(FamilyWeekLogic.iso) ?? date)
        outstanding = try? await registers.outstanding()
    }

    /// 027 FR-008: a late register whose teacher can be reminded.
    private func reminder(_ lesson: DatedLesson) -> (() -> Void)? {
        guard outstanding?.contains(where: { $0.sessionId == lesson.id && $0.overdue && $0.hasTeacher }) == true else { return nil }
        return {
            Task {
                do throws(APIError) {
                    try await registers.remind(sessionId: lesson.id)
                    toast.show(l10n.t("outstanding-reminded-toast"))
                } catch {
                    if case .problem(let problem) = error, problem.status == 429 {
                        toast.show(l10n.t("outstanding-reminded"))
                    } else {
                        toast.show(error.userMessage(l10n))
                    }
                }
            }
        }
    }

    @ViewBuilder private func content(_ today: OfficeToday) -> some View {
        let lessons = today.sessions.map { lesson($0, date: today.date) }
        VStack(alignment: .leading, spacing: 0) {
            if let day = LocalDate(iso: today.date) {
                Text(verbatim: formatDayDate(day, language: l10n.language.rawValue, monthNames: setting.monthNames, digits: digits))
                    .mbText(theme.type.heading).foregroundStyle(theme.colors.fg)
                    .accessibilityAddTraits(.isHeader)
            }
            let count = digits.format(l10n.t("sessions-count", lessons.count))
            Text(verbatim: today.needsTeacher.isEmpty && !lessons.isEmpty ? "\(count) · \(l10n.t("today-all-covered"))" : count)
                .mbText(theme.type.small).foregroundStyle(theme.colors.fg2)
        }
        if let closure = today.closure {
            MbBanner(
                kind: .info,
                text: l10n.t(closure.kind == "closure" ? "schedule-banner-closure" : "schedule-banner-holiday", closure.label)
            )
        }
        if !today.needsTeacher.isEmpty {
            MbNoticeRow(
                icon: "users", title: l10n.t("home-decision-uncovered"),
                detail: today.needsTeacher.map(\.groupLabel).joined(separator: " · "),
                action: digits.format(String(today.needsTeacher.count))
            ) { open(SchoolRoute(.CoverDesk)) }
        }
        let late = outstanding?.filter { $0.overdue && $0.sessionDate == today.date }.count ?? 0
        if late > 0 {
            MbNoticeRow(
                icon: "clipboard-check", title: digits.format(l10n.t("home-overdue-count", late)), action: l10n.t("home-review")
            ) { open(SchoolRoute(.Outstanding)) }
        }
        if lessons.isEmpty { MbEmptyState(text: l10n.t("today-empty"), icon: "calendar").frame(maxWidth: .infinity) }
        let now = schoolClock(setting.zone)
        let ended = { (l: DatedLesson) in l.date < now.date || l.date == now.date && l.to <= now.time }
        let tag = { (l: DatedLesson) in lessonTag(l, today: now.date, time: now.time, outstanding: outstanding) }
        let rest = lessons.filter { !ended($0) }
        let earlier = lessons.filter(ended)
        LessonBlocks(lessons: rest, tag: tag, remind: reminder) { open($0.route) }
        if !rest.isEmpty, !earlier.isEmpty {
            MbSectionHeader(text: l10n.t("today-earlier")).padding(.horizontal, -Tokens.Space.s4)
        }
        LessonBlocks(lessons: earlier, tag: tag, remind: reminder) { open($0.route) }
    }

    private func lesson(_ session: OfficeSession, date: String) -> DatedLesson {
        var notes = session.changes.map { mark($0, of: session) }
        if session.status == "cancelled", let note = session.cancelNote, !note.trimmingCharacters(in: .whitespaces).isEmpty {
            notes.append(l10n.t("schedule-cancel-note", note))
        }
        return DatedLesson(
            id: session.id, groupId: session.groupId, group: session.groupLabel, date: date, start: session.startTime,
            end: session.endTime, teacher: session.teacherName, room: session.roomName,
            cancelled: session.status == "cancelled", notes: notes, extra: session.extraSession
        )
    }

    /// What differs from the usual timetable, as one line.
    private func mark(_ mark: OfficeSessionMark, of session: OfficeSession) -> String {
        switch mark.field {
        case "room":
            switch (session.roomName, mark.usualRoom) {
            case let (now?, usual?): return l10n.t("schedule-mark-room", now, usual)
            case let (now?, nil): return l10n.t("schedule-mark-room-new", now)
            case let (nil, usual?): return l10n.t("schedule-mark-room-removed", usual)
            default: return l10n.t("schedule-no-room")
            }
        case "time":
            let usual = AbsenceFormat.clock(mark.usualStartTime ?? "", mark.usualEndTime ?? "", digits: digits)
            return l10n.t("schedule-mark-time", AbsenceFormat.clock(session.startTime, session.endTime, digits: digits), usual)
        default:
            switch (session.teacherName, mark.usualTeacher) {
            case let (now?, usual?): return l10n.t("schedule-mark-teacher", now, usual)
            case let (now?, nil): return l10n.t("schedule-mark-teacher-new", now)
            case let (nil, usual?): return l10n.t("schedule-mark-teacher-removed", usual)
            default: return l10n.t("schedule-no-teacher")
            }
        }
    }
}
