import SwiftUI

// CallGuardian (P40; 004 US6; 015 FR-028; 017 FR-021). Port of Android `followup/FollowupScreens.kt`
// `CallSheet`. A call is one contact attempt: logged at the school, then the phone's
// dialler opens on the `tel:` link, then, when the app is active again, the person says how it went.

enum OfficeWords {
    static func mark(_ mark: String, _ l10n: L10n) -> String {
        switch mark {
        case "present": l10n.t("mark-present")
        case "absent": l10n.t("mark-absent")
        case "late": l10n.t("mark-late")
        case "excused": l10n.t("mark-excused")
        default: l10n.t("mark-unmarked")
        }
    }

    static func markKind(_ mark: String) -> MbStatusKind {
        switch mark {
        case "present": .present
        case "late": .late
        case "excused": .excused
        case "absent": .absent
        default: .unmarked
        }
    }

    static func outcome(_ outcome: String, _ l10n: L10n) -> String {
        let key = "contact-outcome-\(outcome)"
        let text = l10n.t(key)
        return text == key ? l10n.t("contact-called") : text
    }
}

// MARK: - CallGuardian

struct CallGuardianView: View {
    let setting: AbsencePageSetting
    @State private var model: FollowupCallModel
    /// The guardians the office may write to, by guardian id.
    @State private var writable: [String: String] = [:]
    @State private var startingGuardianId: String?

    @Environment(\.l10n) private var l10n
    @Environment(\.schoolDigits) private var digits
    @Environment(\.mbTheme) private var theme
    @Environment(\.openURL) private var openURL
    @Environment(\.scenePhase) private var scenePhase
    @Environment(\.writer) private var writer

    init(service: any OfficeFollowupService, setting: AbsencePageSetting, studentId: String, topic: CallTopic) {
        self.setting = setting
        _model = State(initialValue: FollowupCallModel(studentId: studentId, topic: topic, service: service))
    }

    var body: some View {
        AbsenceScroll {
            if let context = model.context {
                AbsenceLine(text: context.studentName, strong: true)
            }
            if let problem = model.problem {
                AbsenceProblemBanner(error: problem, retry: model.context == nil ? { Task { await model.load() } } : nil)
            }
            if model.dialerUnavailable {
                MbBanner(kind: .error, text: l10n.t("inbox-dialer-unavailable")).padding(.horizontal, Tokens.Space.s4)
            }
            if model.savedCount > 0 && model.phase == .idle && model.pending == nil {
                MbBanner(kind: .success, text: l10n.t("contact-saved-toast")).padding(.horizontal, Tokens.Space.s4)
            }
            if let context = model.context {
                guardians(context)
                if model.phase == .asking || model.phase == .saving { outcomeForm }
                attempts(context)
            } else if !model.loaded {
                MbSkeleton().padding(.horizontal, Tokens.Space.s4)
            } else if model.problem != nil {
                MbEmptyState(text: l10n.t("android-school-work-unavailable"), icon: "phone")
            }
        }
        // A call and its outcome in progress: no pull (028 FR-037).
        .mbLoad(owner: model, refreshable: false) { await model.load(); return model.problem == nil }
        .onChange(of: scenePhase) { _, phase in
            if phase == .active { model.becameActive() }
        }
    }

    @ViewBuilder private func guardians(_ context: CallContext) -> some View {
        if context.guardians.isEmpty {
            MbEmptyState(text: l10n.t("guardians-empty"), icon: "users")
        }
        // One block per guardian: who, then the call beside the message, then the divider.
        VStack(spacing: Tokens.Space.s3) {
            ForEach(context.guardians) { guardian in
                VStack(spacing: 0) {
                    MbListRow(primary: guardian.name, secondary: detail(guardian, context), showDivider: false)
                    if writable[guardian.guardianId] != nil || guardian.phoneDisplay != nil {
                        MbButtonRow {
                            if let writer, let person = writable[guardian.guardianId] {
                                MbButton(l10n.t("conversations-write"), variant: .tinted, icon: "message-circle", size: .wide) {
                                    writer.write(person, .guardian)
                                }
                            }
                            if guardian.phoneDisplay != nil {
                                MbButton(
                                    l10n.t("contact-call-action"), icon: "phone", size: .wide,
                                    loading: model.phase == .starting && startingGuardianId == guardian.guardianId,
                                    enabled: !model.busy
                                ) { call(guardian) }
                                .accessibilityLabel(l10n.t("call-action-aria", guardian.name))
                            }
                        }
                        .padding(.horizontal, Tokens.Space.s4).padding(.bottom, Tokens.Space.s3)
                    }
                    MbHairline(inset: Tokens.Space.s4)
                }
            }
        }
        .writable(context.guardians.map(\.guardianId), .guardian, into: $writable)
    }

