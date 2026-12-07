import SwiftUI

/// The child's attendance (P41; Android `family/FamilyAttendanceScreens.kt` and the today card of
/// `home/family/FamilyHomeScreens.kt`, 015 FR-004, FR-033, FR-035): what today says, the week so far and the
/// released history, newest first, scrolling. States and dates are written in the app language and the
/// school's digits; loading, nothing published and unavailable are told apart: loading never says "no attendance".
struct FamilyAttendanceContent: View {
    let monthNames: String?

    @State private var model: FamilyAttendanceModel
    @Environment(\.mbTheme) private var theme
    @Environment(\.l10n) private var l10n
    @Environment(\.schoolDigits) private var digits

    init(subject: FamilySubject, context: PageContext) {
        let zone = context.app.context?.school.timezone
        monthNames = context.app.context?.school.monthNames
        _model = State(initialValue: FamilyAttendanceModel(
            subject: subject, reader: context.familyReader, membershipId: context.familyMembershipId,
            today: FamilyClock.today(zone: zone), weekendDays: context.app.weekendDays, onFailure: context.familyFailure
        ))
    }

    private var words: MbAttendanceWords {
        let catalog = MbAttendanceWords.localized(l10n)
        return model.attendance?.words(fallback: catalog) ?? catalog
    }

    private var stripWords: MbAttendanceWords {
        let catalog = MbAttendanceWords.localized(l10n)
        return model.attendance?.stripWords(fallback: catalog, full: .full(l10n)) ?? catalog
    }

    var body: some View {
        let colors = theme.colors
        ScrollView {
            LazyVStack(alignment: .leading, spacing: Tokens.Space.s3) {
                VStack(alignment: .leading, spacing: 2) {
                    Text(verbatim: l10n.t("family-attendance-title"))
                        .mbText(theme.type.title).foregroundStyle(colors.fg)
                        .accessibilityAddTraits(.isHeader)
                    // Who the history is about, by the stored name.
                    Text(verbatim: model.attendance?.studentName ?? model.subject.name)
                        .mbText(theme.type.body).foregroundStyle(colors.fg2)
                        .fixedSize(horizontal: false, vertical: true)
                        .accessibilityIdentifier("family.attendance.child")
                }
                .padding(.horizontal, Tokens.Space.s4)
                if let failure = model.failure {
                    MbBanner(
                        kind: .error, text: failure.userMessage(l10n), actionLabel: l10n.t("sync-retry"),
                        onAction: { Task { await model.load() } }
                    )
                    .padding(.horizontal, Tokens.Space.s4)
                }
                todayCard
                history
            }
            .padding(.vertical, Tokens.Space.s3)
        }
        .refreshable { await model.load() }
        .task { await model.load() }
    }

    // MARK: Today and the week

    private var todayCard: some View {
        let colors = theme.colors
        let language = l10n.language.rawValue
        return VStack(alignment: .leading, spacing: Tokens.Space.s2) {
            Text(verbatim: l10n.t(
                "family-today-overline", formatDayDate(model.today, language: language, monthNames: monthNames, digits: digits)
            ))
            .mbText(theme.type.small).foregroundStyle(colors.fg2)
            todayStatus
            MbHairline()
            weekSummary
            MbWeekStrip(days: stripDays)
        }
        .padding(.horizontal, Tokens.Space.s4)
        .padding(.vertical, 14)
        .mbCard()
        .padding(.horizontal, Tokens.Space.s4)
    }

