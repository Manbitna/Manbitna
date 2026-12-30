import SwiftUI

// Cover pages (feature 017 T068; parity P34; 004 US2; 015 FR-027). Port of Android `cover/CoverScreens.kt`.
// The choices open at the action, on the page of one session: assign a substitute, leave it uncovered with a
// note, or cancel it, which is 038's own confirmation.

// MARK: - Options

/// The page of one absent teacher's session: its row from the desk, then the options.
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
        guard let item = desk.items.first(where: { $0.sessionId == route.id && $0.absenceId == route.relatedId })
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

    @Environment(\.l10n) private var l10n
    @Environment(\.schoolDigits) private var digits

    init(kit: AbsenceKit, item: CoverDeskItem) {
        self.kit = kit
        self.item = item
        let model = CoverOptionsModel(service: kit.cover)
        model.begin(with: item)
        _model = State(initialValue: model)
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
            AbsenceLine(text: "\(item.groupLabel) · \(sessionText)", strong: true)
            AbsenceLine(text: item.absentTeacher.name, muted: true)
            if let current { AbsenceLine(text: l10n.t("cover-options-current", AbsenceWords.decision(current, l10n)), muted: true) }
            AbsenceLine(text: l10n.t("cover-options-intro"), muted: true)
            if model.conflictDetected {
                MbBanner(kind: .warning, text: conflictText).padding(.horizontal, Tokens.Space.s4)
            } else if let problem = model.problem {
                AbsenceProblemBanner(error: problem) { Task { await model.loadOptions(sessionId: item.sessionId) } }
            }
            if current?.kind == "assigned", kit.isOffice {
                // A substitute is announced to the families only by hand (FR-010).
                MbButton(l10n.t("cover-notify-families"), variant: .secondary, size: .wide) {
                    kit.context.open(CoverQueueItem.familiesRoute(group: item.groupId))
                }
                .padding(.horizontal, Tokens.Space.s4)
            }
            if let options = model.options {
                if options.absenceStatus == "reported" {
                    unconfirmed
                } else {
                    if model.needsReason {
                        MbTextArea(
                            label: l10n.t(model.replacesDecision ? "cover-options-change-reason" : "cover-options-late-reason"),
                            text: $changeReason, maxChars: 280, required: true
                        )
                        .padding(.horizontal, Tokens.Space.s4)
                    }
                    assignSection(options)
                    uncoveredSection
                    if options.canCancel { cancelSection }
                }
            } else if model.problem == nil {
                MbSkeleton().padding(.horizontal, Tokens.Space.s4)
            }
        }
        // A decision in progress (reason typed): no pull (028 FR-037).
        .mbLoad(id: item.sessionId, owner: model, name: "options", refreshable: false) {
            await model.loadOptions(sessionId: item.sessionId)
            return model.problem == nil
        }
    }

    /// No decision before somebody confirmed the absence (FR-042).
    private var unconfirmed: some View {
        VStack(alignment: .leading, spacing: Tokens.Space.s3) {
            MbBanner(kind: .warning, text: l10n.t("cover-options-unconfirmed"))
            MbButton(l10n.t("absence-action-confirm"), size: .wide, loading: model.loading) {
                Task { await model.confirmAbsence(item.absenceId, sessionId: item.sessionId, with: kit.absences) }
            }
        }
        .padding(.horizontal, Tokens.Space.s4)
    }

    private var conflictText: String {
        [l10n.t("problem-cover-conflict"), model.conflictDecision.map { AbsenceWords.decision($0, l10n) }]
            .compactMap { $0 }.joined(separator: "\n")
    }

    // MARK: Sections

    @ViewBuilder private func assignSection(_ options: CoverOptionsData) -> some View {
        MbSectionHeader(text: l10n.t("cover-section-assign"))
        if options.free.isEmpty { AbsenceLine(text: l10n.t("cover-options-none-free"), muted: true) }
        VStack(alignment: .leading, spacing: Tokens.Space.s3) {
            MbSelect(
                label: l10n.t("changes-field-teacher"), options: substitutes(options), selectedId: selected?.staffId,
                placeholder: l10n.t("extra-choose-teacher")
            ) { selectedId = $0 }
            if let selected, model.needsOverrideReason(selected) {
                MbTextArea(label: l10n.t("cover-options-override-reason"), text: $overrideReason, maxChars: 280, required: true)
            }
            if selected?.hasAccount == false {
                MbTextField(label: l10n.t("cover-options-invite-email"), text: $inviteEmail, kind: .ltr)
            }
            MbCheckbox(label: l10n.t("cover-options-allow-announcements"), isOn: $allowAnnouncements)
            MbButton(l10n.t("cover-action-assign"), size: .wide, loading: model.loading, enabled: selected != nil) { assign() }
        }
        .padding(.horizontal, Tokens.Space.s4)
    }

    /// Teachers first, those who need a reason with why, then the other employees; whoever is blocked last, greyed (FR-006).
    private func substitutes(_ options: CoverOptionsData) -> [MbOption] {
        func rows(_ list: [CoverCandidate]) -> [MbOption] {
            list.map { c in
                let why = c.overrideFlags.map { AbsenceWords.flag($0, l10n) } + c.blockedReasons.map { AbsenceWords.blocked($0, l10n) }
                    + (c.hasAccount ? [] : [l10n.t("cover-options-no-account")])
                return MbOption(id: c.staffId, label: c.name, detail: why.isEmpty ? nil : why.joined(separator: " · "), enabled: c.blockedReasons.isEmpty)
            }
        }
        let all = options.free + options.override
        return rows(all.filter(\.teaching))
            .grouped(l10n.t("staff-other-employees"), rows(all.filter { !$0.teaching }))
            .grouped(l10n.t("cover-options-blocked"), rows(options.blocked))
    }

    @ViewBuilder private var uncoveredSection: some View {
        MbSectionHeader(text: l10n.t("cover-section-uncovered"))
        AbsenceLine(text: l10n.t("cover-section-uncovered-hint"), muted: true)
        VStack(alignment: .leading, spacing: Tokens.Space.s3) {
            MbTextArea(label: l10n.t("cover-options-uncovered-note"), text: $note, maxChars: 280, required: true)
            MbButton(
                l10n.t("cover-action-uncovered"), variant: .secondary, size: .wide, loading: model.loading, enabled: absenceReasonIsValid(note)
            ) {
                Task {
                    let done = await model.leaveUncovered(sessionId: item.sessionId, absenceId: item.absenceId, note: note, changeReason: changeReason)
                    if done { kit.context.back() }
                }
            }
        }
        .padding(.horizontal, Tokens.Space.s4)
    }

    @ViewBuilder private var cancelSection: some View {
        MbSectionHeader(text: l10n.t("cover-section-cancel"))
        AbsenceLine(text: l10n.t("cover-section-cancel-hint"), muted: true)
        MbButton(l10n.t("cover-action-cancel"), variant: .danger, size: .wide) {
            // Its confirmation takes this page's place, so back leads to where the decision started (038 FR-048).
            kit.context.back()
            kit.context.open(SchoolRoute(.SessionCancellation, id: item.sessionId))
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
}

// MARK: - History

/// The current decision and every earlier one for a session, newest first.
struct CoverHistoryView: View {
    let kit: AbsenceKit
    let sessionId: String
    @Environment(\.l10n) private var l10n

    var body: some View {
        RowsView(
            source: kit.queue, path: "sessions/\(sessionId)/cover", printPath: "/sessions/\(sessionId)/cover/print",
            title: l10n.t("cover-history-title"), emptyText: l10n.t("cover-history-empty")
        )
    }
}
