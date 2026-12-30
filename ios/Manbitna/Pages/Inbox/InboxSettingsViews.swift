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

    /// `bands` with the group `from` to `to` added, sorted; nil when it is not two ages in order or overlaps one already
    /// there (Android `addAgeBand`). Digits of any script are read.
    static func add(_ bands: [InboxSchemas.AgeBand], from: String, to: String) -> [InboxSchemas.AgeBand]? {
        guard let first = Int(inboxNormaliseDigits(from).trimmingCharacters(in: .whitespacesAndNewlines)),
              let last = Int(inboxNormaliseDigits(to).trimmingCharacters(in: .whitespacesAndNewlines)),
              first >= 0, last >= first
        else { return nil }
        let all = (bands + [InboxSchemas.AgeBand(minimumYears: first, maximumYears: last)]).sorted { $0.minimumYears < $1.minimumYears }
        return zip(all, all.dropFirst()).contains { $0.maximumYears >= $1.minimumYears } ? nil : all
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
        InboxPage(title: l10n.t("inbox-settings"), onBack: onBack, pull: false) {
            InboxLoad(env: env, fetch: { (try await env.service.settings(), try await Self.officeStaff(env)) }) { loaded, _ in
                InboxSettingsForm(env: env, initial: loaded.0, staff: loaded.1)
            }
        }
    }

    /// Every director and administrator, all pages: only they may hold an inbox duty.
    private static func officeStaff(_ env: InboxEnv) async throws -> [MbOption] {
        var found: [MbOption] = []
        var seen = Set<String>()
        var cursor: String?
        repeat {
            let page = try await env.service.options(.staff, cursor: cursor)
            for member in page.staff where (member.role == .director || member.role == .administrator) && seen.insert(member.membershipId).inserted {
                found.append(MbOption(id: member.membershipId, label: member.label))
            }
            cursor = page.nextCursor
        } while cursor != nil
        return found
    }
}

/// The settings (005 FR-017, FR-021; 028 FR-034): who answers family enquiries and follows up urgent announcements,
/// which student ages may ask questions, and whether senders may correct their announcements. Ported from `InboxSettingsScreen.kt`.
private struct InboxSettingsForm: View {
    let env: InboxEnv
    let staff: [MbOption]

    @State private var actions: InboxActions
    @State private var duties: [String?]
    @State private var bands: [InboxSchemas.AgeBand]
    @State private var from = ""
    @State private var to = ""
    @State private var corrections: Bool
    @State private var saved = false
    @Environment(\.l10n) private var l10n
    @Environment(\.mbTheme) private var theme

    /// The default assignment (005 FR-021: the administrator, the director as backup) in a duty picker.
    private static let defaultDuty = "default"

    init(env: InboxEnv, initial: InboxSchemas.Settings, staff: [MbOption]) {
        self.env = env
        self.staff = staff
        _actions = State(initialValue: InboxActions(onFailure: env.onFailure))
        _duties = State(initialValue: [initial.officePrimary, initial.officeBackup, initial.urgentPrimary, initial.urgentBackup])
        _bands = State(initialValue: initial.studentQuestionAges.sorted { $0.minimumYears < $1.minimumYears })
        _corrections = State(initialValue: initial.senderCorrections)
    }