    @ViewBuilder private var todayStatus: some View {
        let colors = theme.colors
        switch model.todayStatus {
        case .marked:
            let mark = FamilyAttendanceLogic.dayMark(model.todayEntries)
            HStack(spacing: 10) {
                MbStatusChip(kind: MbStatusKind(mark: mark), label: words.label(of: mark))
                if let arrival = FamilyAttendanceLogic.arrival(model.todayEntries) {
                    Text(verbatim: l10n.t("family-today-detail", arrival.group, isolate(digits.format(arrival.start ?? ""))))
                        .mbText(theme.type.body).foregroundStyle(colors.fg)
                        .frame(maxWidth: .infinity, alignment: .leading)
                }
            }
        case .notPublished:
            // A class is scheduled but its mark is not released: never read as absent or present.
            HStack(spacing: 10) {
                MbStatusChip(kind: .unmarked, label: l10n.t("family-not-published-short"))
                Text(verbatim: l10n.t("family-today-not-published"))
                    .mbText(theme.type.body).foregroundStyle(colors.fg2)
                    .frame(maxWidth: .infinity, alignment: .leading)
            }
        case .noClass:
            // A closure, a rest day or a cancelled class: nothing was scheduled, so nothing is missing.
            Text(verbatim: l10n.t("family-today-no-class")).mbText(theme.type.body).foregroundStyle(colors.fg)
        case .loading:
            MbSkeleton(rows: 1)
        case .unavailable:
            Text(verbatim: l10n.t("android-family-unavailable")).mbText(theme.type.body).foregroundStyle(colors.fg2)
        }
    }

    private var weekSummary: some View {
        let counts = MbMarkCounts.of(model.week.filter { $0 <= model.today }.compactMap { model.marks(on: $0) }.map { Optional($0) })
        let marks = MbAttendanceMark.allCases.filter { counts.of($0) > 0 }
            .map { "\(isolate(digits.format(counts.of($0)))) \(words.label(of: $0))" }
            .joined(separator: " · ")
        return HStack(alignment: .firstTextBaseline) {
            Text(verbatim: l10n.t("family-this-week")).mbText(theme.type.small).foregroundStyle(theme.colors.fg2)
            Spacer(minLength: Tokens.Space.s2)
            Text(verbatim: marks).mbText(theme.type.small).foregroundStyle(theme.colors.fg2)
        }
    }

    private var stripDays: [MbWeekDay] {
        let language = l10n.language.rawValue
        let classDays = model.classDays
        let known = model.todaySessions != nil
        return model.stripDays.map { day in
            let mark = model.marks(on: day)
            let word: String =
                if let mark { stripWords.label(of: mark) }
                else if day > model.today { "–" }
                else if known, !classDays.contains(day) { l10n.t("android-family-no-class-short") }
                else { l10n.t("family-not-published-short") }
            return MbWeekDay(
                label: day == model.today ? l10n.t("family-today-short") : weekdayName(day, language: language),
                mark: mark, word: word, isToday: day == model.today
            )
        }
    }

    // MARK: History

    @ViewBuilder private var history: some View {
        MbSectionHeader(text: l10n.t("section-child-attendance"))
        if model.attendance == nil, model.failure == nil {
            MbSkeleton(rows: 5).padding(.horizontal, Tokens.Space.s4)
        } else if model.attendance != nil, model.entries.isEmpty {
            MbEmptyState(text: l10n.t("family-attendance-empty"), icon: "clipboard-check")
                .frame(maxWidth: .infinity, minHeight: 200)
        } else {
            LazyVStack(spacing: 0) {
                ForEach(Array(model.entries.enumerated()), id: \.offset) { _, entry in row(entry) }
            }
        }
    }

    private func row(_ entry: FamilyDayEntry) -> some View {
        let language = l10n.language.rawValue
        let day = LocalDate(iso: entry.date).map {
            formatDayDate($0, language: language, monthNames: monthNames, digits: digits)
        } ?? entry.date
        var parts = [day]
        if let start = entry.start, let end = entry.end { parts.append(isolate(digits.format("\(start)–\(end)"))) }
        if entry.corrected { parts.append(l10n.t("register-corrected-flag")) }
        return MbListRow(
            primary: entry.group, secondary: parts.joined(separator: " · "),
            trailing: { MbStatusChip(kind: MbStatusKind(mark: entry.mark), label: words.label(of: entry.mark)) }
        )
    }
}
