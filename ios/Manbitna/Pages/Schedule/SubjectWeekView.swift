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

    @Environment(\.mbTheme) private var theme
    @Environment(\.l10n) private var l10n
    @Environment(\.schoolDigits) private var digits

    init(
        model: SubjectWeekModel, monthNames: String?, onAddExtra: ((String?) -> Void)? = nil,
        onOpenSubject: @escaping (WeekSubject) -> Void
    ) {
        _model = State(initialValue: model)
        self.monthNames = monthNames
        self.onAddExtra = onAddExtra
        self.onOpenSubject = onOpenSubject
    }

    private var language: String { l10n.language.rawValue }

    var body: some View {
        let days = model.days
        let title = model.heading.map { l10n.t(model.subject.kind.titleKey, $0.name) } ?? l10n.t("subject-timetable-action")
        SchedPage {
            if let draft = model.draft {
                Text(verbatim: l10n.t("subject-week-draft") + " · " + draft.label)
                    .mbText(theme.type.body).foregroundStyle(theme.colors.fg2)
            }
            FailureBanner(failure: model.failure, onRetry: { Task { await model.load() } }) { model.failure = nil }
            if model.heading?.active == false {
                MbBanner(kind: .info, text: l10n.t("subject-week-inactive"))
            }
            if model.office && !model.drafts.isEmpty { versions }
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
        .mbPageTitle(title)
        .toolbar {
            if let onAddExtra {
                ToolbarItem(placement: .topBarTrailing) {
                    MbIconButton(icon: "plus", label: l10n.t("extra-add-action")) { onAddExtra(model.focus.map(FamilyWeekLogic.iso)) }
                        .accessibilityIdentifier("subject.week.extra.add")
                }
            }
        }
        .mbLoad(owner: model, name: "context", refreshable: false) { await model.loadContext() }
        .mbLoad(id: "\(model.offset)|\(model.draftId ?? "")", owner: model) { await model.load(); return model.failure == nil }
    }

    /// The timetable in force, then each open draft (FR-013).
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
            .padding(.horizontal, Tokens.Space.s4)
        }
    }

    private var versions: some View {
        VStack(alignment: .leading, spacing: 6) {
            MbSectionHeader(text: l10n.t("subject-week-versions"))
            MbChipFlowLayout(spacing: 6, lineSpacing: 6) {
                MbButton(l10n.t("subject-week-in-force"), variant: model.draftId == nil ? .primary : .secondary) { model.show(draft: nil) }
                ForEach(model.drafts) { draft in
                    MbButton(
                        l10n.t("subject-week-draft-label", draft.label, dateLabel(draft.effectiveFrom, weekday: false)),
                        variant: model.draftId == draft.id ? .primary : .secondary
                    ) { model.show(draft: draft.id) }
                }
            }
        }
    }

    @ViewBuilder private func table(days: [LocalDate]) -> some View {
        let week = model.sessions.map(\.week)
        let lessons = FamilyWeekLogic.lessons(
            sessions: week, days: days, l10n: l10n, digits: digits, overlapping: SubjectWeekLogic.overlapping(week)
        )
        if !lessons.isEmpty {
            MbWeekTable(
                days: SchoolWeek.tableDays(
                    days: days, today: model.today, weekendDays: model.weekendDays,
                    language: language, monthNames: monthNames, digits: digits
                ),
                lessons: lessons, weekKey: FamilyWeekLogic.iso(days[0]),
                initialDay: model.focus.flatMap { days.firstIndex(of: $0) }
            )
        } else {
            switch model.answer {
            case .received:
                MbEmptyState(text: l10n.t("subject-week-empty"), icon: "calendar-days").frame(maxWidth: .infinity, minHeight: 240)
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
