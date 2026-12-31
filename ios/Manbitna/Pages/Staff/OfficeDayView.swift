import SwiftUI

/// «الجدول» for the office (064 FR-045; Android `OfficeDayScreen`): one day of the week, whose lessons open the ways to
/// change them, then the recent changes with their undo.
struct OfficeDayView: View {
    @State var model: LessonChangeModel
    let monthNames: String?
    var canReportAbsence = false
    let extra: any ExtraSessionsService
    let open: (SchoolRoute) -> Void

    @State private var toasts = MbToastState()
    @State private var adding: LessonAddModel?
    @Environment(\.mbTheme) private var theme
    @Environment(\.l10n) private var l10n
    @Environment(\.schoolDigits) private var digits
    @Environment(\.schoolCalendar) private var calendar
    @Environment(\.dynamicTypeSize) private var typeSize

    private var language: String { l10n.language.rawValue }
    private var day: LocalDate { model.day.flatMap { LocalDate(iso: $0) } ?? calendar.today }

    var body: some View {
        PageFormatReader(monthNames: monthNames) { format in
            ScrollView {
                LazyVStack(alignment: .leading, spacing: Tokens.Space.s3) {
                    subjectPicker
                    monthRow
                    if let week = model.week { strip(week) }
                    FailureBanner(failure: model.failure, onRetry: { Task { await model.load() } }) { model.failure = nil }
                    if let week = model.week {
                        dayContent(week, format)
                        recent
                    } else if model.failure == nil {
                        MbSkeleton(rows: 4)
                    }
                }
                .padding(Tokens.Space.s4)
            }
            .background(theme.colors.bg)
            .mbLoad(id: model.weekKey, owner: model, name: "office-day") {
                await model.load()
                if let asked = model.askedLesson(extra: extra) { adding = asked }
                return model.failure == nil
            }
            .toolbar {
                ToolbarItem(placement: .topBarTrailing) {
                    // FR-026: a lesson for the day shown, once (039) or every week.
                    MbIconButton(icon: "plus", label: l10n.t("change-add-title")) {
                        adding = model.newLesson(extra: extra, day: SchedDates.iso(day))
                    }
                    .accessibilityIdentifier("week.extra.add")
                }
            }
            .lessonChangeSheet(model: model, format: format, l10n: l10n, canReportAbsence: canReportAbsence, open: open)
            // On its own view: two sheets of one view fight each other.
            .background {
                Color.clear.mbBottomSheet(
                    isPresented: Binding(get: { adding != nil }, set: { if !$0 { adding = nil } }), title: l10n.t("change-add-title")
                ) {
                    if let adding {
                        LessonAddSheet(model: adding, teachers: model.choices.teachers, format: format) { change in
                            self.adding = nil
                            Task { await model.added(change) }
                        }
                    }
                }
            }
            .overlay(alignment: .bottom) { MbToastHost(state: toasts) }
            .onChange(of: model.toast) { _, toast in
                guard let toast else { return }
                model.toast = nil
                switch toast {
                case .done(let change):
                    toasts.show(l10n.t("change-done"), actionLabel: l10n.t("change-undo")) { Task { await model.undo(change) } }
                case .added(let change):
                    if let change {
                        toasts.show(l10n.t("change-add-done"), actionLabel: l10n.t("change-undo")) { Task { await model.undo(change) } }
                    } else {
                        toasts.show(l10n.t("change-add-done"))
                    }
                case .undone:
                    toasts.show(l10n.t("change-undone"))
                }
            }
        }
    }

    private var subjectPicker: some View {
        let options = [MbOption(id: LessonSubject.school.optionId, label: l10n.t("conversations-audience-school"))]
            .grouped(l10n.t("timetable-field-group"), model.groups.map { MbOption(id: LessonSubject.group($0.id).optionId, label: $0.name) })
            .grouped(
                l10n.t("timetable-field-teacher"),
                model.choices.teachers.map { MbOption(id: LessonSubject.teacher($0.id).optionId, label: $0.name) }
            )
            .grouped(l10n.t("timetable-field-room"), model.choices.rooms.map { MbOption(id: LessonSubject.room($0.id).optionId, label: $0.name) })
        return MbSelect(label: l10n.t("change-show"), options: options, selectedId: model.subject.optionId) {
            model.select(LessonSubject(optionId: $0))
        }
    }

    private var monthRow: some View {
        HStack(spacing: Tokens.Space.s2) {
            Text(verbatim: formatMonthYear(YearMonth(year: day.year, month: day.month)!, language: language, monthNames: monthNames, digits: digits))
                .mbText(theme.type.heading).foregroundStyle(theme.colors.fg)
                .frame(maxWidth: .infinity, alignment: .leading)
            MbIconButton(icon: "chevron-left", label: l10n.t("schedule-week-prev")) { model.shift(weeks: -1) }
            MbButton(l10n.t("week-today"), variant: .quiet) { model.selectDay(SchedDates.iso(calendar.today)) }
            MbIconButton(icon: "chevron-right", label: l10n.t("schedule-week-next")) { model.shift(weeks: 1) }
        }
    }

