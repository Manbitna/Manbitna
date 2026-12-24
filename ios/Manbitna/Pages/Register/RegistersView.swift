import SwiftUI

/// Teacher "My registers" (P37; Android `MyRegistersScreen`, 004 US3, 015 FR-001, FR-030): the registers of
/// the last days and today, each with its state at the school and, when marks wait on this phone, where
/// they stand. Without a connection it shows the list saved on this phone.
struct RegistersPage: View {
    let context: PageContext

    // Kept with the tab (028 FR-036).
    @MbKept private var model: RegisterModel?
    @MbKept("registers.loaded") private var loaded: Bool? = nil
    @MbKept("registers.list") private var list = MbDataViewState()
    @MbKept("registers.attempt") private var attempt = 0
    @MbKept("registers.loads") private var loads = MbLoadAnchor()

    @Environment(\.mbTheme) private var theme
    @Environment(\.l10n) private var l10n
    @Environment(\.schoolDigits) private var digits

    init(context: PageContext) {
        self.context = context
        _model = MbKept(wrappedValue: RegisterModel.make(app: context.app), "registers.model")
    }

    private var offline: OfflineWork { context.app.offline }
    private var monthNames: String? { context.app.context?.school.monthNames }

    /// Today in the school's time zone, six days back to tomorrow (exclusive).
    private var range: (from: String, to: String) {
        var calendar = Calendar(identifier: .gregorian)
        calendar.timeZone = TimeZone(identifier: context.app.context?.school.timezone ?? "") ?? .current
        let today = calendar.startOfDay(for: Date())
        func day(_ offset: Int) -> String {
            let date = calendar.date(byAdding: .day, value: offset, to: today) ?? today
            let c = calendar.dateComponents([.year, .month, .day], from: date)
            return String(format: "%04d-%02d-%02d", c.year ?? 0, c.month ?? 0, c.day ?? 0)
        }
        return (day(-6), day(1))
    }

    var body: some View {
        Group {
            if let model {
                let registers = model.myRegisters.toDoFirst
                let sent = registers.filter { $0.status == "submitted" }
                let todo = registers.filter { $0.status != "submitted" }
                // The local model, so the list also works offline (004): the views and rows are drawn from it, as on the web.
                LocalRowsView(
                    source: LiveQueueSource(api: context.app.api, membershipId: context.app.context?.membershipId ?? ""),
                    printPath: "/registers/mine/print", title: l10n.t("register-my-title"), emptyText: l10n.t("register-empty"),
                    rows: (list.view == "sent" ? sent : todo).map { row($0, state: model.localStates[$0.session.id]) },
                    phase: loaded == nil ? .loading : loaded == true ? .ready : .failed,
                    onRetry: { attempt += 1 },
                    views: [
                        MbViewTab(key: "todo", label: l10n.t("register-view-todo"), count: loaded == true ? todo.count : nil),
                        MbViewTab(key: "sent", label: l10n.t("register-view-sent"), count: loaded == true ? sent.count : nil),
                    ],
                    state: $list,
                    onOpen: { context.open(SchoolRoute(.Register, id: $0)) },
                    header: {
                        EndedRoleNotice(offline: offline, monthNames: monthNames)
                        if model.listFromSavedCopy { MbBanner(kind: .info, text: l10n.t("offline-banner")) }
                    }
                )
            } else {
                MbEmptyState(text: l10n.t("android-school-work-unavailable"))
            }
        }
        .background(theme.colors.bg)
        .mbLoad(id: "\(attempt)-\(offline.contentRevision)", owner: loads) {
            guard let model else { return true }
            let range = range
            let ok = await model.loadMine(from: range.from, to: range.to)
            loaded = ok
            return ok
        }
        .task(id: offline.stateRevision) { await refreshStates() }
    }

    private func row(_ item: RegisterListing, state: SyncIndicator?) -> MbDataRow {
        MbDataRow(
            id: item.session.id, title: item.session.group.label,
            // Where the marks stand when they wait on this phone.
            second: [
                mbLtr(digits.format("\(item.session.startTime)–\(item.session.endTime)")),
                item.cover ? l10n.t("cover-badge") : nil,
                state.map { MbSyncState($0).label(time: nil, l10n: l10n) },
            ].compactMap { $0 }.joined(separator: " · "),
            chip: MbDataChip(kind: item.statusKind, label: item.statusLabel(l10n)), day: dateLabel(item.session.sessionDate)
        )
    }

