import SwiftUI

/// 019 US1 to US3 (Android `SubjectWeekScreen`): the week of one group, teacher, room or student. The office can
/// switch to an open draft read as that week; the week links to the other subjects the viewer may open;
/// overlapping sessions carry the overlap word; holidays and closures are listed under the table. A refused or
/// unknown subject reads as unavailable, never as an empty week.
struct SubjectWeekView: View {
    @State private var model: SubjectWeekModel
    let monthNames: String?
    let onOpenSubject: (WeekSubject) -> Void
    /// 039 FR-006: «+» on a teacher's own week; the day in focus, if any, is prefilled.
    var onAddExtra: ((String?) -> Void)?
    /// The office fills an empty week from it: the open draft, or none yet.
    var onAddLesson: ((_ draftId: String?) -> Void)?
    /// The teacher's own tab keeps the shell's name, «جدولي».
    var namesItself = true
    /// 067: editable 066 lesson-change model for office group, teacher, and room timetables (nil for read-only views).
    @State private var lessonChange: LessonChangeModel?
    var canReportAbsence = false
    var onOpenRoute: ((SchoolRoute) -> Void)?

    @Environment(\.mbTheme) private var theme
    @Environment(\.l10n) private var l10n
    @Environment(\.schoolDigits) private var digits
    @State private var choosing = false
    @State private var toasts = MbToastState()

    init(
        model: SubjectWeekModel, monthNames: String?, onAddExtra: ((String?) -> Void)? = nil, namesItself: Bool = true,
        onAddLesson: ((_ draftId: String?) -> Void)? = nil,
        lessonChange: LessonChangeModel? = nil, canReportAbsence: Bool = false, onOpenRoute: ((SchoolRoute) -> Void)? = nil,
        onOpenSubject: @escaping (WeekSubject) -> Void
    ) {
        _model = State(initialValue: model)
        self.monthNames = monthNames
        self.onAddExtra = onAddExtra
        self.namesItself = namesItself
        self.onAddLesson = onAddLesson
        _lessonChange = State(initialValue: lessonChange)
        self.canReportAbsence = canReportAbsence
        self.onOpenRoute = onOpenRoute
        self.onOpenSubject = onOpenSubject
    }

    private var language: String { l10n.language.rawValue }

    var body: some View {
        let days = model.days
        let title = model.heading.map { l10n.t(model.subject.kind.titleKey, $0.name) } ?? l10n.t("subject-timetable-action")
        let weekId = "\(model.offset)|\(model.draftId ?? "")"
        PageFormatReader(monthNames: monthNames) { format in
            SchedPage {
                FailureBanner(failure: model.failure, onRetry: { Task { await model.load() } }) { model.failure = nil }
                if model.heading?.active == false {
                    MbBanner(kind: .info, text: l10n.t("subject-week-inactive"))
                }
                if let draft = model.draft {
                    MbBanner(kind: .warning, text: l10n.t("subject-week-draft-warning", dateLabel(draft.effectiveFrom, weekday: false)))
                }
                MbWeekNavigator(
                    days: days, monthNames: monthNames, showsCurrent: model.offset != 0, identifier: "subject.week.label",
                    onPrevious: model.previous, onCurrent: model.current, onNext: model.next
                )
                table(days: days)
                ForEach(model.exceptions, id: \.date) { day in
                    MbListRow(primary: day.names.joined(separator: " · "), secondary: dateLabel(day.date))
                }
                otherWeeks
            }
            .mbPageTitle(namesItself ? title : nil)
            .preference(key: MbTitleMenuKey.self, value: menu)
            .mbBottomSheet(isPresented: $choosing, title: l10n.t("subject-week-versions")) { versions }
            .toolbar {
                if let onAddExtra {
                    ToolbarItem(placement: .topBarTrailing) {
                        MbIconButton(icon: "plus", label: l10n.t("extra-add-action")) { onAddExtra(model.focus.map(FamilyWeekLogic.iso)) }
                            .accessibilityIdentifier("subject.week.extra.add")
                    }
                }
            }
            .background {
                if let lessonChange, let onOpenRoute, model.draftId == nil {
                    Color.clear.lessonChangeSheet(
                        model: lessonChange, format: format, l10n: l10n, canReportAbsence: canReportAbsence, open: onOpenRoute
                    )
                }
            }
            .overlay(alignment: .bottom) { if lessonChange != nil { MbToastHost(state: toasts) } }
            .mbLoad(owner: model, name: "context", refreshable: false) { await model.loadContext() }
            .mbLoad(id: weekId, owner: model) {
                await model.load()
                if let lessonChange, model.draftId == nil, let first = model.days.first {
                    lessonChange.selectDay(FamilyWeekLogic.iso(first))
                    await lessonChange.load()
                }
                return model.failure == nil
            }
            .onChange(of: lessonChange?.toast) { _, toast in
                guard let toast, let lessonChange else { return }
                lessonChange.toast = nil
                switch toast {
                case .done(let change):
                    toasts.show(l10n.t("change-done"), actionLabel: l10n.t("change-undo")) {
                        Task { await lessonChange.undo(change) }
                    }
                case .added(let change):
                    if let change {
                        toasts.show(l10n.t("change-add-done"), actionLabel: l10n.t("change-undo")) {
                            Task { await lessonChange.undo(change) }
                        }
                    } else {
                        toasts.show(l10n.t("change-add-done"))
                    }
                case .undone:
                    toasts.show(l10n.t("change-undone"))
                }
                Task { await model.load() }
            }
        }
    }

