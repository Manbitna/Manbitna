import SwiftUI

/// The director, administrator and finance-officer home, in the order of 028 M02: the hero with the running or
/// next lesson, what needs a decision, the current sessions, the day's summary and the actions. Blocks the
/// design lacks but the school sends (information lines, fees) follow. A block the person may not see is not in
/// the answer, so nothing here is hidden by the app.
struct OfficeHomeView: View {
    let model: OfficeHomeModel
    let money: SchoolMoney
    let monthNames: String?
    let greeting: String
    let open: (SchoolRoute) -> Void
    let openWeb: (String) -> Void

    @Environment(\.mbTheme) private var theme
    @Environment(\.l10n) private var l10n
    @Environment(\.schoolDigits) private var digits
    @Environment(\.dynamicTypeSize) private var typeSize
    @State private var showingAbsentees = false

    private var number: (Int) -> String { { digits.format(String($0)) } }

    var body: some View {
        VStack(alignment: .leading, spacing: Tokens.Space.s3) {
            hero
            if let failure = model.failure {
                MbBanner(
                    kind: .error, text: failure.userMessage(l10n), actionLabel: l10n.t("sync-retry"),
                    onAction: { Task { await model.load() } }
                )
            }
            if let summary = model.summary {
                blocks(summary)
            } else if model.loading {
                MbSkeleton(rows: 4)
            }
        }
        .padding(Tokens.Space.s4)
        .mbBottomSheet(isPresented: $showingAbsentees, title: l10n.t("absent-today-title")) { absenteeList }
    }

    @ViewBuilder private func blocks(_ summary: HomeWire.HomeSummary) -> some View {
        if let decisions = summary.decisions { decisionsBlock(decisions) }
        if let timeline = summary.timeline { currentBlock(timeline) }
        summaryBlock(summary)
        actions(summary)
        if let info = summary.info, !info.isEmpty { infoBlock(info) }
        if let fees = summary.fees { feesBlock(fees) }
    }

    // MARK: - Hero

    private var hero: some View {
        MbHeaderBand(bottomPadding: Tokens.Space.s4, card: true) {
            VStack(alignment: .leading, spacing: Tokens.Space.s1) {
                if let day = model.summary.flatMap({ LocalDate(iso: $0.date) }) {
                    MbBandMeta(text: formatFullDate(day, language: l10n.language.rawValue, monthNames: monthNames, digits: digits))
                }
                MbBandTitle(text: greeting)
                if let lesson = heroLesson {
                    VStack(alignment: .leading, spacing: 0) {
                        Text(verbatim: lesson.title).mbText(theme.type.bodyStrong).foregroundStyle(theme.colors.onMain)
                        if let detail = lesson.detail { MbBandMeta(text: detail) }
                    }
                    .padding(.top, Tokens.Space.s2)
                    .accessibilityElement(children: .combine)
                    .accessibilityIdentifier("home.lesson")
                }
            }
            .padding(.top, Tokens.Space.s2)
        }
    }

    /// The running lesson, else the next real one, else a quiet day; nothing while the day is still loading.
    private var heroLesson: (title: String, detail: String?)? {
        guard let summary = model.summary, let timeline = summary.timeline else { return nil }
        if let last = model.running.map({ String($0.endTime.prefix(5)) }).max() {
            return (
                l10n.t("home-running-count", model.running.count),
                l10n.t("home-running-until", isolate(digits.format(last)))
            )
        }
        if let next = timeline.upcoming.first(where: { $0.start > summary.now }) {
            return (l10n.t("section-next-session"), "\(next.groupName) · \(isolate(digits.format(next.start)))")
        }
        return timeline.upcoming.isEmpty ? (l10n.t("home-timeline-empty"), nil) : nil
    }

    private func go(_ target: HomeWire.Target) {
        let action = HomeAction(target)
        if let route = action.route { open(route) } else { openWeb(action.webPath) }
    }

    // MARK: - Decisions

    @ViewBuilder private func decisionsBlock(_ decisions: HomeWire.Decisions) -> some View {
        if decisions.calm {
            Text(verbatim: l10n.t("home-decisions-calm")).mbText(theme.type.body).foregroundStyle(theme.colors.fg)
                .accessibilityIdentifier("home.calm")
        } else {
            MbListCard {
                ForEach(decisions.items, id: \.id) { decision in
                    let words = decisionWords(decision)
                    MbListRow(
                        primary: words.title, secondary: words.details.joined(separator: "\n"),
                        showDivider: decision.id != decisions.items.last?.id, onTap: { go(decision.action) },
                        leading: { MbIconTile(icon: decisionIcon(decision.id)) },
                        trailing: {
                            HStack(spacing: Tokens.Space.s2) {
                                MbStatusChip(
                                    kind: decision.tone == .overdue ? .late : .neutral,
                                    label: number(decision.count), showsIcon: false
                                )
                                MbChevron()
                            }
                        }
                    )
                    .accessibilityIdentifier("home.decision.\(decision.id.rawValue)")
                }
            }
            .environment(\.mbRowWraps, true)
        }
    }

