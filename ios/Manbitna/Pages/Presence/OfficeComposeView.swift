import SwiftUI

/// The office's compose screen from a pupil's record (FR-001 to FR-008, FR-027, FR-030; Android
/// `OfficeComposeScreen`). Urgent: one of three reasons, an optional note without health details, the guardians
/// who receive attendance updates already ticked, the escalation delay and the lock-screen line. Meeting: subject,
/// message, up to five times or "the guardian proposes", and a reply-by day.
struct OfficeComposeView: View {
    @State var model: PresenceComposeModel
    /// Opens the tracking of a request: the one just sent (true), or the urgent one already open.
    let showRequest: (String, Bool) -> Void
    /// 002 FR-030: the guardian's record, where the office verifies and calls.
    var openGuardian: (String) -> Void = { _ in }

    @State private var confirmingNobody = false
    @Environment(\.mbTheme) private var theme
    @Environment(\.l10n) private var l10n
    @Environment(\.schoolDigits) private var digits

    var body: some View {
        AbsenceScroll {
            if let name = model.preview?.studentName { AbsenceLine(text: name, muted: true) }
            MbSegmented(
                options: [
                    MbOption(id: PresenceWire.Urgency.urgent.rawValue, label: l10n.t("presence-app-urgent")),
                    MbOption(id: PresenceWire.Urgency.nonUrgent.rawValue, label: l10n.t("presence-app-non-urgent")),
                ],
                selectedId: model.draft.urgency.rawValue
            ) { id in
                guard let urgency = PresenceWire.Urgency(rawValue: id), urgency != model.draft.urgency else { return }
                model.draft.urgency = urgency
                Task { await model.loadRecipients() }
            }
            .padding(.horizontal, Tokens.Space.s4)
            if let failure = model.failure { MbBanner(kind: .error, text: failure.userMessage(l10n)).padding(.horizontal, Tokens.Space.s4) }
            if model.draft.urgency == .urgent, let open = model.preview?.openUrgentRequestId {
                MbBanner(
                    kind: .warning, text: l10n.t("presence-app-open-urgent"), actionLabel: l10n.t("presence-app-open-existing"),
                    onAction: { showRequest(open, false) }
                )
                .padding(.horizontal, Tokens.Space.s4)
            } else {
                if model.draft.urgency == .urgent { urgentFields } else { meetingFields }
                recipients
                footer
            }
        }
        // A request being written: no pull (028 FR-037).
        .mbLoad(owner: model, name: "recipients", refreshable: false) { await model.loadRecipients() }
        .onChange(of: model.sent?.id) { _, id in if let id { showRequest(id, true) } }
        .mbDialog(
            isPresented: $confirmingNobody, title: l10n.t("presence-app-send"), message: l10n.t("presence-app-no-reachable"),
            confirmLabel: l10n.t("presence-app-confirm-send"), cancelLabel: l10n.t("action-cancel"),
            onConfirm: { Task { await model.send(confirmNoRecipient: true) } }
        )
        .accessibilityIdentifier("presence.compose")
    }

    // MARK: Urgent (FR-002, FR-003)

    @ViewBuilder private var urgentFields: some View {
        VStack(alignment: .leading, spacing: Tokens.Space.s3) {
            MbRadioGroup(
                legend: l10n.t("presence-app-reason"),
                options: PresenceDraft.reasons.map { MbOption(id: $0.rawValue, label: l10n.t(Self.reasonKey($0))) },
                selectedId: model.draft.reason?.rawValue
            ) { model.draft.reason = PresenceWire.Reason(rawValue: $0) }
            MbTextArea(
                label: l10n.t("presence-app-note"), text: $model.draft.note, maxChars: 280, help: l10n.t("presence-app-note-hint")
            )
        }
        .padding(.horizontal, Tokens.Space.s4)
    }

    static func reasonKey(_ reason: PresenceWire.Reason) -> String {
        switch reason {
        case .teacherAbsent: "presence-reason-teacher-absent"
        case .medicalEmergency: "presence-reason-medical-emergency"
        case .programmeFinished: "presence-reason-programme-finished"
        case .urgentReasonRemoved: "presence-reason-removed"
        }
    }

    // MARK: Meeting (FR-004)

