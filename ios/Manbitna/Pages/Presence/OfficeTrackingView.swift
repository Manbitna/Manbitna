import SwiftUI

/// The office's tracking of one pupil's request (FR-021, FR-024 to FR-026, FR-032; Android `OfficeTrackingScreen`):
/// each guardian's state (one line), a call through the 004 call sheet when the viewer holds the contact
/// permission, reminders, «سُلِّم», cancel with a reason, close a settled meeting, and the history.
struct OfficeTrackingView: View {
    @State var model: PresenceRequestModel
    let open: (SchoolRoute) -> Void
    var zone: String?

    @State private var handingOver = false
    @State private var cancelling = false
    @State private var cancelReason = ""
    @State private var calling: CallTarget?

    @WrittenDates private var dates
    @Environment(\.mbTheme) private var theme
    @Environment(\.l10n) private var l10n
    @Environment(\.schoolDigits) private var digits

    var body: some View {
        AbsenceScroll {
            // FR-065: the sender knows it left, whatever the read back does.
            if model.justSent && (model.detail?.isOpen ?? true) {
                MbBanner(kind: .success, text: l10n.t("presence-app-sent")).padding(.horizontal, Tokens.Space.s4)
                    .accessibilityIdentifier("presence.sent")
            }
            if let detail = model.detail {
                content(detail)
            } else if let failure = model.failure {
                AbsenceProblemBanner(error: failure) { Task { await model.load() } }
            } else {
                MbSkeleton().padding(.horizontal, Tokens.Space.s4)
            }
        }
        .mbLoad(owner: model) { await model.load(); return model.failure == nil }
        .mbBottomSheet(isPresented: $handingOver, title: l10n.t(PresenceText.handoverTitle)) {
            if let detail = model.detail {
                HandoverSheet(detail: detail) { input in
                    Task { if await model.handOver(input) { handingOver = false } }
                }
            }
        }
        .sheet(item: $calling) { target in
            if let detail = model.detail {
                PresenceCallSheet(service: model.service, requestId: detail.id, studentId: detail.studentId, guardian: target.row) {
                    calling = nil
                    Task { await model.load() }
                }
                .mbSheetRoot()
                .environment(\.mbTheme, theme).environment(\.l10n, l10n).environment(\.schoolDigits, digits)
                .presentationDetents([.medium, .large])
            }
        }
        .mbDialog(
            isPresented: $cancelling, title: l10n.t(PresenceText.cancelTitle), message: l10n.t(PresenceText.cancelMessage),
            confirmLabel: l10n.t(PresenceText.cancel), cancelLabel: l10n.t("action-cancel"), destructive: true,
            reasonRequired: true, reason: $cancelReason, reasonLabel: l10n.t("field-reason-required"),
            onConfirm: { Task { await model.cancel(reason: cancelReason) } }
        )
        .accessibilityIdentifier("presence.tracking")
    }

    @ViewBuilder private func content(_ d: PresenceWire.PresenceRequestDetail) -> some View {
        PresenceHeader(detail: d)
        if let failure = model.failure { MbBanner(kind: .error, text: failure.userMessage(l10n)).padding(.horizontal, Tokens.Space.s4) }
        if let done = model.done { MbBanner(kind: .success, text: l10n.t(done)).padding(.horizontal, Tokens.Space.s4) }
        if let told = model.reminder {
            MbBanner(kind: told.reminded == 0 ? .warning : .success, text: told.text(l10n, digits)).padding(.horizontal, Tokens.Space.s4)
        }
        PresenceFacts(detail: d)
        if let groupId = d.groupId {
            MbLink(l10n.t(PresenceText.groupTitle)) { open(SchoolRoute(.PresenceGroup, id: groupId)) }
                .padding(.horizontal, Tokens.Space.s4)
        }
        MbSectionHeader(text: l10n.t(PresenceText.trackingTitle))
        let rows = d.recipients ?? []
        if d.noGuardian == true { withoutGuardian(d) }
        VStack(spacing: 0) {
            ForEach(Array(rows.enumerated()), id: \.element.guardianId) { index, row in
                MbListRow(
                    primary: "\(row.name) (\(row.relationship))", secondary: row.stateLabel, showDivider: index < rows.count - 1,
                    trailingIsAction: true
                ) {
                    // FR-024: a call only with the contact permission; the number is revealed by the call sheet.
                    if d.isOpen && (d.canCall ?? false) {
                        MbIconButton(icon: "phone", label: l10n.t("call-action")) { calling = CallTarget(row: row) }
                    }
                }
                .accessibilityIdentifier("presence.recipient")
            }
        }
        if d.isOpen { actions(d) }
        history(d.history ?? [])
    }

