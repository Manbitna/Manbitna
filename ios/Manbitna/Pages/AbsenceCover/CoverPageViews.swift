import SwiftUI

// Cover pages (feature 017 T068; parity P34; 004 US2; 015 FR-027). Port of Android `cover/CoverScreens.kt`.
// The choices open at the action, on the page of one session: assign a substitute, leave it uncovered with a
// note, or cancel it. Cancelling asks again and names the class and time.

// MARK: - Desk

/// Every session that needs a cover decision on a date; undecided ones first.
struct CoverDeskView: View {
    let kit: AbsenceKit
    let date: String?
    @State private var model: CoverDeskModel

    @Environment(\.l10n) private var l10n
    @Environment(\.schoolDigits) private var digits

    init(kit: AbsenceKit, date: String?) {
        self.kit = kit
        self.date = date
        _model = State(initialValue: CoverDeskModel(service: kit.cover))
    }

    var body: some View {
        AbsenceScroll {
            if let desk = model.date.flatMap(LocalDate.init(iso:)) {
                AbsenceLine(
                    text: formatFullDate(desk, language: l10n.language.rawValue, monthNames: kit.setting.monthNames, digits: digits),
                    muted: true
                )
            }
            if let problem = model.problem {
                AbsenceProblemBanner(error: problem) { Task { await model.load(date: date) } }
            }
            if !model.loaded {
                MbSkeleton().padding(.horizontal, Tokens.Space.s4)
            } else if model.items.isEmpty && model.problem == nil {
                MbEmptyState(text: l10n.t("cover-desk-empty"), icon: "user-plus")
            } else {
                ForEach(model.grouped(), id: \.state) { group in
                    MbSectionHeader(text: AbsenceWords.cover(group.state, l10n), count: digits.format(group.items.count))
                    VStack(spacing: 0) {
                        ForEach(group.items) { item in row(item) }
                    }
                }
            }
        }
        .mbLoad(id: date, owner: model) { await model.load(date: date); return model.problem == nil }
    }

    private func row(_ item: CoverDeskItem) -> some View {
        var secondary = AbsenceFormat.clock(item.startTime, item.endTime, digits: digits)
        if let substitute = item.decision?.substituteName, item.state == "assigned" { secondary += " · \(substitute)" }
        return MbListRow(
            primary: "\(item.groupLabel) · \(item.absentTeacher.name)", secondary: secondary, trailingIsAction: true,
            onTap: { open(item) }
        ) {
            VStack(alignment: .trailing, spacing: Tokens.Space.s1) {
                if item.isConfirmed {
                    MbButton(l10n.t("cover-action-decide"), variant: .tinted) { open(item) }
                }
                MbButton(l10n.t("cover-action-history"), variant: .quiet) {
                    kit.context.open(SchoolRoute(.CoverHistory, id: item.sessionId))
                }
            }
        }
    }

    private func open(_ item: CoverDeskItem) {
        kit.context.open(
            item.isConfirmed
                ? SchoolRoute(.CoverOptions, id: item.sessionId, relatedId: item.absenceId, date: item.sessionDate)
                : SchoolRoute(.CoverHistory, id: item.sessionId)
        )
    }
}

// MARK: - Options

/// The page of one confirmed absence's session: its row from the desk, then the options.
struct CoverOptionsPage: View {
    let kit: AbsenceKit
    let route: SchoolRoute

    var body: some View {
        AbsenceRouteLoad(load: { () async throws(APIError) -> CoverDeskItem in try await find() }) { item in
            CoverOptionsView(kit: kit, item: item)
        }
    }

    /// The desk row the route names; it is gone when the absence or the session changed since the desk was read.
    private func find() async throws(APIError) -> CoverDeskItem {
        let desk = try await kit.cover.desk(date: route.date)
        guard let item = desk.items.first(where: { $0.sessionId == route.id && $0.absenceId == route.relatedId && $0.isConfirmed })
        else { throw .problem(APIProblem(status: 404, code: "not_found", title: "", errors: nil)) }
        return item
    }
}

struct CoverOptionsView: View {
    let kit: AbsenceKit
    let item: CoverDeskItem
    @State private var model: CoverOptionsModel
    @State private var selectedId: String?
    @State private var overrideReason = ""
    @State private var changeReason = ""
    @State private var note = ""
    @State private var inviteEmail = ""
    @State private var allowAnnouncements = false
    @State private var cancelling = false
    @State private var cancelNote = ""
    /// 038 FR-009: the group request offered with the cancellation, to request handlers only.
    @State private var presence: PresenceCoverOption?

    @Environment(\.l10n) private var l10n
    @Environment(\.schoolDigits) private var digits
    @Environment(\.mbTheme) private var theme