    /// The calls made so far: the outcome, whom, who called and when (015 FR-027).
    @ViewBuilder private func attempts(_ context: CallContext) -> some View {
        MbSectionHeader(text: l10n.t("contact-attempts-title"))
        if context.attempts.isEmpty {
            Text(verbatim: l10n.t("contact-attempts-empty"))
                .mbText(theme.type.small).foregroundStyle(theme.colors.fg2)
                .padding(.horizontal, Tokens.Space.s4)
        }
        ForEach(context.attempts) { attempt in
            MbListRow(
                primary: attempt.outcome.map { OfficeWords.outcome($0, l10n) } ?? l10n.t("contact-called"),
                secondary: [
                    context.guardians.first { $0.guardianId == attempt.guardianId }?.name, attempt.startedBy,
                    AbsenceFormat.moment(attempt.startedAt, setting, language: l10n.language.rawValue, digits: digits),
                ].compactMap { $0 }.filter { !$0.isEmpty }.joined(separator: " · ")
            )
        }
    }

    /// Relationship, the number (left to right) and what is wrong with it, if anything.
    private func detail(_ guardian: CallGuardian, _ context: CallContext) -> String? {
        var parts = [String]()
        if let relationship = StudentSchemas.Relationship(rawValue: guardian.relationship) {
            parts.append(StudentLabels.relationship(relationship, sex: context.sex.flatMap(StudentSchemas.Sex.init(rawValue:)), l10n))
        }
        if let number = guardian.phoneDisplay { parts.append(isolate(number)) }
        if guardian.phoneDisplay == nil {
            parts.append(l10n.t("call-no-number"))
        } else if !guardian.numberVerified {
            parts.append(l10n.t("contact-unverified"))
        }
        return parts.isEmpty ? nil : parts.joined(separator: " · ")
    }

    private func call(_ guardian: CallGuardian) {
        startingGuardianId = guardian.guardianId
        Task {
            defer { startingGuardianId = nil }
            guard let url = await model.startCall(guardianId: guardian.guardianId) else { return }
            openURL(url) { accepted in
                if !accepted { Task { @MainActor in model.dialerFailed() } }
            }
        }
    }

    @ViewBuilder private var outcomeForm: some View {
        VStack(alignment: .leading, spacing: Tokens.Space.s3) {
            if let attempt = model.pending {
                let time = AbsenceFormat.moment(attempt.startedAt, setting, language: l10n.language.rawValue, digits: digits)
                MbBanner(kind: .info, text: l10n.t("contact-pending-outcome", time))
            }
            if let guardian = model.pendingGuardian {
                Text(verbatim: guardian.name).mbText(theme.type.bodyStrong).foregroundStyle(theme.colors.fg)
            }
            MbRadioGroup(
                legend: l10n.t("contact-outcome-label"),
                options: FollowupCallModel.outcomes.map { MbOption(id: $0, label: l10n.t("contact-outcome-\($0)")) },
                selectedId: model.outcome, enabled: model.phase == .asking
            ) { model.outcome = $0 }
            if model.outcome == nil { MbFieldMessage(text: l10n.t("contact-outcome-choose"), isError: false) }
            MbButton(
                l10n.t("contact-outcome-save"), size: .wide, loading: model.phase == .saving,
                enabled: model.outcome != nil && model.phase == .asking
            ) {
                Task { await model.saveOutcome() }
            }
        }
        .padding(.horizontal, Tokens.Space.s4)
    }
}
