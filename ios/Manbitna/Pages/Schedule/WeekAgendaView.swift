import SwiftUI

/// الجدول for the office (028 M03; Android `WeekAgendaScreen`): the school week, one selected day, occupied
/// intervals only, then the planning warnings of the published timetable.
struct WeekAgendaView: View {
    let service: any TimetableService & ChangesService & CalendarService
    let registers: any OfficeRegistersService
    let setting: AbsencePageSetting
    let open: (SchoolRoute) -> Void

    /// A warning said once, with the groups and weekdays it touches.
    private struct Warning: Identifiable { var id: String; var message: String; var places: [String] }
    private struct Week {
        var lessons: [DatedLesson]
        var outstanding: [OutstandingRegister]?
        var closures: [Sched.Exception] = []
        var timetableId: String?
        var publishedOn: LocalDate?
        var year: String?
        var warnings: [Warning] = []
    }

    // Kept while the shell lives: the office tab comes back as it was left (028 FR-036).
    @MbKept("selected") private var selected: LocalDate? = nil
    @MbKept("week") private var week: Week? = nil
    @MbKept("failure") private var failure: APIError? = nil
    @MbKept("attempt") private var attempt = 0
    @MbKept("loads") private var loads = MbLoadAnchor()
    @State private var showingWarnings = false

    @Environment(\.mbTheme) private var theme
    @Environment(\.l10n) private var l10n
    @Environment(\.schoolDigits) private var digits
    @Environment(\.dynamicTypeSize) private var typeSize

    private var language: String { l10n.language.rawValue }
    private var today: LocalDate { LocalDate(iso: schoolClock(setting.zone).date) ?? MbCalendarLogic.today() }
    private var day: LocalDate { selected ?? today }
    private var days: [LocalDate] { SchoolWeek.days(anchor: day, weekendDays: Array(setting.weekendDays)) }

    var body: some View {
        ScrollView {
            LazyVStack(alignment: .leading, spacing: Tokens.Space.s3) {
                monthRow
                strip
                if let failure {
                    MbBanner(kind: .error, text: failure.userMessage(l10n), actionLabel: l10n.t("sync-retry"), onAction: { attempt += 1 })
                }
                dayContent
            }
            .padding(Tokens.Space.s4)
        }
        .background(theme.colors.bg)
        .mbLoad(id: "\(SchedDates.iso(days[0]))/\(attempt)", owner: loads) { await load(); return failure == nil }
        .mbBottomSheet(isPresented: $showingWarnings, title: l10n.t("week-warnings")) { warningList }
    }

    private var monthRow: some View {
        HStack(spacing: Tokens.Space.s2) {
            Text(verbatim: formatMonthYear(YearMonth(year: day.year, month: day.month)!, language: language, monthNames: setting.monthNames, digits: digits))
                .mbText(theme.type.heading).foregroundStyle(theme.colors.fg)
                .frame(maxWidth: .infinity, alignment: .leading)
            MbIconButton(icon: "chevron-left", label: l10n.t("schedule-week-prev")) { selected = SchoolWeek.adding(-7, to: day) }
            MbButton(l10n.t("week-today"), variant: .quiet) { selected = today }
            MbIconButton(icon: "chevron-right", label: l10n.t("schedule-week-next")) { selected = SchoolWeek.adding(7, to: day) }
            // 039 FR-002: the direction adds an extra session from its «الجدول», on the day shown.
            MbIconButton(icon: "plus", label: l10n.t("extra-add-action")) { open(SchoolRoute(.ExtraSessionForm, date: SchedDates.iso(day))) }
                .accessibilityIdentifier("week.extra.add")
        }
    }

    /// Seven equal days; at large text they scroll before their labels shrink (M01).
    private var strip: some View {
        let cells = HStack(spacing: 0) {
            ForEach(days, id: \.self) { date in
                let on = date == day
                Button { selected = date } label: {
                    VStack(spacing: 0) {
                        Text(verbatim: weekdayName(date, language: language)).mbText(theme.type.caption).lineLimit(1)
                        Text(verbatim: digits.format(String(date.day))).mbText(theme.type.bodyStrong)
                    }
                    .foregroundStyle(on ? theme.colors.onMain : theme.colors.fg)
                    .padding(.vertical, Tokens.Space.s2)
                    .frame(maxWidth: .infinity, minHeight: 64)
                    .background(on ? theme.colors.main : .clear, in: RoundedRectangle(cornerRadius: theme.radius.control))
                    .contentShape(Rectangle())
                }
                .buttonStyle(.plain)
                .accessibilityAddTraits(on ? .isSelected : [])
            }
        }
        return Group {
            if typeSize.isAccessibilitySize {
                ScrollView(.horizontal) { cells.fixedSize() }
            } else {
                cells
            }
        }
    }

