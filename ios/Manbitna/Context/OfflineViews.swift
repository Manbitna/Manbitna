import SwiftUI

// Port of Android `context/OfflineScreens.kt` and the user-facing words of `ui/UserMessages.kt`
// (015 FR-030, FR-039; parity P04): an outage is not an expired sign-in and not a denied role.

/// The explanation for each `ConnectionIssue`; none of them asks the person to sign in.
func connectionIssueText(_ issue: ConnectionIssue?, _ l10n: L10n) -> String {
    switch issue {
    case .timeout: l10n.t("offline-issue-timeout")
    case .server: l10n.t("offline-issue-server")
    case .unrecognized: l10n.t("offline-issue-unrecognized")
    case .offline, nil: l10n.t("offline-issue-offline")
    }
}

extension APIError {
    /// A message in the app language for any failure: the school's own sentence for a request it refused
    /// for a reason the person can fix (4xx other than 401 and 403), otherwise a translated one. Status
    /// codes, exception text and raw bodies are never shown (015 FR-039).
    func userMessage(_ l10n: L10n) -> String {
        switch self {
        case .transport(let failure):
            switch failure {
            case .offline: return l10n.t("offline-issue-offline")
            case .timeout: return l10n.t("offline-issue-timeout")
            case .unrecognized: return l10n.t("offline-issue-unrecognized")
            }
        case .unauthenticated:
            return l10n.t("android-failure-session")
        case .problem(let problem):
            let title = problem.title.trimmingCharacters(in: .whitespacesAndNewlines)
            switch problem.status {
            case 401: return l10n.t("android-failure-session")
            case 403: return l10n.t("android-failure-denied")
            case 400...499 where !title.isEmpty: return title
            case 408, 429, 500...: return l10n.t("offline-issue-server")
            default: return l10n.t("android-failure-other")
            }
        }
    }
}

/// Shown instead of sign-in when the school cannot be reached and nothing verified is saved on this
/// phone (a first start offline, or a copy older than 72 hours): explains why and offers a retry.
struct ConnectionIssueView: View {
    let issue: ConnectionIssue
    let onRetry: () -> Void

    @Environment(\.mbTheme) private var theme
    @Environment(\.l10n) private var l10n

    var body: some View {
        ScrollView {
            MbEmptyState(
                text: l10n.t("offline-issue-title"), detail: connectionIssueText(issue, l10n), icon: "wifi-off",
                actionLabel: l10n.t("sync-retry"), onAction: onRetry
            )
            .frame(maxWidth: .infinity, minHeight: 360)
        }
        .background(theme.colors.bg)
    }
}

/// Above signed-in screens while the school cannot be reached: what shows is the copy saved on this
/// phone, and new marks are kept there until they reach the school. A timeout, a server failure or an
/// unexpected answer adds its own explanation.
struct OfflineBanner: View {
    let issue: ConnectionIssue?
    let onRetry: () -> Void

    @Environment(\.l10n) private var l10n

    var body: some View {
        let banner = l10n.t("offline-banner")
        MbBanner(
            kind: .warning,
            text: issue == nil || issue == .offline ? banner : banner + " " + connectionIssueText(issue, l10n),
            actionLabel: l10n.t("sync-retry"), onAction: onRetry
        )
        .padding(.horizontal, Tokens.Space.s4)
        .padding(.vertical, Tokens.Space.s2)
    }
}

/// Signing out would delete marks the school has not received: the person decides (004 R4). `count` is
/// nil when storage could not confirm whether work would be lost. For US1's `beforeSignOut` hook.
extension View {
    func unsentSignOutDialog(
        isPresented: Binding<Bool>, count: Int?, digits: SchoolDigits = SchoolDigits(),
        l10n: L10n, onConfirm: @escaping () -> Void
    ) -> some View {
        mbDialog(
            isPresented: isPresented,
            title: l10n.t(count == nil ? "action-sign-out" : "offline-signout-title"),
            message: count.map { l10n.t("offline-signout-body", $0, isolate(digits.format($0))) } ?? l10n.t("offline-signout-unknown"),
            confirmLabel: l10n.t("offline-signout-confirm"), cancelLabel: l10n.t("action-cancel"),
            destructive: true, onConfirm: onConfirm
        )
    }
}