    private func dateLabel(_ iso: String) -> String {
        LocalDate(iso: iso).map { formatDayDate($0, language: l10n.language.rawValue, monthNames: monthNames, digits: digits) }
            ?? l10n.t("android-register-date-unavailable")
    }

    private func refreshStates() async {
        guard let model, loaded == true else { return }
        await model.refreshStates()
    }
}

/// One register waiting for the teacher: group, day, time and state chips; opens the register.
struct RegisterDueCard: View {
    let item: RegisterListing
    var state: SyncIndicator?
    var dateLabel: String?
    let onOpen: () -> Void

    @Environment(\.mbTheme) private var theme
    @Environment(\.l10n) private var l10n
    @Environment(\.schoolDigits) private var digits
    @Environment(\.dynamicTypeSize) private var typeSize
    @ScaledMetric(relativeTo: .body) private var minHeight: CGFloat = 64

    var body: some View {
        let colors = theme.colors
        // At the accessibility sizes the chips go under the text: beside it they left a column so narrow that
        // words broke in the middle and "Envoyé" was cut to "Envo…".
        let layout = typeSize.isAccessibilitySize
            ? AnyLayout(VStackLayout(alignment: .leading, spacing: Tokens.Space.s2))
            : AnyLayout(HStackLayout(alignment: .center, spacing: Tokens.Space.s3))
        // "سجل اليوم" read as "today's register" on a past row; the scope is a whole-day register, not a date.
        let scope = l10n.t(item.scope == "day" ? "register-scope-daily" : "register-scope-session")
        let times = isolate(digits.format("\(item.session.startTime)–\(item.session.endTime)"))
        let timeLine = [scope, times].joined(separator: " · ")
        Button(action: onOpen) {
            VStack(alignment: .leading, spacing: Tokens.Space.s2) {
                layout {
                    VStack(alignment: .leading, spacing: 0) {
                        Text(verbatim: item.session.group.label).mbText(theme.type.bodyStrong).foregroundStyle(colors.fg)
                        if let dateLabel { Text(verbatim: dateLabel).mbText(theme.type.small).foregroundStyle(colors.fg2) }
                        Text(verbatim: timeLine)
                            .mbText(theme.type.small).foregroundStyle(colors.fg2)
                    }
                    .frame(maxWidth: .infinity, alignment: .leading)
                    VStack(alignment: typeSize.isAccessibilitySize ? .leading : .trailing, spacing: Tokens.Space.s1) {
                        if item.cover { MbStatusChip(kind: .excused, label: l10n.t("cover-badge")) }
                        MbStatusChip(kind: item.statusKind, label: item.statusLabel(l10n))
                    }
                }
                if let state {
                    MbSyncIndicator(state: MbSyncState(state), onRetry: nil)
                }
            }
            .padding(.horizontal, Tokens.Space.s4)
            .padding(.vertical, Tokens.Space.s3)
            .frame(maxWidth: .infinity, minHeight: minHeight, alignment: .leading)
            .mbCard()
            .contentShape(Rectangle())
        }
        .buttonStyle(.plain)
        .accessibilityElement(children: .combine)
        .accessibilityAddTraits(.isButton)
        .accessibilityIdentifier("register-row")
    }
}

extension RegisterListing {
    var statusKind: MbStatusKind {
        switch status {
        case "submitted": .present
        case "untouched": .unmarked
        default: .neutral
        }
    }

    func statusLabel(_ l10n: L10n) -> String {
        switch status {
        case "submitted": l10n.t("register-status-submitted")
        case "untouched": l10n.t("register-status-untouched")
        default: l10n.t("register-status-in-progress")
        }
    }
}

extension Array where Element == RegisterListing {
    /// What still needs the teacher first, the oldest day leading; the sent registers after, the newest first
    /// (the last week's sent registers no longer bury the work to do, 017 FR-040).
    var toDoFirst: [RegisterListing] {
        func key(_ item: RegisterListing) -> (String, String) { (item.session.sessionDate, item.session.startTime) }
        let todo = filter { $0.status != "submitted" }.sorted { key($0) < key($1) }
        let sent = filter { $0.status == "submitted" }.sorted { key($0) > key($1) }
        return todo + sent
    }
}