    var body: some View {
        let added = InboxAges.add(bands, from: from, to: to)
        VStack(alignment: .leading, spacing: Tokens.Space.s3) {
            InboxFeedback(actions: actions)
            section("inbox-settings-enquiries", help: "inbox-settings-enquiries-help")
            duty(0, label: "inbox-settings-in-charge", default: "inbox-settings-default-admin")
            duty(1, label: "inbox-settings-backup", default: "inbox-settings-default-director")

            section("inbox-settings-urgent", help: "inbox-settings-urgent-help")
            duty(2, label: "inbox-settings-in-charge", default: "inbox-settings-default-admin")
            duty(3, label: "inbox-settings-backup", default: "inbox-settings-default-director")

            section("inbox-settings-questions", help: "inbox-settings-questions-help")
            if bands.isEmpty {
                InboxText(text: l10n.t("inbox-settings-questions-off"))
            } else {
                MbListCard {
                    ForEach(Array(bands.enumerated()), id: \.offset) { index, band in
                        MbListRow(
                            primary: l10n.t("inbox-settings-age-band", String(band.minimumYears), String(band.maximumYears)),
                            showDivider: index < bands.count - 1,
                            trailing: {
                                MbIconButton(icon: "x", label: l10n.t("inbox-settings-remove-ages"), enabled: !actions.busy) {
                                    bands.remove(at: index)
                                    saved = false
                                }
                            }
                        )
                    }
                }
            }
            HStack(alignment: .bottom, spacing: Tokens.Space.s2) {
                MbTextField(label: l10n.t("inbox-settings-age-from"), text: ageBinding($from), kind: .number, enabled: !actions.busy)
                MbTextField(label: l10n.t("inbox-settings-age-to"), text: ageBinding($to), kind: .number, enabled: !actions.busy)
            }
            if !from.isEmpty, !to.isEmpty, added == nil { InboxText(text: l10n.t("problem-validation-failed")) }
            MbButton(l10n.t("inbox-settings-add-ages"), variant: .secondary, size: .wide, enabled: added != nil && !actions.busy) {
                guard let added else { return }
                bands = added
                from = ""
                to = ""
                saved = false
            }

            section("inbox-settings-corrections", help: "inbox-settings-corrections-help")
            MbSwitch(
                label: l10n.t("inbox-author-corrections"),
                isOn: Binding(get: { corrections }, set: { corrections = $0; saved = false }), enabled: !actions.busy
            )

            if saved { InboxText(text: l10n.t("inbox-settings-saved")) }
            InboxButton(l10n.t("action-save"), enabled: !actions.busy) {
                let input = InboxSchemas.Settings(
                    officePrimary: duties[0], officeBackup: duties[1], urgentPrimary: duties[2], urgentBackup: duties[3],
                    studentQuestionAges: bands, senderCorrections: corrections
                )
                actions.write { [env] key in
                    _ = try await env.service.setSettings(input, key: key)
                    saved = true
                }
            }
        }
    }

    /// Two digits at most, as Android; the number field already turns Arabic digits into ASCII.
    private func ageBinding(_ text: Binding<String>) -> Binding<String> {
        Binding(get: { text.wrappedValue }, set: { text.wrappedValue = String($0.prefix(2)) })
    }

    private func duty(_ index: Int, label: String, default defaultLabel: String) -> some View {
        MbSelect(
            label: l10n.t(label), options: [MbOption(id: Self.defaultDuty, label: l10n.t(defaultLabel))] + staff,
            selectedId: duties[index] ?? Self.defaultDuty, enabled: !actions.busy
        ) { id in
            duties[index] = id == Self.defaultDuty ? nil : id
            saved = false
        }
    }

    /// A section heading with one line saying what it decides.
    private func section(_ title: String, help: String) -> some View {
        VStack(alignment: .leading, spacing: Tokens.Space.s1) {
            InboxHeading(text: l10n.t(title))
            Text(verbatim: l10n.t(help)).mbText(theme.type.small).foregroundStyle(theme.colors.fg2)
                .frame(maxWidth: .infinity, alignment: .leading)
        }
        .padding(.top, Tokens.Space.s2)
    }
}

// MARK: Alert preferences

/// Push and email alerts for this role (050 amendment 2026-12-30, 017 FR-016, FR-019). Turning push on asks for
/// system permission. Toggles update optimistically with no top spinner or freeze; failures revert only the tapped
/// switch and show a floating toast above the bottom bar.
struct NotificationPreferencesView: View {
    let env: InboxEnv
    let onBack: () -> Void