    @ViewBuilder private var meetingFields: some View {
        VStack(alignment: .leading, spacing: Tokens.Space.s3) {
            MbTextField(label: l10n.t("presence-app-subject"), text: $model.draft.subject, required: true)
            MbTextArea(label: l10n.t("presence-app-message"), text: $model.draft.message, maxChars: 2000, required: true)
            MbRadioGroup(
                legend: l10n.t("presence-ios-slot-policy"),
                options: [
                    MbOption(id: PresenceWire.SlotPolicy.slots.rawValue, label: l10n.t("presence-app-policy-slots")),
                    MbOption(id: PresenceWire.SlotPolicy.slotsOrPropose.rawValue, label: l10n.t("presence-app-policy-slots-or-propose")),
                    MbOption(id: PresenceWire.SlotPolicy.guardianProposes.rawValue, label: l10n.t("presence-app-policy-guardian-proposes")),
                ],
                selectedId: model.draft.slotPolicy.rawValue
            ) { model.draft.slotPolicy = PresenceWire.SlotPolicy(rawValue: $0) ?? .slots }
            if model.draft.slotPolicy != .guardianProposes {
                ForEach($model.draft.slots) { $slot in
                    VStack(alignment: .leading, spacing: Tokens.Space.s2) {
                        MbDatePicker(label: l10n.t("presence-app-slots"), value: slot.day) { slot.day = $0 }
                        MbTimePicker(label: l10n.t("presence-app-time"), time: $slot.time)
                        MbTextField(
                            label: l10n.t("presence-ios-slot-duration"),
                            text: Binding(get: { String(slot.durationMin) }, set: { slot.durationMin = Int($0) ?? 0 }), kind: .number
                        )
                        MbButton(l10n.t("presence-app-remove-slot"), variant: .quiet) {
                            model.draft.slots.removeAll { $0.id == slot.id }
                        }
                    }
                    .padding(Tokens.Space.s3)
                    .mbCard()
                }
                if model.draft.canAddSlot {
                    MbButton(l10n.t("presence-app-add-slot"), variant: .secondary, icon: "plus") { model.draft.slots.append(.init()) }
                }
            }
            MbDatePicker(label: l10n.t("presence-app-reply-by-label"), value: model.draft.replyBy) { model.draft.replyBy = $0 }
        }
        .padding(.horizontal, Tokens.Space.s4)
    }

    // MARK: Recipients (FR-006, FR-007)

    @ViewBuilder private var recipients: some View {
        MbSectionHeader(text: l10n.t("presence-app-recipients"))
        if let guardians = model.preview?.guardians {
            VStack(alignment: .leading, spacing: Tokens.Space.s2) {
                ForEach(guardians, id: \.guardianId) { g in
                    VStack(alignment: .leading, spacing: 2) {
                        MbCheckbox(
                            label: "\(g.name) (\(g.relationship))",
                            isOn: Binding(
                                get: { model.draft.selected.contains(g.guardianId) },
                                set: { on in
                                    if on { model.draft.selected.insert(g.guardianId) } else { model.draft.selected.remove(g.guardianId) }
                                }
                            )
                        )
                        Text(verbatim: Self.flags(g, l10n: l10n)).mbText(theme.type.small).foregroundStyle(theme.colors.fg2)
                    }
                    .accessibilityElement(children: .contain)
                    .accessibilityIdentifier("presence.recipient")
                }
            }
            .padding(.horizontal, Tokens.Space.s4)
            unverified
        } else if model.failure == nil {
            MbSkeleton().padding(.horizontal, Tokens.Space.s4)
        }
    }

    /// 002 FR-030: linked guardians whose relationship nobody checked are named, never asked; their record is where the
    /// office verifies and calls.
    @ViewBuilder private var unverified: some View {
        let linked = model.preview?.unverifiedGuardians ?? []
        VStack(alignment: .leading, spacing: Tokens.Space.s2) {
            if linked.isEmpty && model.preview?.guardians.isEmpty == true {
                MbFieldMessage(text: l10n.t("guardians-empty"))
            }
            if !linked.isEmpty {
                MbFieldMessage(text: l10n.t("presence-guardians-unverified", model.preview?.studentName ?? ""))
                ForEach(linked, id: \.guardianId) { g in
                    MbListRow(
                        primary: g.name, secondary: l10n.t("link-unverified"), trailingIsAction: true, onTap: { openGuardian(g.guardianId) },
                        trailing: { MbButton(l10n.t("guardians-verify-now"), variant: .tinted) { openGuardian(g.guardianId) } }
                    )
                }
            }
        }
        .padding(.horizontal, Tokens.Space.s4)
    }

    /// The 002 flags beside a guardian: attendance updates, verified number, app.
    static func flags(_ g: PresenceWire.RecipientPreview, l10n: L10n) -> String {
        [
            g.receivesAttendance ? l10n.t("presence-app-flag-attendance") : nil,
            l10n.t(g.numberVerified ? "presence-app-flag-verified" : "presence-ios-flag-unverified"),
            l10n.t(g.appActive ? "presence-app-flag-app" : "presence-app-flag-no-app"),
        ]
        .compactMap { $0 }.joined(separator: " · ")
    }

    // MARK: Footer: escalation line, lock-screen line, send.

    @ViewBuilder private var footer: some View {
        VStack(alignment: .leading, spacing: Tokens.Space.s3) {
            if model.draft.urgency == .urgent, let minutes = model.preview?.escalationMinutes {
                Text(verbatim: digits.format(l10n.t("presence-app-escalation-line", String(minutes))))
                    .mbText(theme.type.small).foregroundStyle(theme.colors.fg2)
            }
            if let push = model.preview?.pushPreview {
                MbDetails(rows: [MbDetailRow(label: l10n.t("presence-app-lock-preview"), value: push)])
            }
            if model.preview != nil && model.reachesNobody {
                MbBanner(kind: .warning, text: l10n.t("presence-app-no-reachable"))
            }
            MbButton(
                l10n.t("presence-app-send"), variant: model.draft.urgency == .urgent ? .dangerFill : .primary, size: .wide,
                loading: model.sending, enabled: model.draft.isComplete && model.preview != nil
            ) {
                if model.reachesNobody { confirmingNobody = true } else { Task { await model.send(confirmNoRecipient: false) } }
            }
            .accessibilityIdentifier("presence.send")
        }
        .padding(.horizontal, Tokens.Space.s4)
    }
}
