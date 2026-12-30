import SwiftUI

/// The guardian's request detail (FR-013 to FR-017, FR-020; Android `GuardianRequestScreen`): what the school asks,
/// why, where the child waits, the answer in two taps, the other guardians' answers, and a call to the school.
/// Opened from the push, the Home card or the child's page; never inside الرسائل.
struct GuardianRequestView: View {
    @State private var urgent = UrgentAnswer.coming
    @State var model: PresenceRequestModel
    let open: (SchoolRoute) -> Void
    /// The school's time zone, for a proposed time.
    var zone: String?

    @State private var eta: Int?
    @State private var someoneElse = false
    @State private var changing = false
    @State private var proposedDay: LocalDate?
    @State private var proposedTime = ""

    @Environment(\.mbTheme) private var theme
    @Environment(\.l10n) private var l10n
    @Environment(\.schoolDigits) private var digits
    @Environment(\.openURL) private var openURL

    var body: some View {
        AbsenceScroll {
            if let detail = model.detail {
                content(detail)
            } else if let failure = model.failure {
                AbsenceProblemBanner(error: failure) { Task { await model.load() } }
            } else {
                MbSkeleton().padding(.horizontal, Tokens.Space.s4)
            }
        }
        .mbLoad(owner: model) { await model.load(); return model.failure == nil }
        .mbBottomSheet(isPresented: $someoneElse, title: model.detail?.labels?.someoneElse) {
            SomeoneElseSheet { input in
                Task { if await model.answer(input) { someoneElse = false; changing = false } }
            }
        }
        .accessibilityIdentifier("presence.guardian")
    }

    @ViewBuilder private func content(_ d: PresenceWire.PresenceRequestDetail) -> some View {
        PresenceHeader(detail: d)
        if let failure = model.failure, model.detail != nil { MbBanner(kind: .error, text: failure.userMessage(l10n)).padding(.horizontal, Tokens.Space.s4) }
        if let done = model.done { MbBanner(kind: .success, text: l10n.t(done)).padding(.horizontal, Tokens.Space.s4) }
        PresenceFacts(detail: d)
        if let mine = d.myAnswer {
            AbsenceLine(text: l10n.t("presence-app-your-answer", mine.label), strong: true)
                .accessibilityIdentifier("presence.my-answer")
        }
        if d.answerable {
            if d.myAnswer == nil || changing {
                if d.isUrgent { urgentAnswers(d) } else { meetingAnswers(d) }
            } else {
                MbButton(l10n.t("presence-ios-change-answer"), variant: .secondary, size: .wide) { changing = true }
                    .padding(.horizontal, Tokens.Space.s4)
            }
        }
        if !d.isUrgent && d.isOpen {
            // 005 FR-013: the private reply of the item's notice, as for any notice.
            MbButton(l10n.t("presence-app-reply-privately"), variant: .quiet, size: .wide) { open(SchoolRoute(.ChildItem, id: d.id)) }
                .padding(.horizontal, Tokens.Space.s4)
        }
        coGuardians(d.coGuardians ?? [])
        if let phone = d.schoolPhone, let url = URL(string: "tel:\(phone)") {
            MbButton(l10n.t("presence-app-call-school"), variant: .secondary, icon: "phone", size: .wide) { openURL(url) }
                .padding(.horizontal, Tokens.Space.s4)
                .accessibilityIdentifier("presence.call-school")
        }
    }

    // MARK: Urgent (FR-013): coming with a time, someone else, call me.

    @ViewBuilder private func urgentAnswers(_ d: PresenceWire.PresenceRequestDetail) -> some View {
        VStack(alignment: .leading, spacing: Tokens.Space.s3) {
            MbRadioGroup(
                legend: l10n.t("presence-app-answer-legend"),
                options: [
                    MbOption(id: UrgentAnswer.coming.rawValue, label: d.labels?.coming ?? l10n.t("presence-app-quick-coming")),
                    MbOption(id: UrgentAnswer.someoneElse.rawValue, label: d.labels?.someoneElse ?? ""),
                    MbOption(id: UrgentAnswer.callMe.rawValue, label: d.labels?.callMe ?? l10n.t("presence-app-quick-call-me")),
                ],
                selectedId: urgent.rawValue
            ) { urgent = UrgentAnswer(rawValue: $0) ?? .coming }
            if urgent == .coming {
                MbSegmented(
                    options: Presence.etas.map { MbOption(id: String($0), label: l10n.t("presence-app-eta-\($0)")) },
                    selectedId: eta.map(String.init) ?? ""
                ) { eta = Int($0) }
                .accessibilityLabel(l10n.t("presence-app-eta"))
            }
            MbButton(l10n.t("presence-app-send-answer"), size: .wide, loading: model.busy, enabled: urgent != .coming || eta != nil) {
                switch urgent {
                case .coming:
                    guard let eta, let input = PresenceAnswers.coming(eta: eta) else { return }
                    Task { if await model.answer(input) { changing = false } }
                case .someoneElse: someoneElse = true
                case .callMe: Task { if await model.answer(PresenceAnswers.callMe) { changing = false } }
                }
            }
            .accessibilityIdentifier("presence.send")
        }
        .padding(.horizontal, Tokens.Space.s4)
    }

    // MARK: Non-urgent (FR-014): a proposed slot, or another time when allowed.