    private func decisionIcon(_ id: HomeWire.Decision.IdPayload) -> String {
        switch id {
        case .uncovered: "user-plus"
        case .registers: "clipboard-check"
        case .enrolment: "graduation-cap"
        }
    }

    private struct DecisionWords { var title: String; var details: [String] }

    private func decisionWords(_ decision: HomeWire.Decision) -> DecisionWords {
        switch decision.id {
        case .uncovered:
            let first = decision.first.map { l10n.t("home-decision-uncovered-first", $0.groupName, isolate(digits.format($0.start))) }
            return DecisionWords(title: l10n.t("home-decision-uncovered"), details: [first].compactMap { $0 })
        case .registers:
            let oldest = decision.oldest.map {
                l10n.t("home-decision-registers-oldest", $0.value1.groupName, dayLabel($0.value2.date), isolate(digits.format($0.value1.start)))
            }
            return DecisionWords(title: l10n.t("home-decision-registers"), details: [oldest].compactMap { $0 })
        case .enrolment:
            var details: [String] = []
            let names = decision.names ?? []
            if !names.isEmpty {
                var line = names.joined(separator: l10n.language == .ar ? "، " : ", ")
                if decision.count > names.count { line += " · " + l10n.t("home-and-more-people", decision.count - names.count) }
                details.append(line)
            }
            if let unverified = decision.unverifiedGuardians, unverified > 0 {
                details.append(l10n.t("home-decision-enrolment-unverified", unverified))
            }
            return DecisionWords(title: l10n.t("home-decision-enrolment"), details: details)
        }
    }

    private func dayLabel(_ iso: String) -> String {
        LocalDate(iso: iso).map { formatShortDate($0, language: l10n.language.rawValue, monthNames: monthNames, digits: digits) } ?? isolate(iso)
    }

    // MARK: - Current sessions

    @ViewBuilder private func currentBlock(_ timeline: HomeWire.Timeline) -> some View {
        let running = model.running
        MbSectionHeader(
            text: l10n.t(running.isEmpty ? "home-timeline-title" : "home-running-title"),
            actionLabel: l10n.t("home-open-today"), onAction: { go(timeline.target) }
        )
        .padding(.horizontal, -Tokens.Space.s4)
        if model.today == nil, model.loading {
            MbSkeleton(rows: 2)
        } else if !running.isEmpty {
            MbListCard {
                ForEach(running) { session in
                    MbListRow(
                        primary: session.groupLabel,
                        secondary: [session.teacherName, session.roomName].compactMap { $0 }.joined(separator: " · "),
                        showDivider: session.id != running.last?.id,
                        onTap: { open(SchoolRoute(.Register, id: session.id)) },
                        trailing: {
                            HStack(spacing: Tokens.Space.s2) {
                                MbStatusChip(kind: .present, label: l10n.t("home-running-tag"), showsIcon: false)
                                MbChevron()
                            }
                        }
                    )
                    .accessibilityIdentifier("home.running")
                }
            }
        }
    }

    // MARK: - Summary

    @ViewBuilder private func summaryBlock(_ summary: HomeWire.HomeSummary) -> some View {
        let registers = summary.attendance == nil ? nil : model.registers
        if registers != nil || summary.groups != nil {
            MbSectionHeader(text: l10n.t("today-summary")).padding(.horizontal, -Tokens.Space.s4)
            MbListCard {
                if let registers, let attendance = summary.attendance {
                    summaryRow(
                        "home-registers-done",
                        detail: l10n.t("home-registers-done-count", number(registers.submitted), number(registers.expected)),
                        icon: "clipboard-check", last: summary.groups == nil
                    ) { go(attendance.detailsTarget) }
                }
                if let groups = summary.groups {
                    summaryRow(
                        "groups-title",
                        detail: l10n.t("home-groups-count", groups.total) + " · "
                            + l10n.t("home-groups-seats", number(groups.seatsTaken), number(groups.groupsFull)),
                        icon: "users", last: true
                    ) { go(groups.target) }
                }
            }
        }
    }

    private func summaryRow(_ key: String, detail: String, icon: String, last: Bool, action: @escaping () -> Void) -> some View {
        MbListRow(
            primary: l10n.t(key), secondary: detail, showDivider: !last, onTap: action,
            leading: { MbIconTile(icon: icon) }, trailing: { MbChevron() }
        )
    }

    // MARK: - Actions