    @State private var actions: InboxActions
    @State private var preferences: InboxSchemas.NotificationPreferences?
    @State private var pushUnavailable = false
    @State private var optionalAlerts: OptionalAlertsModel
    @State private var toast = MbToastState()
    @Environment(\.scenePhase) private var scenePhase
    @Environment(\.l10n) private var l10n
    @Environment(\.mbTheme) private var theme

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
            if preferences == nil {
                InboxFeedback(actions: actions, fallback: { Task { await load() } })
            } else if let error = actions.error {
                MbBanner(kind: .error, text: error.inboxMessage(l10n), onClose: { actions.clearError() })
            }
            if let preferences { content(preferences) }
        }
        .overlay(alignment: .bottom) { MbToastHost(state: toast) }
        .mbLoad(owner: actions) {
            await env.push?.refreshPermissionState()
            await load()
            return actions.error == nil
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
        let wrongEnv = preferences.demo != Self.isDemo
        let denied = (env.push?.permissionState == .denied) || pushUnavailable
        if wrongEnv || denied {
            MbBanner(kind: .info, text: l10n.t("inbox-push-unavailable"))
        }
        if !optionalAlerts.emailAvailable {
            MbBanner(kind: .info, text: l10n.t("notification-email-unavailable"))
        }
        if let categories = optionalAlerts.categories {
            channelSwitches(categories)
        }
        if !wrongEnv, let push = env.push {
            let enrolled = preferences.pushRegistered && (Self.isDemo || push.isEnrolled(env.membershipId))
            if !enrolled {
                InboxButton(l10n.t("inbox-push-enable"), enabled: !actions.busy) {
                    pushUnavailable = false
                    actions.run { [env] in
                        let result = try await push.enable(membershipId: env.membershipId)
                        pushUnavailable = result != .enabled
                        self.preferences = try await env.service.preferences()
                    }
                }
            }
            // System permission can be managed independently of category switches.
            if !Self.isDemo {
                MbListCard {
                    MbListRow(
                        primary: l10n.t("android-notification-settings"), showDivider: false, onTap: { push.openSystemSettings() },
                        leading: { EmptyView() }, trailing: { MbChevron() }
                    )
                }
            }
        }
    }

    /// One push and one email switch per category (050 amendment 2026-12-30). Mandatory categories group first and lock push only.
    @ViewBuilder private func channelSwitches(_ categories: [NotificationCategory]) -> some View {
        let known = categories.compactMap { category -> (NotificationCategory, String)? in
            guard let key = categoryLabel(category.id) else { return nil }
            return (category, key)
        }
        let ordered = known.filter { $0.0.mandatory } + known.filter { !$0.0.mandatory }
        let mandatoryCount = known.filter { $0.0.mandatory }.count
        if !ordered.isEmpty {
            MbListCard {
                HStack(spacing: Tokens.Space.s2) {
                    Text(verbatim: l10n.t("notification-category-col"))
                        .mbText(theme.type.caption).fontWeight(.semibold).foregroundStyle(theme.colors.fg2)
                        .frame(maxWidth: .infinity, alignment: .leading)
                    ForEach([NotificationChannel.push, .email], id: \.self) { channel in
                        Text(verbatim: l10n.t("notification-channel-" + channel.rawValue))
                            .mbText(theme.type.caption).fontWeight(.semibold).foregroundStyle(theme.colors.fg2)
                            .frame(width: Tokens.Size.touchTarget)
                    }
                }
                .padding(.horizontal, Tokens.Space.s4)
                .padding(.vertical, Tokens.Space.s2)
                .background(theme.colors.surface)
                ForEach(Array(ordered.enumerated()), id: \.element.0.id) { index, pair in
                    let (category, key) = pair
                    MbHairline()
                    HStack(spacing: Tokens.Space.s2) {
                        VStack(alignment: .leading, spacing: 0) {
                            Text(verbatim: l10n.t(key)).mbText(theme.type.body).foregroundStyle(theme.colors.fg)
                            if category.mandatory {
                                Text(verbatim: l10n.t("notification-category-required"))
                                    .mbText(theme.type.caption).foregroundStyle(theme.colors.fg2)
                            }
                        }
                        .frame(maxWidth: .infinity, alignment: .leading)
                        channelSwitch(category, .push, name: l10n.t(key))
                        channelSwitch(category, .email, name: l10n.t(key))
                    }
                    .padding(.horizontal, Tokens.Space.s4)
                    .padding(.vertical, Tokens.Space.s1)
                    .overlay(alignment: .top) {
                        if index == mandatoryCount && mandatoryCount > 0 { MbHairline() }
                    }
                }
            }
        }
    }

    private func channelSwitch(_ category: NotificationCategory, _ channel: NotificationChannel, name: String) -> some View {
        let locked = channel == .push ? category.mandatory : !optionalAlerts.emailAvailable
        let on = channel == .push ? category.mandatory || category.enabled : category.emailEnabled
        return MbSwitch(
            label: l10n.t("notification-channel-" + channel.rawValue) + " · " + name,
            isOn: Binding(get: { on }, set: { enabled in
                optionalAlerts.optimisticSet(
                    category: category.id, channel: channel, enabled: enabled, key: InboxActions.commandKey()
                ) { [env] error in
                    env.onFailure(error)
                    toast.show(error.inboxMessage(l10n))
                }
            }),
            enabled: !locked, showsLabel: false
        )
        .accessibilityIdentifier("settings.\(channel.rawValue).\(category.id)")
    }

    private func categoryLabel(_ category: String) -> String? {
        switch category {
        case "essential_notices", "cover_action", "school_notices", "register_reminders", "attendance",
             "conversations", "private_messages", "suggestions", "student_progress",
             "urgent_presence_requests", "teacher_notes", "extra_sessions", "voice_lessons", "tuition":
            "notification-category-" + category.replacingOccurrences(of: "_", with: "-")
        default: nil
        }
    }
}
