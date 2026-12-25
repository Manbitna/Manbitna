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
    /// The school row of the app bar; the shell draws no other school header on this page (028 M02).
    var identity: OfficeIdentity?
    var scanEntrance: (() -> Void)?
    let open: (SchoolRoute) -> Void
    let openWeb: (String) -> Void

    @Environment(\.mbTheme) private var theme
    @Environment(\.l10n) private var l10n
    @Environment(\.schoolDigits) private var digits
    @Environment(\.dynamicTypeSize) private var typeSize
    @State private var showingAbsentees = false
    @State private var attentionExpanded = false

    private var number: (Int) -> String { { digits.format(String($0)) } }

    var body: some View {
        VStack(alignment: .leading, spacing: 0) {
            hero
            VStack(alignment: .leading, spacing: Tokens.Space.s3) {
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
        }
        .mbBottomSheet(isPresented: $showingAbsentees, title: l10n.t("absent-today-title")) { absenteeList }
    }

    @ViewBuilder private func blocks(_ summary: HomeWire.HomeSummary) -> some View {
        if let cards = summary.attention?.cards, !cards.isEmpty { attentionBlock(cards) }
        if let decisions = summary.decisions { decisionsBlock(decisions) }
        if let timeline = summary.timeline { currentBlock(timeline) }
        summaryBlock(summary)
        actions(summary)
        // 050: below the urgent items.
        MenuNote().padding(.horizontal, Tokens.Space.s4)
        if let info = summary.info, !info.isEmpty { infoBlock(info) }
        // The director's home ends with the day (028 M02); only the finance officer, who has no day, sees fees.
        if let fees = summary.fees, summary.timeline == nil { feesBlock(fees) }
    }

    // MARK: - Hero

    /// The app bar (028 M02, as the responsive web): full width from the top, the school row, then the greeting.
    private var hero: some View {
        MbHeaderBand(bottomPadding: Tokens.Space.s5, stretches: true) {
            VStack(alignment: .leading, spacing: Tokens.Space.s1) {
                if let identity {
                    MbBandIdentity(
                        schoolName: identity.schoolName, roleAndPerson: identity.roleAndPerson,
                        switchLabel: l10n.t("nav-switch-context"), action: identity.onSwitch, search: identity.onSearch
                    ) {
                        // the same mark the school header falls back to when the school has no logo
                        if let logo = identity.logo { SchoolLogoView(logo: logo).padding(4) } else {
                            MbMark(kind: .school, size: 36, contentDescription: l10n.t("logo-alt", identity.schoolName))
                        }
                    }
                    .padding(.bottom, Tokens.Space.s4)
                }
                if let summary = model.summary, let day = LocalDate(iso: summary.date) {
                    HStack {
                        MbBandMeta(text: formatFullDate(day, language: l10n.language.rawValue, monthNames: monthNames, digits: digits))
                            .frame(maxWidth: .infinity, alignment: .leading)
                        MbBandMeta(text: isolate(digits.format(String(summary.now.prefix(5)))))
                    }
                }
                MbBandTitle(text: greeting)
                HStack(alignment: .bottom, spacing: Tokens.Space.s2) {
                    VStack(alignment: .leading, spacing: 0) {
                        if let lesson = heroLesson {
                            Text(verbatim: lesson.title).mbText(theme.type.bodyStrong).foregroundStyle(theme.colors.onMain)
                            if let detail = lesson.detail { MbBandMeta(text: detail) }
                        }
                    }
                    .frame(maxWidth: .infinity, alignment: .leading)
                    .accessibilityElement(children: .combine)
                    .accessibilityIdentifier("home.lesson")
                    if let scanEntrance {
                        MbBandButton(icon: "camera", label: l10n.t("scan-attendance"), action: scanEntrance)
                            .accessibilityIdentifier("home.scan")
                    }
                    if let count = model.summary?.notificationUnreadBadge {
                        MbBandButton(icon: "bell", label: l10n.t("notification-center-title"), count: count) {
                            open(SchoolRoute(.NotificationCenter))
                        }
                        .accessibilityIdentifier("home.notifications")
                    }
                }
                .padding(.top, Tokens.Space.s2)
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

    // MARK: - Attention

    /// First on the home, above what waits for a decision (027 FR-028): one card shape and height, at most
    /// five until «عرض الكل (n)» expands the rest in place (FR-030).
    @ViewBuilder private func attentionBlock(_ cards: [HomeWire.AttentionCard]) -> some View {
        MbSectionHeader(text: l10n.t("attention-title")).padding(.horizontal, -Tokens.Space.s4)
        ForEach(AttentionBlock.shown(cards, expanded: attentionExpanded), id: \.id) { card in attentionCard(card) }
        if let total = AttentionBlock.hiddenCount(cards, expanded: attentionExpanded) {
            MbButton(digits.format(l10n.t("attention-show-all", total)), variant: .quiet, size: .wide) {
                attentionExpanded = true
            }
            .accessibilityIdentifier("home.attention.all")
        }
    }

    private func attentionCard(_ card: HomeWire.AttentionCard) -> some View {
        let colors = theme.colors
        let urgent = card.urgent || card.escalated
        let route = AttentionBlock.route(for: card.action)
        let word = card.word.isEmpty ? l10n.t("attention-kind-generic") : card.word
        let shape = RoundedRectangle(cornerRadius: theme.radius.panel)
        return VStack(alignment: .leading, spacing: Tokens.Space.s1) {
            HStack(spacing: Tokens.Space.s2) {
                MbIconImage(name: AttentionBlock.icon(kind: card.kind), size: 18, color: urgent ? colors.late : colors.mainText)
                Text(verbatim: word).mbText(theme.type.small).fontWeight(.semibold)
                    .foregroundStyle(urgent ? colors.late : colors.mainText)
            }
            Text(verbatim: card.title).mbText(theme.type.bodyStrong).foregroundStyle(colors.fg).mbLineLimit(1)
            Text(verbatim: card.status).mbText(theme.type.small).foregroundStyle(colors.fg2).mbLineLimit(1)
            HStack {
                Spacer(minLength: 0)
                MbButton(card.action.label, variant: .tinted, enabled: route != nil) {
                    if let route { open(route) }
                }
            }
            .padding(.top, Tokens.Space.s2)
        }
        .padding(Tokens.Space.s4)
        .frame(maxWidth: .infinity, alignment: .leading)
        .background(urgent ? colors.late.opacity(0.12) : Color.clear, in: shape)
        .background(colors.raised, in: shape)
        .overlay(shape.stroke(urgent ? colors.late.opacity(0.3) : colors.line))
        .accessibilityElement(children: .contain)
        .accessibilityIdentifier("home.attention.\(card.id)")
    }

    // MARK: - Decisions

    /// What waits, as amber rows (028 FR-025). With the register list at hand, the overdue row replaces the
    /// summary's own registers line.
    @ViewBuilder private func decisionsBlock(_ decisions: HomeWire.Decisions) -> some View {
        let late = model.outstanding?.filter(\.overdue)
        let rest = decisions.items.filter { $0.count > 0 && (late == nil || $0.id != .registers) }
        if let late, !late.isEmpty { overdueRow(late) }
        ForEach(rest, id: \.id) { decision in
            let words = decisionWords(decision)
            let detail = words.details.joined(separator: "\n")
            MbNoticeRow(
                icon: decisionIcon(decision.id), title: words.title, detail: detail.isEmpty ? nil : detail,
                action: number(decision.count)
            ) { go(decision.action) }
            .accessibilityIdentifier("home.decision.\(decision.id.rawValue)")
        }
        // The calm sentence would contradict a «يحتاج انتباهك» block above it.
        if rest.isEmpty, late?.isEmpty ?? true, (model.summary?.attention?.cards ?? []).isEmpty {
            Text(verbatim: l10n.t("home-decisions-calm")).mbText(theme.type.body).foregroundStyle(theme.colors.fg)
                .accessibilityIdentifier("home.calm")
        }
    }

    /// The last end time when all are today's, else the oldest one.
    private func overdueRow(_ late: [OutstandingRegister]) -> some View {
        let today = model.summary?.date
        let detail: String? = if late.allSatisfy({ $0.sessionDate == today }) {
            late.map { String($0.endTime.prefix(5)) }.max().map { l10n.t("home-overdue-ended", isolate(digits.format($0))) }
        } else {
            late.min { ($0.sessionDate, $0.startTime) < ($1.sessionDate, $1.startTime) }.map {
                l10n.t("home-decision-registers-oldest", $0.groupLabel, dayLabel($0.sessionDate), isolate(digits.format(String($0.startTime.prefix(5)))))
            }
        }
        return MbNoticeRow(
            icon: "clock", title: digits.format(l10n.t("home-overdue-count", late.count)), detail: detail,
            action: l10n.t("home-review")
        ) { open(SchoolRoute(.Outstanding)) }
        .accessibilityIdentifier("home.decision.registers")
    }

    private func decisionIcon(_ id: HomeWire.Decision.IdPayload) -> String {
        switch id {
        case .uncovered: "users"
        case .registers: "clipboard-check"
        case .enrolment: "user-plus"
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

    /// The classes running now, else the next ones of the day.
    @ViewBuilder private func currentBlock(_ timeline: HomeWire.Timeline) -> some View {
        let running = model.running
        let rows = running.isEmpty ? model.next : running
        // The interval the rows share, said once in the heading.
        let intervals = Set(rows.map { "\($0.startTime.prefix(5))\u{00A0}\u{2060}–\u{2060}\u{00A0}\($0.endTime.prefix(5))" })
        let title = l10n.t(!running.isEmpty ? "home-running-tag" : rows.isEmpty ? "today-sessions-title" : "section-next-session")
        MbSectionHeader(
            text: intervals.count == 1 ? "\(title) · \(isolate(digits.format(intervals.first!)))" : title,
            actionLabel: l10n.t("home-open-today"), onAction: { go(timeline.target) }
        )
        .padding(.horizontal, -Tokens.Space.s4)
        if model.today == nil, model.loading {
            MbSkeleton(rows: 2)
        } else if !rows.isEmpty, let date = model.today?.date {
            MbListCard {
                ForEach(rows) { session in
                    let interval = intervals.count == 1 ? nil : isolate(digits.format(String(session.startTime.prefix(5))))
                    MbListRow(
                        primary: session.groupLabel,
                        secondary: [interval, session.teacherName, session.roomName].compactMap { $0 }.joined(separator: " · "),
                        showDivider: session.id != rows.last?.id,
                        onTap: {
                            open(SchoolRoute(.Register, id: session.id, relatedId: session.groupId, date: date))
                        },
                        trailing: {
                            if let tag = progressTag(session) { MbStatusChip(kind: .neutral, label: tag, showsIcon: false) }
                            MbChevron()
                        }
                    )
                    .accessibilityIdentifier(running.isEmpty ? "home.next" : "home.running")
                }
            }
        }
    }

    /// How far the class's register is: nothing marked yet says to start, then marked of enrolled. The
    /// school sends both only to the office, so nothing shows without them.
    private func progressTag(_ session: OfficeSession) -> String? {
        guard let marked = session.marked, let total = session.total, total > 0 else { return nil }
        return marked == 0 ? l10n.t("home-start-attendance") : l10n.t("home-registers-done-count", number(marked), number(total))
    }

    // MARK: - Summary

    /// Submitted registers out of today's expected ones, then the groups and the pupils (028 FR-025).
    @ViewBuilder private func summaryBlock(_ summary: HomeWire.HomeSummary) -> some View {
        let registers = summary.attendance == nil ? nil : model.registers
        if summary.attendance != nil {
            MbSectionHeader(
                text: l10n.t("today-summary"), actionLabel: l10n.t("absent-today-title"),
                onAction: {
                    showingAbsentees = true
                    Task { await model.loadAbsentees() }
                }
            )
            .padding(.horizontal, -Tokens.Space.s4)
        }
        if let registers, let attendance = summary.attendance { meter(registers, target: attendance.detailsTarget) }
        if let groups = summary.groups {
            buttonRow {
                MbButton(l10n.t("groups-title"), variant: .secondary, icon: "users", size: .wide) { go(groups.target) }
                    .accessibilityIdentifier("home.groups")
                MbButton(l10n.t("students-directory-title"), variant: .secondary, icon: "graduation-cap", size: .wide) {
                    open(SchoolRoute(.Students))
                }
                .accessibilityIdentifier("home.students")
            }
        }
    }

    private func meter(_ registers: RegisterProgress, target: HomeWire.Target) -> some View {
        let count = l10n.t("home-registers-done-count", number(registers.submitted), number(registers.expected))
        let done = registers.expected > 0 ? min(1, Double(registers.submitted) / Double(registers.expected)) : 0
        return MbListCard {
            Button { go(target) } label: {
                VStack(alignment: .leading, spacing: Tokens.Space.s3) {
                    HStack {
                        Text(verbatim: l10n.t("home-registers-done")).mbText(theme.type.bodyStrong).foregroundStyle(theme.colors.fg)
                            .frame(maxWidth: .infinity, alignment: .leading)
                        MbStatusChip(kind: .neutral, label: count, showsIcon: false)
                    }
                    GeometryReader { proxy in
                        Capsule().fill(theme.colors.line)
                            .overlay(alignment: .leading) { Capsule().fill(theme.colors.main).frame(width: proxy.size.width * done) }
                    }
                    .frame(height: 8)
                }
                .padding(Tokens.Space.s4)
                .contentShape(Rectangle())
            }
            .buttonStyle(.plain)
            .accessibilityElement(children: .combine)
            .accessibilityIdentifier("home.registers")
        }
    }

    /// Side by side; stacked at accessibility text sizes instead of shrinking their words.
    private func buttonRow<Content: View>(@ViewBuilder content: () -> Content) -> some View {
        let layout = typeSize.isAccessibilitySize
            ? AnyLayout(VStackLayout(spacing: Tokens.Space.s2))
            : AnyLayout(HStackLayout(alignment: .top, spacing: Tokens.Space.s2))
        return layout { content() }
    }

    // MARK: - Actions

    private func actions(_ summary: HomeWire.HomeSummary) -> some View {
        buttonRow {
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

/// What the office app bar shows of the school and the person; the shell owns the logo and the switcher.
struct OfficeIdentity {
    var schoolName: String
    var roleAndPerson: String
    var logo: SchoolLogo?
    var onSwitch: () -> Void
    var onSearch: (() -> Void)?
}