    @ViewBuilder private var dayContent: some View {
        HStack {
            Text(verbatim: formatDayDate(day, language: language, monthNames: setting.monthNames, digits: digits))
                .mbText(theme.type.heading).foregroundStyle(theme.colors.fg)
                .frame(maxWidth: .infinity, alignment: .leading)
                .accessibilityAddTraits(.isHeader)
            if week?.timetableId != nil { MbStatusChip(kind: .present, label: l10n.t("week-published"), showsIcon: false) }
        }
        if let week {
            let iso = SchedDates.iso(day)
            ForEach(week.closures.filter { $0.startsOn <= iso && iso <= $0.endsOn }) { closure in
                MbBanner(
                    kind: .info,
                    text: l10n.t(closure.kind == "closure" ? "schedule-banner-closure" : "schedule-banner-holiday", closure.label)
                )
            }
            let lessons = week.lessons.filter { $0.date == iso }
            if lessons.isEmpty {
                MbEmptyState(
                    text: l10n.t("week-no-sessions"), icon: "calendar",
                    actionLabel: day == today ? nil : l10n.t("week-back-to-today"), onAction: day == today ? nil : { selected = today }
                )
                .frame(maxWidth: .infinity)
            } else {
                let now = schoolClock(setting.zone)
                LessonBlocks(lessons: lessons, tag: { lessonTag($0, today: now.date, time: now.time, outstanding: week.outstanding) }) {
                    open($0.route)
                }
            }
            if !week.warnings.isEmpty {
                MbListCard {
                    MbListRow(
                        primary: l10n.t("week-warnings"), secondary: l10n.t("week-warnings-count", digits.format(String(week.warnings.count))),
                        showDivider: false, onTap: { showingWarnings = true },
                        leading: { MbIconTile(icon: "triangle-alert") }, trailing: { MbChevron() }
                    )
                }
                .accessibilityIdentifier("week.warnings")
            }
            if let year = week.year, let published = week.publishedOn {
                Text(verbatim: l10n.t(
                    "week-year-published", digits.format(year),
                    formatShortDate(published, language: language, monthNames: setting.monthNames, digits: digits)
                ))
                .mbText(theme.type.small).foregroundStyle(theme.colors.fg2)
            }
        } else if failure == nil {
            MbSkeleton(rows: 4)
        }
    }

    private var warningList: some View {
        VStack(alignment: .leading, spacing: Tokens.Space.s3) {
            if let week {
                MbListCard {
                    ForEach(week.warnings) { warning in
                        MbListRow(
                            primary: warning.message, secondary: warning.places.joinToLines,
                            showDivider: warning.id != week.warnings.last?.id,
                            onTap: {
                                showingWarnings = false
                                if let id = week.timetableId { open(SchoolRoute(.Timetable, id: id)) }
                            },
                            trailing: { MbChevron() }
                        )
                    }
                }
                .environment(\.mbRowWraps, true)
            }
            Text(verbatim: l10n.t("week-warnings-note")).mbText(theme.type.small).foregroundStyle(theme.colors.fg2)
        }
        .padding(Tokens.Space.s4)
    }

    /// The lessons are required; a read beside them that is refused or unreachable leaves its line out.
    private func load() async {
        failure = nil
        let days = self.days
        let from = SchedDates.iso(days[0]), to = SchedDates.iso(SchoolWeek.adding(1, to: days[6]))
        do {
            let sessions = try await service.sessions(from: from, to: to)
            var loaded = Week(lessons: sessions.map {
                DatedLesson(
                    id: $0.id, groupId: $0.groupId, group: $0.groupLabel, date: $0.date, start: $0.startTime, end: $0.endTime,
                    teacher: $0.teacherName, room: $0.roomName, cancelled: $0.cancelled, extra: $0.extra
                )
            })
            loaded.outstanding = try? await registers.outstanding()
            loaded.closures = (try? await service.exceptions())?.filter { $0.status == "published" } ?? []
            let timetable = (try? await service.listTimetables())?
                .filter { $0.status == "published" && $0.effectiveFrom < to && ($0.effectiveTo.map { $0 >= from } ?? true) }
                .max { $0.effectiveFrom < $1.effectiveFrom }
            loaded.timetableId = timetable?.id
            loaded.publishedOn = timetable?.publishedAt.flatMap { LocalDate(iso: String($0.prefix(10))) }
            loaded.year = (try? await service.years())?.first { $0.startsOn < to && $0.endsOn >= from }?.label
            if let id = timetable?.id, let check = try? await service.check(timetableId: id), !check.warnings.isEmpty {
                let slots = Dictionary(
                    ((try? await service.timetable(id: id))?.slots ?? []).map { ($0.id, $0) }, uniquingKeysWith: { first, _ in first }
                )
                loaded.warnings = Dictionary(grouping: check.warnings) { "\($0.code)/\($0.message)" }.sorted { $0.key < $1.key }.map { key, same in
                    let places = same.flatMap(\.slotIds).compactMap { slots[$0] }.map { slot in
                        [
                            slot.groupLabel,
                            days.first { SchoolWeek.isoWeekday($0) == slot.weekday }.map { weekdayName($0, language: language) },
                            isolate(digits.format(String(slot.startTime.prefix(5)))),
                        ].compactMap { $0 }.joined(separator: " · ")
                    }
                    return Warning(id: key, message: same[0].message, places: Array(Set(places)).sorted())
                }
            }
            week = loaded
        } catch {
            if !Task.isCancelled { failure = APIError.from(error) }
        }
    }
}

private extension [String] {
    var joinToLines: String? { isEmpty ? nil : joined(separator: "\n") }
}
