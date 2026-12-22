import SwiftUI

// Outstanding and ReleaseQueue (P36; 004 US4, US5). Port of Android `followup/FollowupScreens.kt`
// `OutstandingRegistersScreen` and `ReleaseQueueScreen`. A row opens its register; Remind is reviewed, then asks the teacher of
// record (one reminder per register per hour, the school refuses a second); Release shows a submitted register
// to families under the `office_review` policy.

struct OutstandingView: View {
    let setting: AbsencePageSetting
    let open: (SchoolRoute) -> Void
    @State private var model: OutstandingModel
    /// The register whose reminder is under review.
    @State private var reviewing: OutstandingRegister?

    @Environment(\.l10n) private var l10n
    @Environment(\.schoolDigits) private var digits
    @Environment(\.mbTheme) private var theme
    @Environment(\.dynamicTypeSize) private var typeSize

    init(service: any OfficeRegistersService, setting: AbsencePageSetting, open: @escaping (SchoolRoute) -> Void) {
        self.setting = setting
        self.open = open
        _model = State(initialValue: OutstandingModel(service: service))
    }

    /// Overdue only, oldest first, by date.
    private var days: [(date: String, items: [OutstandingRegister])] {
        Dictionary(grouping: model.items.filter(\.overdue), by: \.sessionDate).sorted { $0.key < $1.key }
            .map { ($0.key, $0.value.sorted { ($0.startTime, $0.groupLabel) < ($1.startTime, $1.groupLabel) }) }
    }

    var body: some View {
        ScrollView {
            LazyVStack(alignment: .leading, spacing: Tokens.Space.s3) {
                if let problem = model.problem, reviewing == nil {
                    AbsenceProblemBanner(error: problem) { Task { await model.load() } }
                }
                if !model.loaded {
                    MbSkeleton(rows: 4)
                } else if days.isEmpty && model.problem == nil {
                    MbEmptyState(text: l10n.t("outstanding-empty"), icon: "clipboard-check").frame(maxWidth: .infinity)
                } else {
                    ForEach(days, id: \.date) { day in
                        HStack {
                            Text(verbatim: dayName(day.date)).mbText(theme.type.heading).foregroundStyle(theme.colors.fg)
                                .frame(maxWidth: .infinity, alignment: .leading)
                                .accessibilityAddTraits(.isHeader)
                            MbStatusChip(
                                kind: .late, label: l10n.t("outstanding-late-count", digits.format(String(day.items.count))), showsIcon: false
                            )
                        }
                        ForEach(day.items) { card($0) }
                    }
                }
            }
            .padding(Tokens.Space.s4)
        }
        .background(theme.colors.bg)
        .mbLoad(owner: model) { await model.load(); return model.problem == nil }
        .mbBottomSheet(
            isPresented: Binding(get: { reviewing != nil }, set: { if !$0 { reviewing = nil } }), title: l10n.t("home-remind")
        ) {
            if let reviewing { review(reviewing) }
        }
    }

    private func dayName(_ iso: String) -> String {
        LocalDate(iso: iso).map { formatDayDate($0, language: l10n.language.rawValue, monthNames: setting.monthNames, digits: digits) } ?? iso
    }

    private func clock(_ item: OutstandingRegister) -> String {
        AbsenceFormat.clock(item.startTime, item.endTime, digits: digits)
    }

    private func card(_ item: OutstandingRegister) -> some View {
        let route = SchoolRoute(.Register, id: item.sessionId, relatedId: item.groupId, date: item.sessionDate)
        let layout = typeSize.isAccessibilitySize
            ? AnyLayout(VStackLayout(spacing: Tokens.Space.s2)) : AnyLayout(HStackLayout(spacing: Tokens.Space.s2))
        return MbListCard {
            MbListRow(
                primary: item.groupLabel, secondary: "\(item.teacherName ?? l10n.t("schedule-no-teacher")) · \(clock(item))",
                showDivider: false, onTap: { open(route) }, trailing: { MbChevron() }
            )
            layout {
                MbButton(l10n.t("outstanding-open"), size: .wide) { open(route) }
                if item.reminded || model.remindedIds.contains(item.sessionId) {
                    MbStatusChip(kind: .neutral, label: l10n.t("outstanding-reminded"), showsIcon: false).frame(maxWidth: .infinity)
                } else if item.hasTeacher {
                    MbButton(l10n.t("home-remind"), variant: .secondary, size: .wide) { reviewing = item }
                        .accessibilityIdentifier("outstanding.remind")
                }
            }
            .padding([.horizontal, .bottom], Tokens.Space.s4)
        }
    }