    @ViewBuilder private func actions(_ summary: HomeWire.HomeSummary) -> some View {
        // At accessibility text sizes the three actions stack instead of shrinking their words.
        let layout = typeSize.isAccessibilitySize
            ? AnyLayout(VStackLayout(spacing: Tokens.Space.s2))
            : AnyLayout(HStackLayout(alignment: .top, spacing: Tokens.Space.s2))
        layout {
            if summary.attendance != nil {
                MbButton(l10n.t("absent-today-title"), variant: .secondary, size: .wide) {
                    showingAbsentees = true
                    Task { await model.loadAbsentees() }
                }
                .accessibilityIdentifier("home.absentees")
            }
            ForEach(summary.quickActions, id: \.id) { action in
                MbButton(
                    l10n.t(action.id == .enrolStudent ? "home-action-enrol" : "home-action-new-notice"),
                    variant: .secondary, size: .wide
                ) { go(action.target) }
                .accessibilityIdentifier("home.quick.\(action.id.rawValue)")
            }
        }
    }

    @ViewBuilder private var absenteeList: some View {
        VStack(spacing: Tokens.Space.s3) {
            if let failure = model.absenteesFailure {
                MbBanner(
                    kind: .error, text: failure.userMessage(l10n), actionLabel: l10n.t("sync-retry"),
                    onAction: { Task { await model.loadAbsentees() } }
                )
            }
            if let pupils = model.absentees {
                if pupils.isEmpty {
                    MbEmptyState(text: l10n.t("contact-absent-empty"), icon: "clipboard-check")
                } else {
                    MbListCard {
                        ForEach(pupils) { pupil in
                            MbListRow(
                                primary: pupil.studentName, secondary: pupil.groupLabel,
                                showDivider: pupil.id != pupils.last?.id,
                                leading: { MbIconTile(icon: "user") },
                                trailing: {
                                    MbStatusChip(kind: MbStatusKind(mark: MbAttendanceMark(code: pupil.mark)), label: l10n.t("mark-\(pupil.mark)"))
                                }
                            )
                        }
                    }
                    // The follow-up page calls guardians.
                    if let target = model.summary?.attendance?.absentTarget {
                        MbButton(l10n.t("home-marks-absent-list"), variant: .secondary, size: .wide) {
                            showingAbsentees = false
                            go(target)
                        }
                    }
                }
            } else if model.absenteesFailure == nil {
                MbSkeleton(rows: 3)
            }
        }
        .padding(Tokens.Space.s4)
    }

    // MARK: - Information lines

    private func infoBlock(_ lines: [HomeWire.InfoLine]) -> some View {
        MbListCard {
            ForEach(lines, id: \.id) { line in
                let words = infoWords(line)
                MbListRow(
                    primary: words.title, secondary: words.detail, showDivider: line.id != lines.last?.id, onTap: { go(line.action) },
                    trailing: { Text(verbatim: words.action).mbText(theme.type.small).foregroundStyle(theme.colors.main) }
                )
            }
        }
    }

    private func infoWords(_ line: HomeWire.InfoLine) -> (title: String, detail: String?, action: String) {
        switch line.id {
        case .notice:
            let title = "\(number(line.unread ?? 0)) \(l10n.t("home-decision-notice"))"
            let detail = (line.families).map { l10n.t("home-notice-read", number(line.opened ?? 0), number($0)) }
            return (title, detail, l10n.t("home-decision-notice-action"))
        case .contracts:
            let title = "\(number(line.total ?? 0)) \(l10n.t("home-decision-contracts"))"
            let detail = line.firstName.map { name in
                l10n.t("home-info-contract", name, line.firstEndsOn.map(dayLabel) ?? "")
            }
            return (title, detail, l10n.t("home-decision-contracts-action"))
        }
    }

    // MARK: - Fees

    private func feesBlock(_ fees: HomeWire.Fees) -> some View {
        let words = TuitionFormat(context: TuitionContext(money: money, monthNames: monthNames), l10n: l10n)
        return VStack(alignment: .leading, spacing: Tokens.Space.s2) {
            MbSectionHeader(text: l10n.t("tuition-home-title"))
            TuitionFigures(figures: [
                TuitionFigure(label: l10n.t("tuition-outstanding"), value: words.amount(fees.outstanding)),
                TuitionFigure(label: l10n.t("tuition-home-overdue"), value: words.amount(fees.overdue), kind: .absent),
                TuitionFigure(label: l10n.t("tuition-summary-collected"), value: words.amount(fees.collectedThisMonth), kind: .present),
            ])
            .padding(.horizontal, -Tokens.Space.s4)
            if !fees.recentPayments.isEmpty {
                MbSectionHeader(text: l10n.t("tuition-home-recent"))
                ForEach(Array(fees.recentPayments.enumerated()), id: \.offset) { _, payment in
                    MbListRow(
                        primary: payment.payerName,
                        secondary: [words.day(payment.receivedOn), words.method(payment.kind)].compactMap { $0 }.joined(separator: " · "),
                        onTap: { go(payment.target) },
                        trailing: { Text(verbatim: words.amount(payment.amount)).mbText(theme.type.bodyStrong).foregroundStyle(theme.colors.fg).monospacedDigit() }
                    )
                }
            }
            MbButton(l10n.t("tuition-home-open"), variant: .secondary) { go(fees.target) }
        }
    }
}