    /// FR-065: nobody received it, so the office adds or verifies a guardian, and calls the family.
    @ViewBuilder private func withoutGuardian(_ d: PresenceWire.PresenceRequestDetail) -> some View {
        MbStatusChip(kind: .absent, label: l10n.t("presence-row-no-guardian")).padding(.horizontal, Tokens.Space.s4)
            .accessibilityIdentifier("presence.no-guardian")
        MbButtonRow {
            MbButton(l10n.t("presence-manage-guardians"), variant: .secondary, size: .wide) { open(Presence.familyTab(studentId: d.studentId)) }
            if d.isOpen && d.canCall == true {
                MbButton(l10n.t("presence-app-call"), variant: .secondary, icon: "phone", size: .wide) {
                    open(CallTopic.presenceRoute(studentId: d.studentId, requestId: d.id))
                }
            }
        }
        .padding(.horizontal, Tokens.Space.s4)
    }

    @ViewBuilder private func actions(_ d: PresenceWire.PresenceRequestDetail) -> some View {
        let cancel = MbDataAction(label: l10n.t(PresenceText.cancel), icon: "x", danger: true) {
            cancelReason = ""
            cancelling = true
        }
        MbButtonRow(more: [cancel]) {
            // FR-065: a reminder only while a guardian who received the request still has to answer.
            if (d.recipients ?? []).contains(where: { $0.answer == nil }) {
                MbButton(l10n.t(PresenceText.remind), variant: .secondary, size: .wide, loading: model.busy) { Task { await model.remind() } }
            }
            if d.isUrgent {
                MbButton(l10n.t(PresenceText.handover), size: .wide, loading: model.busy) { handingOver = true }
                    .accessibilityIdentifier("presence.handover")
            } else {
                MbButton(l10n.t(PresenceText.close), size: .wide, loading: model.busy) { Task { await model.close() } }
            }
        }
        .padding(.horizontal, Tokens.Space.s4)
    }

    @ViewBuilder private func history(_ events: [PresenceWire.HistoryEvent]) -> some View {
        if !events.isEmpty {
            MbSectionHeader(text: l10n.t(PresenceText.history))
            VStack(spacing: 0) {
                ForEach(Array(events.enumerated()), id: \.offset) { index, e in
                    MbListRow(
                        primary: e.label, secondary: "\(e.actor) · \(dates.moment(e.at))",
                        showDivider: index < events.count - 1
                    )
                }
            }
            .accessibilityIdentifier("presence.history")
        }
    }
}

struct CallTarget: Identifiable {
    let row: PresenceWire.GuardianRow
    var id: String { row.guardianId }
}

/// «سُلِّم» (FR-025): a recipient guardian, the person a guardian named, or someone the office names.
struct HandoverSheet: View {
    let detail: PresenceWire.PresenceRequestDetail
    let record: (PresenceWire.HandoverInput) -> Void

    @State private var kind = PresenceWire.HandoverInput.CollectorKindPayload.guardian
    @State private var guardianId: String?
    @State private var name = ""
    @State private var relationship = ""
    @Environment(\.l10n) private var l10n

    /// The answer that named someone else (FR-013), offered as the collector.
    private var named: PresenceWire.GuardianRow? { detail.recipients?.first { $0.answer?.kind == .someoneElse } }

    var input: PresenceWire.HandoverInput? {
        Self.input(kind: kind, guardianId: guardianId, named: named?.answer, name: name, relationship: relationship)
    }

    static func input(
        kind: PresenceWire.HandoverInput.CollectorKindPayload, guardianId: String?, named: PresenceWire.Answer?,
        name: String, relationship: String
    ) -> PresenceWire.HandoverInput? {
        let name = name.trimmingCharacters(in: .whitespacesAndNewlines)
        let relationship = relationship.trimmingCharacters(in: .whitespacesAndNewlines)
        switch kind {
        case .guardian:
            return guardianId.map { .init(collectorKind: .guardian, guardianId: $0) }
        case .namedPerson:
            guard let named, named.otherName != nil else { return nil }
            return .init(collectorKind: .namedPerson, collectorName: named.otherName, collectorRelationship: named.otherRelationship)
        case .other:
            guard !name.isEmpty, name.count <= 80, relationship.count <= 40 else { return nil }
            return .init(collectorKind: .other, collectorName: name, collectorRelationship: relationship.isEmpty ? nil : relationship)
        }
    }