    init(kit: AbsenceKit, item: CoverDeskItem) {
        self.kit = kit
        self.item = item
        let model = CoverOptionsModel(service: kit.cover)
        model.begin(with: item)
        _model = State(initialValue: model)
        if kit.isOffice {
            _presence = State(initialValue: PresenceCoverOption(
                service: LivePresenceService(api: kit.context.app.api, membershipId: kit.membershipId), sessionId: item.sessionId
            ))
        }
    }

    private var sessionText: String {
        AbsenceFormat.session(item, kit.setting, language: l10n.language.rawValue, digits: digits)
    }

    private var current: CoverDecisionRecord? { model.conflictDecision ?? item.decision }

    private var selected: CoverCandidate? {
        model.options.flatMap { ($0.free + $0.override).first { $0.staffId == selectedId } }
    }

    var body: some View {
        AbsenceScroll {
            AbsenceHeading(text: l10n.t("cover-options-title"))
            AbsenceLine(text: "\(item.groupLabel) · \(sessionText)", strong: true)
            AbsenceLine(text: item.absentTeacher.name, muted: true)
            if let current { AbsenceLine(text: l10n.t("cover-options-current", AbsenceWords.decision(current, l10n)), muted: true) }
            AbsenceLine(text: l10n.t("cover-options-intro"), muted: true)
            if model.conflictDetected {
                MbBanner(kind: .warning, text: conflictText).padding(.horizontal, Tokens.Space.s4)
            } else if let problem = model.problem {
                AbsenceProblemBanner(error: problem) { Task { await model.loadOptions(sessionId: item.sessionId) } }
            }
            if let options = model.options {
                if model.replacesDecision {
                    MbTextArea(label: l10n.t("cover-options-change-reason"), text: $changeReason, maxChars: 280, required: true)
                        .padding(.horizontal, Tokens.Space.s4)
                }
                assignSection(options)
                uncoveredSection
                cancelSection
            } else if model.problem == nil {
                MbSkeleton().padding(.horizontal, Tokens.Space.s4)
            }
        }
        // A decision in progress (reason typed): no pull (028 FR-037).
        .mbLoad(id: item.sessionId, owner: model, name: "options", refreshable: false) {
            await model.loadOptions(sessionId: item.sessionId)
            return model.problem == nil
        }
        .mbDialog(
            isPresented: $cancelling, title: l10n.t("cover-cancel-confirm-title"),
            message: "\(l10n.t("cover-cancel-confirm-what", item.groupLabel, dayText, clockText))\n\n\(l10n.t("cover-cancel-confirm-note"))",
            confirmLabel: l10n.t("cover-cancel-confirm-action"), cancelLabel: l10n.t("cover-cancel-keep"), destructive: true,
            reasonRequired: true, reason: $cancelNote, reasonLabel: l10n.t("field-reason-required"),
            onConfirm: { Task { await decideClosed(kind: "cancelled", note: cancelNote) } }
        )
    }

    private var conflictText: String {
        [l10n.t("problem-cover-conflict"), model.conflictDecision.map { AbsenceWords.decision($0, l10n) }]
            .compactMap { $0 }.joined(separator: "\n")
    }

    private var dayText: String {
        guard let day = LocalDate(iso: item.sessionDate) else { return item.sessionDate }
        return formatDayDate(day, language: l10n.language.rawValue, monthNames: kit.setting.monthNames, digits: digits)
    }

    private var clockText: String { AbsenceFormat.clock(item.startTime, item.endTime, digits: digits) }

    // MARK: Sections

    @ViewBuilder private func assignSection(_ options: CoverOptionsData) -> some View {
        MbSectionHeader(text: l10n.t("cover-section-assign"))
        AbsenceLine(text: l10n.t("cover-options-free"), strong: true)
        if options.free.isEmpty { AbsenceLine(text: l10n.t("cover-options-none-free"), muted: true) }
        candidates(options.free) { l10n.t("cover-options-no-account").nilIf(!$0.hasAccount) }
        if !options.override.isEmpty {
            AbsenceLine(text: l10n.t("cover-options-override"), strong: true)
            candidates(options.override) { c in
                (c.overrideFlags.map { AbsenceWords.flag($0, l10n) } + (c.hasAccount ? [] : [l10n.t("cover-options-no-account")]))
                    .joined(separator: " · ")
            }
        }
        if !options.blocked.isEmpty {
            AbsenceLine(text: l10n.t("cover-options-blocked"), strong: true)
            VStack(spacing: 0) {
                ForEach(options.blocked) { c in
                    MbListRow(
                        primary: c.name, secondary: c.blockedReasons.map { AbsenceWords.blocked($0, l10n) }.joined(separator: " · "),
                        enabled: false
                    )
                }
            }
        }
        VStack(alignment: .leading, spacing: Tokens.Space.s3) {
            if let selected, model.needsOverrideReason(selected) {
                MbTextArea(label: l10n.t("cover-options-override-reason"), text: $overrideReason, maxChars: 280, required: true)
            }
            if selected?.hasAccount == false {
                MbTextField(label: l10n.t("cover-options-invite-email"), text: $inviteEmail, kind: .ltr)
            }
            MbCheckbox(label: l10n.t("cover-options-allow-announcements"), isOn: $allowAnnouncements)
            MbButton(l10n.t("cover-action-assign"), loading: model.loading, enabled: selected != nil) { assign() }
        }
        .padding(.horizontal, Tokens.Space.s4)
    }

