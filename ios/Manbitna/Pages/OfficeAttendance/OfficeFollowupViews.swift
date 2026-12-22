import SwiftUI

// AbsentPupils and CallGuardian (P40; 004 US6; 015 FR-028; 017 FR-021). Port of Android `followup/FollowupScreens.kt`
// `AbsentPupilsScreen` and `CallSheet`. A call is one contact attempt: logged at the school, then the phone's
// dialler opens on the `tel:` link, then, when the app is active again, the person says how it went.

struct AbsentPupilsView: View {
    /// Whether the role may call guardians (`contact_visibility`); without it a row opens the pupil's attendance.
    let canCall: Bool
    let open: (SchoolRoute) -> Void
    @State private var model: AbsentPupilsModel

    @Environment(\.l10n) private var l10n

    init(service: any OfficeFollowupService, canCall: Bool, open: @escaping (SchoolRoute) -> Void) {
        self.canCall = canCall
        self.open = open
        _model = State(initialValue: AbsentPupilsModel(service: service))
    }

    var body: some View {
        AbsenceScroll {
            if let problem = model.problem { AbsenceProblemBanner(error: problem) { Task { await model.load() } } }
            if !model.loaded {
                MbSkeleton().padding(.horizontal, Tokens.Space.s4)
            } else if model.items.isEmpty && model.problem == nil {
                MbEmptyState(text: l10n.t("contact-absent-empty"), icon: "users")
            } else {
                ForEach(model.items) { item in row(item) }
            }
        }
        .mbLoad(owner: model) { await model.load(); return model.problem == nil }
    }

    private func row(_ item: AbsentPupil) -> some View {
        MbListRow(
            primary: "\(item.studentName) · \(item.groupLabel)", secondary: status(item), trailingIsAction: false,
            onTap: {
                open(canCall
                    ? SchoolRoute(.CallGuardian, id: item.studentId, relatedId: item.markId)
                    : SchoolRoute(.PupilAttendance, id: item.studentId))
            },
            leading: { EmptyView() },
            trailing: { MbStatusChip(kind: OfficeWords.markKind(item.mark), label: OfficeWords.mark(item.mark, l10n)) }
        )
    }

    private func status(_ item: AbsentPupil) -> String {
        if let outcome = item.lastOutcome { return OfficeWords.outcome(outcome, l10n) }
        return l10n.t(item.attempts == 0 ? "contact-not-called" : "contact-called")
    }
}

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

    @Environment(\.l10n) private var l10n
    @Environment(\.schoolDigits) private var digits
    @Environment(\.mbTheme) private var theme
    @Environment(\.openURL) private var openURL
    @Environment(\.scenePhase) private var scenePhase

    init(service: any OfficeFollowupService, setting: AbsencePageSetting, studentId: String, markId: String?) {
        self.setting = setting
        _model = State(initialValue: FollowupCallModel(studentId: studentId, markId: markId, service: service))
    }

    var body: some View {
        AbsenceScroll {
            AbsenceHeading(text: l10n.t("contact-call-sheet-title"))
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
        ForEach(context.guardians) { guardian in
            MbListRow(
                primary: guardian.name, secondary: detail(guardian, context), trailingIsAction: true
            ) {
                if guardian.phoneDisplay != nil {
                    MbButton(
                        l10n.t("contact-call-action"), icon: "phone", loading: model.phase == .starting,
                        enabled: !model.busy
                    ) { call(guardian) }
                    .accessibilityLabel(l10n.t("call-action-aria", guardian.name))
                }
            }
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
        Task {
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