    /// Seven equal days; at large text they scroll before their labels shrink.
    private func strip(_ week: LessonWire.Week) -> some View {
        let cells = HStack(spacing: 0) {
            ForEach(week.days, id: \.date) { item in
                let on = item.date == model.day
                let date = LocalDate(iso: item.date)
                Button { model.selectDay(item.date) } label: {
                    VStack(spacing: 0) {
                        Text(verbatim: item.name).mbText(theme.type.caption).lineLimit(1)
                        Text(verbatim: digits.format(String(date?.day ?? 0))).mbText(theme.type.bodyStrong)
                    }
                    .foregroundStyle(on ? theme.colors.onMain : item.off != nil ? theme.colors.fg2 : theme.colors.fg)
                    .padding(.vertical, Tokens.Space.s2)
                    .frame(maxWidth: .infinity, minHeight: 64)
                    .background(
                        on ? theme.colors.main : item.off != nil ? theme.colors.surface : .clear,
                        in: RoundedRectangle(cornerRadius: theme.radius.control)
                    )
                    .contentShape(Rectangle())
                }
                .buttonStyle(.plain)
                .accessibilityLabel([item.name, digits.format(String(date?.day ?? 0)), item.off].compactMap { $0 }.joined(separator: ", "))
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

    @ViewBuilder private func dayContent(_ week: LessonWire.Week, _ format: PageFormat) -> some View {
        if let iso = model.day {
            Text(verbatim: formatDayDate(day, language: language, monthNames: monthNames, digits: digits))
                .mbText(theme.type.heading).foregroundStyle(theme.colors.fg)
                .accessibilityAddTraits(.isHeader)
            if week.preparing { MbBanner(kind: .info, text: l10n.t("change-preparing")) }
            if let off = week.days.first(where: { $0.date == iso })?.off { MbBanner(kind: .info, text: off) }
        }
        let lessons = model.lessons
        let gone = model.movedAway
        if lessons.isEmpty && gone.isEmpty {
            MbEmptyState(text: l10n.t("week-no-sessions"), icon: "calendar").frame(maxWidth: .infinity)
        } else {
            MbListCard {
                ForEach(lessons, id: \.sessionId) { lesson in
                    MbListRow(
                        primary: lesson.group.name,
                        secondary: [format.time(lesson.start, lesson.end), lesson.teacher?.name, lesson.room?.name]
                            .compactMap { $0 }.joined(separator: " · "),
                        showDivider: lesson.sessionId != lessons.last?.sessionId || !gone.isEmpty,
                        onTap: { model.open(lesson) },
                        trailing: {
                            HStack(spacing: Tokens.Space.s2) {
                                if let mark = lesson.mark { MbStatusChip(kind: .neutral, label: mark, showsIcon: false) }
                                MbChevron()
                            }
                        }
                    )
                    .accessibilityIdentifier("lesson.row")
                }
                // The place a lesson left says where it went (FR-011).
                ForEach(gone, id: \.sessionId) { lesson in
                    MbListRow(
                        primary: lesson.group.name,
                        secondary: [format.day(lesson.date), format.time(lesson.start, lesson.end)].joined(separator: " · "),
                        enabled: false, showDivider: lesson.sessionId != gone.last?.sessionId,
                        trailing: {
                            if let mark = lesson.mark { MbStatusChip(kind: .neutral, label: mark, showsIcon: false) }
                        }
                    )
                }
            }
            .environment(\.mbRowWraps, true)
        }
    }

    @ViewBuilder private var recent: some View {
        MbSectionHeader(text: l10n.t("change-recent-title")).padding(.horizontal, -Tokens.Space.s4)
        if model.recent.isEmpty {
            SchedBody(text: l10n.t("change-recent-empty"))
        } else {
            let dates = SchoolDates(language: language, calendar: calendar, digits: digits)
            MbListCard {
                ForEach(model.recent, id: \.id) { change in
                    MbListRow(
                        primary: change.sentence,
                        secondary: [change.byName, dates.moment(change.at)].joined(separator: " · "),
                        showDivider: change.id != model.recent.last?.id,
                        trailingIsAction: true,
                        trailing: {
                            if change.canUndo {
                                MbIconButton(icon: "undo-2", label: l10n.t("change-undo")) { Task { await model.undo(change.id) } }
                            }
                        }
                    )
                }
            }
            .environment(\.mbRowWraps, true)
        }
    }
}
