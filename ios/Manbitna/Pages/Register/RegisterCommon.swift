import SwiftUI

// Shared pieces of the register pages: the banners for the delivery and refusal states, the
// receipt clock, and the notice for work that belongs to an ended role.

/// A message above the pupils, with an optional action that resolves it (Android `RegisterBanner`).
struct RegisterBannerItem: Identifiable {
    let id: String
    let kind: MbBannerKind
    let text: String
    var actionLabel: String?
    var onAction: (() -> Void)?
}

extension RegisterModel {
    /// The model of the signed-in school and role; nil without a verified context.
    static func make(app: AppModel) -> RegisterModel? {
        guard let scope = app.offline.scope else { return nil }
        return RegisterModel(
            owner: scope, offline: app.offline, reader: RegisterReader(api: app.api, membershipId: scope.membershipId)
        )
    }

    /// The banners for the delivery and refusal states (015 FR-024, FR-025). Each state has its own text
    /// and, where there is one, its own recovery: named pupils to mark, sign in again, discard what can no
    /// longer be sent, try again after a lost connection. Raw codes never show.
    func banners(
        l10n: L10n, names: [String: String], onRetry: @escaping () -> Void, onDiscard: @escaping () -> Void
    ) -> [RegisterBannerItem] {
        var items: [RegisterBannerItem] = []
        func add(_ id: String, _ kind: MbBannerKind, _ text: String, action: String? = nil, _ onAction: (() -> Void)? = nil) {
            items.append(RegisterBannerItem(id: id, kind: kind, text: text, actionLabel: action, onAction: onAction))
        }
        var code: String?
        if case .problem(let p)? = problem { code = p.code }
        if savedCopyAt != nil { add("offline", .info, l10n.t("offline-banner")) }
        if storageFailed { add("storage", .error, l10n.t("register-sync-storage")) }
        if !missingStudentIds.isEmpty {
            let missing = missingStudentIds.compactMap { names[$0] }
            add("missing", .error, l10n.t("android-register-missing", joinedNames(missing, l10n)))
        } else if code == "roster_incomplete" {
            add("incomplete", .error, l10n.t("problem-roster-incomplete"))
        }
        switch syncState {
        case .needsSignIn:
            add("sign-in", .warning, l10n.t("register-sync-auth"))
        case .needsDiscardConfirm:
            add("ended", .error, l10n.t("android-register-role-ended"), action: l10n.t("register-discard-pending"), onDiscard)
        case .failed:
            add("failed", .warning, l10n.t("sync-failed"), action: l10n.t("sync-retry"), onRetry)
        default:
            break
        }
        if staleUnsent {
            add("stale", .warning, l10n.t("register-stale-unsent"), action: l10n.t("register-discard-pending"), onDiscard)
        }
        if code == "register_submitted" { add("elsewhere", .info, l10n.t("register-submitted-elsewhere-banner")) }
        if !proposedCorrections.isEmpty { add("proposed", .info, l10n.t("register-proposed-ask-office")) }
        if !conflicts.isEmpty { add("conflicts", .info, l10n.t("register-conflict-banner")) }
        // Any other refusal: the school's own sentence, or the translated transport and service message.
        let handled: Set<String> = ["roster_incomplete", "register_submitted", "unauthenticated"]
        if let problem, !handled.contains(code ?? ""), syncState != .needsDiscardConfirm {
            add("problem", .error, problem.userMessage(l10n))
        }
        return items
    }
}

/// "A, B and C" in the app language.
func joinedNames(_ names: [String], _ l10n: L10n) -> String {
    names.formatted(.list(type: .and, width: .standard).locale(l10n.language.locale))
}

/// "14:30" for a server timestamp, in the school's time zone (the phone's when none is given).
func registerClock(_ timestamp: String, zone: String?, digits: SchoolDigits) -> String? {
    guard let date = WireTime.date(timestamp) else { return nil }
    var calendar = Calendar(identifier: .gregorian)
    calendar.timeZone = zone.flatMap(TimeZone.init(identifier:)) ?? .current
    let parts = calendar.dateComponents([.hour, .minute], from: date)
    return digits.format(String(format: "%02d:%02d", parts.hour ?? 0, parts.minute ?? 0))
}

extension MbSyncState {
    init(_ indicator: SyncIndicator) {
        switch indicator {
        case .savedLocal: self = .savedLocal
        case .submittedLocal: self = .submittedLocal
        case .sending: self = .sending
        case .sent: self = .sent
        case .failed: self = .failed
        case .needsSignIn: self = .needsSignIn
        case .needsDiscardConfirm: self = .needsDiscardConfirm
        }
    }
}

/// The school's own words for the four marks (004 FR-013), the app's word for "not marked".
func registerWords(_ labels: RegisterLabels, _ l10n: L10n) -> MbAttendanceWords {
    MbAttendanceWords(
        present: labels.present, absent: labels.absent, late: labels.late, excused: labels.excused,
        unmarked: l10n.t("mark-unmarked")
    )
}

extension RegisterMark {
    var uiMark: MbAttendanceMark { MbAttendanceMark(rawValue: rawValue) ?? .present }

    init?(ui mark: MbAttendanceMark?) {
        guard let mark else { return nil }
        self.init(rawValue: mark.rawValue)
    }
}

/// Unsent marks of roles this account no longer holds (ended role or cover): no roster is shown, only
/// which register they belong to, and they leave the phone only when the person says so (004 R4).
struct EndedRoleNotice: View {
    let offline: OfflineWork
    let monthNames: String?

    @State private var items: [UnsentWork] = []
    @Environment(\.l10n) private var l10n
    @Environment(\.schoolDigits) private var digits

    var body: some View {
        VStack(spacing: Tokens.Space.s2) {
            ForEach(memberships, id: \.self) { membershipId in
                ForEach(Array(items.filter { $0.owner.membershipId == membershipId }.enumerated()), id: \.offset) { _, item in
                    MbBanner(kind: .warning, text: l10n.t("offline-ended-role-body", isolate(item.groupLabel), day(item.sessionDate)))
                }
                MbButton(l10n.t("offline-ended-role-discard"), variant: .danger) {
                    Task { await offline.discardEndedRole(membershipId) }
                }
            }
        }
        .padding(.horizontal, items.isEmpty ? 0 : Tokens.Space.s4)
        .padding(.vertical, items.isEmpty ? 0 : Tokens.Space.s2)
        .task(id: offline.stateRevision) { items = await offline.endedRoleWork() }
    }

    private var memberships: [String] {
        var seen: [String] = []
        for item in items where !seen.contains(item.owner.membershipId) { seen.append(item.owner.membershipId) }
        return seen
    }

    private func day(_ iso: String) -> String {
        LocalDate(iso: iso).map { formatDayDate($0, language: l10n.language.rawValue, monthNames: monthNames, digits: digits) }
            ?? isolate(digits.format(iso))
    }
}