    /// The other weeks this one leads to, each said to be a group, a teacher or a room (048 FR-020).
    @ViewBuilder private var otherWeeks: some View {
        let links = model.links
        if !links.isEmpty {
            MbSectionHeader(text: l10n.t("subject-week-other"))
            MbListCard {
                ForEach(Array(links.enumerated()), id: \.offset) { index, link in
                    let (kind, icon) = switch link.0.kind {
                    case .teacher: ("timetable-field-teacher", "user")
                    case .room: ("timetable-field-room", "school")
                    default: ("timetable-field-group", "users")
                    }
                    MbListRow(
                        primary: link.1, secondary: l10n.t(kind), showDivider: index < links.count - 1,
                        onTap: { onOpenSubject(link.0) },
                        leading: { MbIconTile(icon: icon) }, trailing: { MbChevron() }
                    )
                }
            }
        }
    }

    /// The office's version switch is offered only when a draft is open (019 FR-013, 048 FR-021).
    private var menu: MbTitleMenu? {
        guard model.office, !model.drafts.isEmpty else { return nil }
        let label = model.draft.map { l10n.t("subject-week-draft") + " · " + $0.label } ?? l10n.t("subject-week-in-force")
        return MbTitleMenu(label: label) { choosing = true }
    }

    /// The timetable in force, then each open draft, in the sheet the title opens.
    private var versions: some View {
        MbListCard {
            version(l10n.t("subject-week-in-force"), l10n.t("subject-week-in-force-now"), id: nil, last: false)
            ForEach(model.drafts) { draft in
                version(
                    draft.label, l10n.t("subject-week-draft-starts", dateLabel(draft.effectiveFrom, weekday: false)),
                    id: draft.id, last: draft.id == model.drafts.last?.id
                )
            }
        }
        .padding([.horizontal, .bottom], Tokens.Space.s4)
    }

    private func version(_ name: String, _ detail: String, id: String?, last: Bool) -> some View {
        MbListRow(
            primary: name, secondary: detail, selected: model.draftId == id, showDivider: !last,
            onTap: {
                model.show(draft: id)
                choosing = false
            },
            leading: { EmptyView() },
            trailing: { if model.draftId == id { MbIconImage(name: "check", size: 20, color: theme.colors.mainText) } }
        )
    }

    @ViewBuilder private func table(days: [LocalDate]) -> some View {
        let week = model.sessions.map(\.week)
        let lessons = FamilyWeekLogic.lessons(
            sessions: week, days: days, l10n: l10n, digits: digits, overlapping: SubjectWeekLogic.overlapping(week),
            marksDeparted: model.office, monthNames: monthNames
        )
        if !lessons.isEmpty {
            let serverCounts: [Int: Int]? = (model.draftId == nil ? lessonChange?.dayCountsByDate : nil).flatMap { map in
                guard !map.isEmpty else { return nil }
                var byIndex: [Int: Int] = [:]
                for (index, date) in days.enumerated() {
                    if let count = map[FamilyWeekLogic.iso(date)] { byIndex[index] = count }
                }
                return byIndex.isEmpty ? nil : byIndex
            }
            let onSelect: ((String) -> Void)? = (model.draftId == nil && lessonChange != nil) ? { sessionId in
                guard let lesson = lessonChange?.week?.lessons.first(where: { $0.sessionId == sessionId }) else { return }
                lessonChange?.open(lesson)
            } : nil
            MbWeekTable(
                days: SchoolWeek.tableDays(
                    days: days, today: model.today, weekendDays: model.weekendDays,
                    language: language, monthNames: monthNames, digits: digits
                ),
                lessons: lessons, weekKey: FamilyWeekLogic.iso(days[0]),
                initialDay: model.focus.flatMap { days.firstIndex(of: $0) },
                dayCounts: serverCounts,
                onSelectLesson: onSelect
            )
        } else {
            switch model.answer {
            case .received:
                let add = [.group, .teacher].contains(model.subject.kind) && model.heading?.active != false ? onAddLesson : nil
                MbEmptyState(
                    text: l10n.t("subject-week-empty"), detail: add.map { _ in l10n.t("subject-week-add-help") }, icon: "calendar-days",
                    actionLabel: add.map { _ in l10n.t("timetable-slot-add") },
                    onAction: add.map { open in { open(model.draftId ?? model.drafts.first?.id) } }
                )
                .frame(maxWidth: .infinity, minHeight: 240)
            case .unavailable:
                MbEmptyState(text: l10n.t("android-schedule-unavailable"), icon: "calendar-days").frame(maxWidth: .infinity, minHeight: 240)
            case .waiting:
                MbSkeleton(rows: 4)
            }
        }
    }

    private func dateLabel(_ iso: String, weekday: Bool = true) -> String {
        guard let date = LocalDate(iso: iso) else { return iso }
        let short = formatShortDate(date, language: language, monthNames: monthNames, digits: digits)
        return weekday ? weekdayName(date, language: language) + " " + short : short
    }
}