    @ViewBuilder private func meetingAnswers(_ d: PresenceWire.PresenceRequestDetail) -> some View {
        if !d.slots.isEmpty {
            MbSectionHeader(text: l10n.t("presence-app-slots"))
            VStack(spacing: 0) {
                ForEach(d.slots, id: \.id) { slot in
                    MbListRow(
                        primary: slot.label, selected: d.myAnswer?.slotId == slot.id,
                        onTap: { Task { if await model.answer(PresenceAnswers.slot(slot.id)) { changing = false } } }
                    ) {
                        if d.myAnswer?.slotId == slot.id { MbIconImage(name: "check", color: theme.colors.mainText) }
                    }
                }
            }
        }
        if d.slotPolicy == .slotsOrPropose || d.slotPolicy == .guardianProposes {
            MbSectionHeader(text: l10n.t("presence-app-propose"))
            VStack(alignment: .leading, spacing: Tokens.Space.s3) {
                MbDatePicker(label: l10n.t("presence-app-propose"), value: proposedDay) { proposedDay = $0 }
                MbTimePicker(label: l10n.t("presence-app-time"), time: $proposedTime)
                MbButton(l10n.t("presence-app-send-answer"), size: .wide, loading: model.busy, enabled: proposedAt != nil) {
                    guard let at = proposedAt else { return }
                    Task { if await model.answer(PresenceAnswers.propose(at)) { changing = false } }
                }
            }
            .padding(.horizontal, Tokens.Space.s4)
        }
    }

    private var proposedAt: Date? {
        proposedDay.flatMap { Presence.instant(day: $0, time: proposedTime, zone: zone) }
    }

    // MARK: Co-guardians (FR-016): name, answer and time, never a number.

    @ViewBuilder private func coGuardians(_ list: [PresenceWire.CoGuardian]) -> some View {
        if !list.isEmpty {
            MbSectionHeader(text: l10n.t("presence-app-co-guardians"))
            VStack(spacing: 0) {
                ForEach(Array(list.enumerated()), id: \.offset) { index, g in
                    MbListRow(
                        primary: "\(g.name) (\(g.relationship))", secondary: g.answer?.label ?? l10n.t("presence-app-no-answer-yet"),
                        showDivider: index < list.count - 1
                    )
                }
            }
            .accessibilityIdentifier("presence.co-guardians")
        }
    }
}

private enum UrgentAnswer: String { case coming, someoneElse, callMe }

/// «سيأتي شخص آخر» (FR-013, FR-035): who comes, their relationship and when; they will be asked for ID.
struct SomeoneElseSheet: View {
    let send: (PresenceWire.AnswerInput) -> Void

    @State private var name = ""
    @State private var relationship = ""
    @State private var eta: Int?
    @Environment(\.l10n) private var l10n
    @Environment(\.mbTheme) private var theme

    private var input: PresenceWire.AnswerInput? {
        eta.flatMap { PresenceAnswers.someoneElse(name: name, relationship: relationship, eta: $0) }
    }

    var body: some View {
        VStack(alignment: .leading, spacing: Tokens.Space.s3) {
            MbTextField(label: l10n.t("presence-app-other-name"), text: $name, required: true)
            MbTextField(label: l10n.t("presence-app-other-relationship"), text: $relationship, required: true)
            Text(verbatim: l10n.t("presence-app-eta")).mbText(theme.type.caption).foregroundStyle(theme.colors.fg)
            MbSegmented(
                options: Presence.etas.map { MbOption(id: String($0), label: l10n.t("presence-app-eta-\($0)")) },
                selectedId: eta.map(String.init) ?? ""
            ) { eta = Int($0) }
            MbBanner(kind: .info, text: l10n.t("presence-app-other-id"))
            MbButton(l10n.t("presence-app-send-answer"), size: .wide, enabled: input != nil) {
                if let input { send(input) }
            }
            .accessibilityIdentifier("presence.someone-else.send")
        }
        .padding(Tokens.Space.s4)
    }
}

/// The top of a request, the same for guardians and the office: title, urgency, pupil and state.
struct PresenceHeader: View {
    let detail: PresenceWire.PresenceRequestDetail
    @Environment(\.mbTheme) private var theme
    @Environment(\.l10n) private var l10n

    var body: some View {
        VStack(alignment: .leading, spacing: Tokens.Space.s2) {
            HStack(spacing: Tokens.Space.s2) {
                if detail.isUrgent { MbStatusChip(kind: .late, label: l10n.t("presence-app-urgent")) }
                MbStatusChip(kind: detail.isOpen ? .neutral : .present, label: detail.stateLabel, showsIcon: false)
            }
            Text(verbatim: detail.title).mbText(theme.type.heading).foregroundStyle(theme.colors.fg).accessibilityAddTraits(.isHeader)
            Text(verbatim: detail.studentName).mbText(theme.type.body).foregroundStyle(theme.colors.fg2)
        }
        .frame(maxWidth: .infinity, alignment: .leading)
        .padding(.horizontal, Tokens.Space.s4)
    }
}

/// Reason, waiting place, note, message, reply-by, and how it ended (hand-over or cancellation).
struct PresenceFacts: View {
    let detail: PresenceWire.PresenceRequestDetail
    @Environment(\.l10n) private var l10n
    @WrittenDates private var dates

    var body: some View {
        let rows = facts
        if !rows.isEmpty { MbDetails(rows: rows).padding(.horizontal, Tokens.Space.s4) }
        if let message = detail.message { AbsenceLine(text: message) }
    }

    private var facts: [MbDetailRow] {
        var rows: [MbDetailRow] = []
        func add(_ key: String, _ value: String?) {
            if let value, !value.isEmpty { rows.append(MbDetailRow(label: l10n.t(key), value: value)) }
        }
        add("presence-app-reason", detail.reasonLabel)
        add("presence-app-waiting-place", detail.waitingPlace)
        add("presence-app-note", detail.note)
        add("presence-app-subject", detail.subject)
        add("presence-app-reply-by-label", detail.replyBy.map(dates.day))
        add("presence-app-handover", detail.handover?.collector)
        add("presence-app-cancel", detail.cancelReason)
        return rows
    }
}
