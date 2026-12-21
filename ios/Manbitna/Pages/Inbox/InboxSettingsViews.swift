import Inbox005
import SwiftUI

// Inbox settings (who answers enquiries, who may ask) and the person's alert preferences.
// Ported from `inbox/InboxSettingsScreen.kt` and `NotificationPreferencesScreen.kt`.

/// The age ranges of students who may ask the office a question, as typed: `10-12, 13-17`.
enum InboxAges {
    /// The ranges typed, sorted; empty for a blank text. Nil when a range is malformed or two ranges
    /// overlap (Android `parseStudentAges`). Digits of any script are read.
    static func parse(_ input: String) -> [InboxSchemas.AgeBand]? {
        if input.trimmingCharacters(in: .whitespacesAndNewlines).isEmpty { return [] }
        let separators: Set<Character> = [",", "،"]
        var bands: [InboxSchemas.AgeBand] = []
        for range in inboxNormaliseDigits(input).split(omittingEmptySubsequences: false, whereSeparator: { separators.contains($0) }) {
            let parts = range.split(separator: "-", omittingEmptySubsequences: false)
            guard parts.count == 2,
                  let first = Int(parts[0].trimmingCharacters(in: .whitespacesAndNewlines)),
                  let last = Int(parts[1].trimmingCharacters(in: .whitespacesAndNewlines)),
                  first >= 0, last >= first, last < Int.max
            else { return nil }
            bands.append(InboxSchemas.AgeBand(minimumYears: first, maximumYears: last))
        }
        bands.sort { $0.minimumYears < $1.minimumYears }
        let overlapping = zip(bands, bands.dropFirst()).contains { $0.maximumYears >= $1.minimumYears }
        return overlapping ? nil : bands
    }

    static func text(_ bands: [InboxSchemas.AgeBand]) -> String {
        bands.map { "\($0.minimumYears)-\($0.maximumYears)" }.joined(separator: ", ")
    }
}

// MARK: Settings

struct InboxSettingsView: View {
    let env: InboxEnv
    let onBack: () -> Void

    @Environment(\.l10n) private var l10n

    var body: some View {
        InboxPage(title: l10n.t("inbox-settings"), onBack: onBack) {
            InboxLoad(env: env, fetch: { try await env.service.settings() }) { settings, _ in
                InboxSettingsForm(env: env, initial: settings)
            }
        }
    }
}

private struct InboxSettingsForm: View {
    let env: InboxEnv
    let initial: InboxSchemas.Settings

    @State private var actions: InboxActions
    @State private var duties: [String?]
    @State private var selectedDuty: Int?
    @State private var ages: String
    @State private var corrections: Bool
    @State private var saved = false
    @Environment(\.l10n) private var l10n

    private static let dutyKeys = ["inbox-office-primary", "inbox-office-backup", "inbox-urgent-primary", "inbox-urgent-backup"]

    init(env: InboxEnv, initial: InboxSchemas.Settings) {
        self.env = env
        self.initial = initial
        _actions = State(initialValue: InboxActions(onFailure: env.onFailure))
        _duties = State(initialValue: [initial.officePrimary, initial.officeBackup, initial.urgentPrimary, initial.urgentBackup])
        _ages = State(initialValue: InboxAges.text(initial.studentQuestionAges))
        _corrections = State(initialValue: initial.senderCorrections)
    }

    var body: some View {
        let ranges = InboxAges.parse(ages)
        VStack(alignment: .leading, spacing: Tokens.Space.s3) {
            InboxFeedback(actions: actions)
            VStack(spacing: 0) {
                ForEach(Array(Self.dutyKeys.enumerated()), id: \.offset) { index, key in
                    InboxChoice(label: l10n.t(key), selected: selectedDuty == index) { selectedDuty = index }
                }
            }
            if let duty = selectedDuty { dutyChoices(duty) }
            MbTextField(
                label: l10n.t("inbox-student-ages"), text: Binding(get: { ages }, set: { ages = $0; saved = false }),
                kind: .ltr, help: l10n.t("inbox-student-ages-hint"), enabled: !actions.busy
            )
            MbCheckbox(
                label: l10n.t("inbox-author-corrections"),
                isOn: Binding(get: { corrections }, set: { corrections = $0; saved = false }), enabled: !actions.busy
            )
            if ranges == nil { InboxText(text: l10n.t("problem-validation-failed")) }
            if saved { InboxText(text: l10n.t("inbox-settings-saved")) }
            InboxButton(l10n.t("action-save"), enabled: ranges != nil && !actions.busy) {
                guard let ranges else { return }
                let input = InboxSchemas.Settings(
                    officePrimary: duties[0], officeBackup: duties[1], urgentPrimary: duties[2], urgentBackup: duties[3],
                    studentQuestionAges: ranges, senderCorrections: corrections
                )
                actions.write { [env] key in
                    _ = try await env.service.setSettings(input, key: key)
                    saved = true
                }
            }
        }
    }