    var body: some View {
        VStack(alignment: .leading, spacing: Tokens.Space.s3) {
            MbRadioGroup(
                legend: l10n.t(PresenceText.handoverTitle),
                options: (detail.recipients?.isEmpty == false ? [MbOption(id: "guardian", label: l10n.t(PresenceText.handoverGuardian))] : [])
                    + (named.map { [MbOption(id: "namedPerson", label: l10n.t(PresenceText.handoverNamed), detail: $0.answer?.label)] } ?? [])
                    + [MbOption(id: "other", label: l10n.t(PresenceText.handoverOther))],
                selectedId: kind.rawValue
            ) { kind = .init(rawValue: $0) ?? .guardian }
            switch kind {
            case .guardian:
                MbRadioGroup(
                    legend: l10n.t(PresenceText.handoverGuardian),
                    options: (detail.recipients ?? []).map { MbOption(id: $0.guardianId, label: "\($0.name) (\($0.relationship))") },
                    selectedId: guardianId
                ) { guardianId = $0 }
            case .namedPerson:
                EmptyView()
            case .other:
                MbTextField(label: l10n.t(PresenceText.collectorName), text: $name, required: true)
                MbTextField(label: l10n.t(PresenceText.collectorRelationship), text: $relationship)
            }
            MbButton(l10n.t(PresenceText.handoverConfirm), size: .wide, enabled: input != nil) {
                if let input { record(input) }
            }
            .accessibilityIdentifier("presence.handover.confirm")
        }
        .padding(Tokens.Space.s4)
        .onAppear {
            let recipients = detail.recipients ?? []
            // Nobody received it: only someone the office names.
            if recipients.isEmpty { kind = .other }
            if recipients.count == 1 { guardianId = recipients[0].guardianId }
        }
    }
}

/// One call from tracking (FR-024): the guardian's name and relationship before dialling, a 004 contact attempt
/// linked to the request, the phone's dialler, then the outcome once the person is back.
struct PresenceCallSheet: View {
    let guardian: PresenceWire.GuardianRow
    let onClose: () -> Void

    @State private var model: StudentCallModel
    @Environment(\.l10n) private var l10n
    @Environment(\.mbTheme) private var theme
    @Environment(\.openURL) private var openURL
    @Environment(\.scenePhase) private var scenePhase

    init(service: any PresenceService, requestId: String, studentId: String, guardian: PresenceWire.GuardianRow, onClose: @escaping () -> Void) {
        self.guardian = guardian
        self.onClose = onClose
        let guardianId = guardian.guardianId
        _model = State(initialValue: StudentCallModel(
            start: { clientId throws(StudentFailure) in
                do throws(APIError) {
                    return try await service.startCall(requestId: requestId, studentId: studentId, guardianId: guardianId, clientId: clientId)
                } catch { throw StudentFailure(api: error) }
            },
            record: { attemptId, outcome throws(StudentFailure) in
                do throws(APIError) {
                    try await service.recordCallOutcome(attemptId: attemptId, outcome: outcome)
                } catch { throw StudentFailure(api: error) }
            }
        ))
    }

    var body: some View {
        VStack(alignment: .leading, spacing: Tokens.Space.s3) {
            Text(verbatim: l10n.t("call-sheet-who", guardian.relationship, guardian.name))
                .mbText(theme.type.heading).foregroundStyle(theme.colors.fg)
            if let failure = model.failure { MbBanner(kind: .error, text: failure.api.userMessage(l10n)) }
            switch model.phase {
            case .ready, .starting, .dialing:
                MbButtonRow {
                    MbButton(l10n.t("call-sheet-close"), variant: .secondary, size: .wide, action: onClose)
                    MbButton(l10n.t("call-action"), icon: "phone", size: .wide, loading: model.phase == .starting, enabled: model.phase != .starting) {
                        Task { if let url = await model.startCall(fallbackNumber: "") { openURL(url) } }
                    }
                    .accessibilityLabel(l10n.t("call-action-aria", guardian.name))
                }
            case .asking, .saving:
                MbRadioGroup(
                    legend: l10n.t("contact-outcome-label"),
                    options: StudentCallModel.outcomes.map { MbOption(id: $0, label: l10n.t("contact-outcome-\($0)")) },
                    selectedId: model.outcome
                ) { model.outcome = $0 }
                MbButtonRow {
                    MbButton(l10n.t("call-sheet-close"), variant: .secondary, size: .wide, action: onClose)
                    MbButton(l10n.t("contact-outcome-save"), size: .wide, loading: model.phase == .saving, enabled: model.outcome != nil) {
                        Task { await model.saveOutcome() }
                    }
                }
            case .saved:
                MbBanner(kind: .success, text: l10n.t("contact-saved-toast"))
                MbButton(l10n.t("call-sheet-close"), variant: .secondary, size: .wide, action: onClose)
            }
        }
        .padding(Tokens.Space.s4)
        .frame(maxHeight: .infinity, alignment: .top)
        .background(theme.colors.raised)
        .onChange(of: scenePhase) { _, phase in if phase == .active { model.becameActive() } }
    }
}