    private func candidates(_ list: [CoverCandidate], secondary: @escaping (CoverCandidate) -> String?) -> some View {
        VStack(spacing: 0) {
            ForEach(list) { c in
                MbListRow(
                    primary: c.name, secondary: secondary(c), selected: selectedId == c.staffId,
                    onTap: { selectedId = c.staffId }
                ) {
                    if selectedId == c.staffId { MbIconImage(name: "check", color: theme.colors.mainText) }
                }
            }
        }
    }

    @ViewBuilder private var uncoveredSection: some View {
        MbSectionHeader(text: l10n.t("cover-section-uncovered"))
        AbsenceLine(text: l10n.t("cover-section-uncovered-hint"), muted: true)
        VStack(alignment: .leading, spacing: Tokens.Space.s3) {
            MbTextArea(label: l10n.t("cover-options-uncovered-note"), text: $note, maxChars: 280, required: true)
            MbButton(
                l10n.t("cover-action-uncovered"), variant: .secondary, loading: model.loading, enabled: absenceReasonIsValid(note)
            ) { Task { await decideClosed(kind: "uncovered", note: note) } }
        }
        .padding(.horizontal, Tokens.Space.s4)
    }

    @ViewBuilder private var cancelSection: some View {
        MbSectionHeader(text: l10n.t("cover-section-cancel"))
        AbsenceLine(text: l10n.t("cover-section-cancel-hint"), muted: true)
        if let presence { PresenceCoverBlock(option: presence).padding(.horizontal, Tokens.Space.s4) }
        MbButton(l10n.t("cover-action-cancel"), variant: .danger, loading: model.loading) {
            cancelNote = ""
            cancelling = true
        }
        .padding(.horizontal, Tokens.Space.s4)
    }

    // MARK: Actions

    private func assign() {
        guard let selected else { return }
        Task {
            let done = await model.assign(
                sessionId: item.sessionId, absenceId: item.absenceId, candidate: selected, overrideReason: overrideReason,
                changeReason: changeReason, inviteEmail: inviteEmail, allowAnnouncements: allowAnnouncements
            )
            if done { kit.context.back() }
        }
    }

    private func decideClosed(kind: String, note: String) async {
        let done = await model.close(
            sessionId: item.sessionId, absenceId: item.absenceId, kind: kind, note: note,
            changeReason: absenceReasonIsValid(changeReason) ? changeReason : note, presence: presence?.request
        )
        if done { kit.context.back() }
    }
}

private extension String {
    func nilIf(_ condition: Bool) -> String? { condition ? nil : self }
}

// MARK: - History

/// The current decision and every earlier one for a session, newest first.
struct CoverHistoryView: View {
    let kit: AbsenceKit
    let sessionId: String
    @State private var model: CoverOptionsModel

    @Environment(\.l10n) private var l10n
    @Environment(\.schoolDigits) private var digits

    init(kit: AbsenceKit, sessionId: String) {
        self.kit = kit
        self.sessionId = sessionId
        _model = State(initialValue: CoverOptionsModel(service: kit.cover))
    }

    var body: some View {
        AbsenceScroll {
            AbsenceHeading(text: l10n.t("cover-history-title"))
            if let problem = model.problem {
                AbsenceProblemBanner(error: problem) { Task { await model.loadHistory(sessionId: sessionId) } }
            }
            if !model.loaded {
                MbSkeleton().padding(.horizontal, Tokens.Space.s4)
            } else if model.history.isEmpty && model.problem == nil {
                MbEmptyState(text: l10n.t("cover-history-empty"), icon: "clock")
            } else {
                VStack(spacing: 0) {
                    ForEach(model.history) { decision in
                        MbListRow(
                            primary: AbsenceWords.decision(decision, l10n),
                            secondary: [decision.decidedBy, decision.changeReason, decision.note, when(decision)]
                                .compactMap { $0 }.filter { !$0.isEmpty }.joined(separator: " · ")
                        )
                    }
                }
            }
        }
        .mbLoad(id: sessionId, owner: model, name: "history") { await model.loadHistory(sessionId: sessionId); return model.problem == nil }
    }

    private func when(_ decision: CoverDecisionRecord) -> String? {
        decision.decidedAt.map { AbsenceFormat.moment($0, kit.setting, language: l10n.language.rawValue, digits: digits) }
    }
}
