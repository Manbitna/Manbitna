import SwiftUI

// Today (feature 017 T069 family; parity P31; 003 office today). Port of Android `schedule/ScheduleScreens.kt`
// `OfficeTodayScreen`: the closure banner, the sessions that need a teacher, then the groups meeting today in
// time order. A row opens the changes of its session.

struct OfficeTodayView: View {
    let setting: AbsencePageSetting
    let date: String?
    let onOpenSession: (OfficeSession, String) -> Void
    @State private var model: OfficeTodayModel

    @Environment(\.l10n) private var l10n
    @Environment(\.schoolDigits) private var digits
    @Environment(\.mbTheme) private var theme

    init(service: any OfficeTodayService, setting: AbsencePageSetting, date: String?, onOpenSession: @escaping (OfficeSession, String) -> Void) {
        self.setting = setting
        self.date = date
        self.onOpenSession = onOpenSession
        _model = State(initialValue: OfficeTodayModel(service: service))
    }

    var body: some View {
        AbsenceScroll {
            if let day = model.today.flatMap({ LocalDate(iso: $0.date) }) {
                AbsenceLine(
                    text: formatFullDate(day, language: l10n.language.rawValue, monthNames: setting.monthNames, digits: digits),
                    muted: true
                )
            }
            if let problem = model.problem {
                AbsenceProblemBanner(error: problem) { Task { await model.load(date: date) } }
            }
            if let today = model.today {
                content(today)
            } else if !model.loaded {
                MbSkeleton().padding(.horizontal, Tokens.Space.s4)
            }
        }
        .task { await model.load(date: date) }
        .refreshable { await model.load(date: date) }
    }

    @ViewBuilder private func content(_ today: OfficeToday) -> some View {
        if let closure = today.closure {
            MbBanner(
                kind: .info,
                text: l10n.t(closure.kind == "closure" ? "schedule-banner-closure" : "schedule-banner-holiday", closure.label)
            )
            .padding(.horizontal, Tokens.Space.s4)
        }
        MbSectionHeader(text: l10n.t("today-needs-teacher"))
        if today.needsTeacher.isEmpty {
            MbListRow(primary: l10n.t("today-needs-none"), showDivider: false)
        } else {
            ForEach(today.needsTeacher) { session in
                MbListRow(
                    primary: session.groupLabel,
                    secondary: l10n.t(session.needsTeacher == "teacher_ended" ? "schedule-needs-teacher-ended" : "schedule-needs-unassigned"),
                    onTap: { onOpenSession(session, today.date) },
                    leading: { EmptyView() }, trailing: { clock(session) }
                )
            }
        }
        MbSectionHeader(text: l10n.t("today-groups"))
        if today.sessions.isEmpty {
            MbEmptyState(text: l10n.t("today-empty"), icon: "calendar")
        } else {
            ForEach(today.sessions) { session in row(session, date: today.date) }
        }
    }

    private func clock(_ session: OfficeSession) -> some View {
        Text(verbatim: AbsenceFormat.clock(session.startTime, session.endTime, digits: digits))
            .mbText(theme.type.small).foregroundStyle(theme.colors.fg2)
    }

    private func row(_ session: OfficeSession, date: String) -> some View {
        var notes = [String]()
        if let room = session.roomName { notes.append(room) }
        if let teacher = session.teacherName { notes.append(teacher) }
        if session.status == "cancelled", let note = session.cancelNote, !note.trimmingCharacters(in: .whitespaces).isEmpty {
            notes.append(l10n.t("schedule-cancel-note", note))
        }
        notes += session.changes.map { mark($0, of: session) }
        return MbListRow(
            primary: session.groupLabel, secondary: notes.joined(separator: " · "),
            onTap: { onOpenSession(session, date) },
            leading: { EmptyView() },
            trailing: {
                HStack(spacing: Tokens.Space.s2) {
                    if let chip = chip(session) { MbStatusChip(kind: .neutral, label: chip) }
                    clock(session)
                }
            }
        )
    }

    private func chip(_ session: OfficeSession) -> String? {
        if session.status == "cancelled" { return l10n.t("schedule-chip-cancelled") }
        if session.extra { return l10n.t("schedule-chip-extra") }
        if !session.changes.isEmpty || session.status == "changed" { return l10n.t("schedule-chip-changed") }
        return nil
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