    @ViewBuilder private func dutyChoices(_ duty: Int) -> some View {
        InboxHeading(text: l10n.t(Self.dutyKeys[duty]))
        InboxChoice(label: l10n.t("inbox-default-assignment"), selected: duties[duty] == nil, enabled: !actions.busy) {
            duties[duty] = nil
            saved = false
        }
        InboxOptionsView(env: env, kind: .staff) { page in
            ForEach(page.staff.filter { $0.role == .director || $0.role == .administrator }, id: \.membershipId) { member in
                InboxChoice(label: member.label, selected: duties[duty] == member.membershipId, enabled: !actions.busy) {
                    duties[duty] = member.membershipId
                    saved = false
                }
            }
        }
    }
}

// MARK: Alert preferences

/// Email fallback and push alerts for this role (005, 017 FR-016, FR-019). Turning push on is where the
/// system permission is asked for; after a refusal the phone's own settings are the only way back, so the
/// screen says alerts are unavailable and offers them, while the inbox itself stays fully usable.
struct NotificationPreferencesView: View {
    let env: InboxEnv
    let onBack: () -> Void

    @State private var actions: InboxActions
    @State private var preferences: InboxSchemas.NotificationPreferences?
    @State private var pushUnavailable = false
    @State private var optionalAlerts: OptionalAlertsModel
    @Environment(\.scenePhase) private var scenePhase
    @Environment(\.l10n) private var l10n

    init(env: InboxEnv, onBack: @escaping () -> Void) {
        self.env = env
        self.onBack = onBack
        _actions = State(initialValue: InboxActions(onFailure: env.onFailure))
        _optionalAlerts = State(initialValue: OptionalAlertsModel(service: env.categories))
    }

    private static let isDemo: Bool = {
        #if DEMO
        true
        #else
        false
        #endif
    }()

    var body: some View {
        InboxPage(title: l10n.t("inbox-alert-preferences"), onBack: onBack) {
            InboxFeedback(actions: actions, fallback: preferences == nil ? { Task { await load() } } : nil)
            if let preferences { content(preferences) }
        }
        .task {
            await env.push?.refreshPermissionState()
            await load()
        }
        .onChange(of: scenePhase) { _, phase in
            if phase == .active { Task { await env.push?.refreshPermissionState() } }
        }
    }

    private func load() async {
        await actions.perform { [env] in
            preferences = try await env.service.preferences()
            try await optionalAlerts.load()
        }
    }

    @ViewBuilder private func content(_ preferences: InboxSchemas.NotificationPreferences) -> some View {
        InboxButton(
            l10n.t(preferences.emailEnabled ? "inbox-email-disable" : "inbox-email-enable"), enabled: !actions.busy
        ) {
            actions.write { [env] key in
                try await env.service.setEmail(enabled: !preferences.emailEnabled, key: key)
                self.preferences = try await env.service.preferences()
            }
        }
        ForEach(optionalAlerts.categories ?? []) { category in
            if let key = categoryLabel(category.id) {
                Toggle(isOn: Binding(
                    get: { category.mandatory || category.enabled },
                    set: { enabled in
                        guard !category.mandatory else { return }
                        actions.write { key in
                            try await optionalAlerts.set(category: category.id, enabled: enabled, key: key)
                        }
                    }
                )) { Text(verbatim: l10n.t(key)) }
                .disabled(category.mandatory || actions.busy)
                .accessibilityHint(category.mandatory ? Text(verbatim: l10n.t("notification-category-required")) : Text(""))
            }
        }
        if preferences.demo != Self.isDemo {
            InboxText(text: l10n.t("inbox-push-unavailable"))
        } else if let push = env.push {
            let enrolled = preferences.pushRegistered && (Self.isDemo || push.isEnrolled(env.membershipId))
            if pushUnavailable || push.permissionState == .denied {
                InboxText(text: l10n.t("inbox-push-unavailable"))
                // The refusal costs nothing in the inbox itself (FR-019).
                InboxText(text: l10n.t("inbox-push-still-in-inbox"))
            }
            // System permission can be managed even while notifications are currently enabled.
            if !Self.isDemo {
                InboxButton(l10n.t("android-notification-settings")) { push.openSystemSettings() }
            }
            if enrolled {
                // Optional categories only: the registration stays, so mandatory alerts still arrive (037 FR-015).
                if optionalAlerts.offered {
                    InboxButton(
                        l10n.t(optionalAlerts.allOff ? "inbox-push-optional-on" : "inbox-push-optional-off"),
                        enabled: !actions.busy && !optionalAlerts.busy
                    ) {
                        actions.run { [optionalAlerts] in try await optionalAlerts.toggle() }
                    }
                    .accessibilityIdentifier("settings.optional-alerts")
                    if !optionalAlerts.allOff { InboxText(text: l10n.t("inbox-push-optional-off-hint")) }
                }
            } else {
                InboxButton(l10n.t("inbox-push-enable"), enabled: !actions.busy) {
                    pushUnavailable = false
                    actions.run { [env] in
                        let result = try await push.enable(membershipId: env.membershipId)
                        pushUnavailable = result != .enabled
                        self.preferences = try await env.service.preferences()
                    }
                }
            }
        }
    }

    private func categoryLabel(_ category: String) -> String? {
        switch category {
        case "essential_notices", "cover_action", "school_notices", "register_reminders", "attendance",
             "conversations", "private_messages", "suggestions", "student_progress",
             "urgent_presence_requests", "teacher_notes", "extra_sessions":
            "notification-category-" + category.replacingOccurrences(of: "_", with: "-")
        default: nil
        }
    }
}