    /// Who is reminded, about which class, and the sentence they receive, before anything is sent (028 FR-006).
    private func review(_ item: OutstandingRegister) -> some View {
        VStack(alignment: .leading, spacing: Tokens.Space.s3) {
            MbListCard {
                MbListRow(
                    primary: item.teacherName ?? "", secondary: "\(item.groupLabel) · \(dayName(item.sessionDate)) · \(clock(item))",
                    showDivider: false, leading: { MbIconTile(icon: "user") }, trailing: { EmptyView() }
                )
                Text(verbatim: l10n.t("inbox-att-register-reminder", item.groupLabel, dayName(item.sessionDate)))
                    .mbText(theme.type.body).foregroundStyle(theme.colors.fg)
                    .padding([.horizontal, .bottom], Tokens.Space.s4)
            }
            .environment(\.mbRowWraps, true)
            if let problem = model.problem { AbsenceProblemBanner(error: problem) { Task { await send(item) } } }
            MbButton(l10n.t("outstanding-remind-send"), size: .wide, loading: model.busyId == item.sessionId) {
                Task { await send(item) }
            }
            .accessibilityIdentifier("outstanding.send")
        }
        .padding(Tokens.Space.s4)
    }

    private func send(_ item: OutstandingRegister) async {
        await model.remind(item.sessionId)
        if model.remindedIds.contains(item.sessionId) { reviewing = nil }
    }
}

struct ReleaseQueueView: View {
    let setting: AbsencePageSetting
    let onOpenRegister: (String) -> Void
    @State private var model: ReleaseQueueModel

    @Environment(\.l10n) private var l10n
    @Environment(\.schoolDigits) private var digits

    init(service: any OfficeRegistersService, setting: AbsencePageSetting, onOpenRegister: @escaping (String) -> Void) {
        self.setting = setting
        self.onOpenRegister = onOpenRegister
        _model = State(initialValue: ReleaseQueueModel(service: service))
    }

    var body: some View {
        AbsenceScroll {
            if let problem = model.problem { AbsenceProblemBanner(error: problem) { Task { await model.load() } } }
            if model.released {
                MbBanner(kind: .success, text: l10n.t("release-done-toast")).padding(.horizontal, Tokens.Space.s4)
            }
            if !model.loaded {
                MbSkeleton().padding(.horizontal, Tokens.Space.s4)
            } else if model.items.isEmpty && model.problem == nil {
                MbEmptyState(text: l10n.t("release-queue-empty"), icon: "clipboard-check")
            } else {
                ForEach(model.items) { item in row(item, model) }
            }
        }
        .mbLoad(owner: model) { await model.load(); return model.problem == nil }
    }

    /// The date, then the absent, late and present counts as Android writes them.
    private func row(_ item: AwaitingRelease, _ model: ReleaseQueueModel) -> some View {
        let date = LocalDate(iso: item.sessionDate).map {
            formatFullDate($0, language: l10n.language.rawValue, monthNames: setting.monthNames, digits: digits)
        } ?? item.sessionDate
        let counts = isolate(digits.format("\(item.absent)/\(item.late)/\(item.present)"))
        return MbListRow(
            primary: item.groupLabel, secondary: "\(date) · \(counts)", trailingIsAction: true,
            onTap: { onOpenRegister(item.sessionId) }
        ) {
            MbButton(l10n.t("release-action"), loading: model.busyId == item.sessionId, enabled: model.busyId == nil) {
                Task { await model.release(item.sessionId) }
            }
        }
    }
}
