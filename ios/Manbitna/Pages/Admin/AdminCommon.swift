import SwiftUI

/// What a page of this area needs from the shell: its context, the school's calendar settings and the service.
@MainActor
struct AdminKit {
    let context: PageContext
    let membershipId: String
    let setting: AbsencePageSetting

    init(_ context: PageContext, membershipId: String) {
        self.context = context
        self.membershipId = membershipId
        setting = AbsencePageSetting(context.app)
    }

    var queue: LiveQueueSource { .init(api: context.app.api, membershipId: membershipId) }
    var service: LiveAdminService { .init(client: context.app.api.workspace, membershipId: membershipId) }
}

/// Roles, permissions and states in words. A state this version does not know is left out, never shown as its code.
enum AdminWords {
    static func role(_ role: String, _ l10n: L10n) -> String {
        roleTitle(role, formOfAddress: nil, l10n)
    }

    static func permission(_ permission: String, _ l10n: L10n) -> String {
        switch permission {
        case "manage_roles": l10n.t("permission-manage-roles")
        case "tuition": l10n.t("permission-tuition")
        case "salary_visibility": l10n.t("permission-salary-visibility")
        case "contact_visibility": l10n.t("permission-contact-visibility")
        default: l10n.t("permission-cover-announcements")
        }
    }

    static func invitationStatus(_ status: String, _ l10n: L10n) -> String? {
        switch status {
        case "pending": l10n.t("invite-status-pending")
        case "queued": l10n.t("invite-status-queued")
        case "accepted": l10n.t("invite-status-accepted")
        case "expired": l10n.t("invite-status-expired")
        case "revoked": l10n.t("invite-status-revoked")
        default: nil
        }
    }

    static func membershipStatus(_ status: String, _ l10n: L10n) -> String? {
        switch status {
        case "active": l10n.t("status-active")
        case "invited": l10n.t("status-invited")
        case "ended": l10n.t("status-ended")
        default: nil
        }
    }

    /// A role with its state: "Teacher (Active)".
    static func membership(_ membership: Admin.Membership, _ l10n: L10n) -> String {
        let role = role(membership.role, l10n)
        return membershipStatus(membership.status, l10n).map { "\(role) (\($0))" } ?? role
    }

    static func grantState(_ state: String, _ l10n: L10n) -> String {
        switch state {
        case "expired": l10n.t("grant-state-expired")
        case "revoked": l10n.t("grant-state-revoked")
        default: l10n.t("grant-state-active")
        }
    }

    static func supportStatus(_ status: String, _ l10n: L10n) -> String {
        switch status {
        case "active": l10n.t("support-status-active")
        case "revoked": l10n.t("support-status-revoked")
        case "scheduled": l10n.t("support-status-scheduled")
        default: l10n.t("support-status-expired")
        }
    }

    /// An audit action in words: `membership.ended` reads as its Fluent label. An action this version has no label
    /// for (a later feature's) is shown as the school wrote it, like the web page does.
    static func auditAction(_ action: String, _ l10n: L10n) -> String {
        let key = auditActionKey(action)
        let text = l10n.t(key)
        return text == key ? action : text
    }

    static func auditActionKey(_ action: String) -> String {
        "audit-action-" + action.replacingOccurrences(of: ".", with: "-").replacingOccurrences(of: "_", with: "-")
    }

    static func peopleNotice(_ notice: PeopleNotice?, _ l10n: L10n) -> String? {
        switch notice {
        case .personCreated: l10n.t("person-created")
        case .inviteSent: l10n.t("invite-sent")
        case .inviteQueued: l10n.t("invite-queued")
        case .inviteRevoked: l10n.t("invite-revoked")
        case .inviteResent: l10n.t("invite-resent")
        case .saved: l10n.t("saved-notice")
        case nil: nil
        }
    }

    static func grantsNotice(_ notice: GrantsNotice?, _ l10n: L10n) -> String? {
        switch notice {
        case .grantCreated: l10n.t("grant-created")
        case .grantRevoked: l10n.t("grant-revoked")
        case .supportCreated: l10n.t("support-created")
        case .supportRevoked: l10n.t("support-revoked")
        case nil: nil
        }
    }

    /// "Central European Time · UTC+01:00" in the app language and the school's digits.
    static func zoneLabel(_ zone: TimeZone, _ l10n: L10n, _ digits: SchoolDigits) -> String {
        let name = zone.localizedName(for: .standard, locale: l10n.language.locale) ?? zone.identifier
        let seconds = zone.secondsFromGMT()
        let offset = String(format: "UTC%@%02d:%02d", seconds < 0 ? "-" : "+", abs(seconds) / 3600, abs(seconds) % 3600 / 60)
        return "\(name) · \(isolate(digits.format(offset)))"
    }
}

/// The school's explanation of each field it refused, with the failure's own sentence above them.
struct AdminFailure: View {
    let failure: APIError?
    var onRetry: (() -> Void)?
    var showFields = true
    /// Without it the failure cannot be dismissed (it belongs to the state the page holds).
    var onClose: (() -> Void)?

    @Environment(\.l10n) private var l10n

    var body: some View {
        if let failure {
            VStack(alignment: .leading, spacing: Tokens.Space.s2) {
                if let onClose {
                    FailureBanner(failure: failure, onRetry: onRetry, onClose: onClose)
                } else {
                    MbBanner(
                        kind: .error, text: failure.userMessage(l10n),
                        actionLabel: failure.isRetryable && onRetry != nil ? l10n.t("sync-retry") : nil, onAction: onRetry
                    )
                }
                if showFields, case .problem(let problem) = failure {
                    ForEach((problem.errors ?? [:]).sorted(by: { $0.key < $1.key }), id: \.key) { _, message in
                        MbFieldMessage(text: message, isError: true)
                    }
                }
            }
        }
    }
}

/// A small caption above a group of choices.
struct AdminLabel: View {
    let text: String
    @Environment(\.mbTheme) private var theme

    var body: some View {
        Text(verbatim: text).mbText(theme.type.caption).foregroundStyle(theme.colors.fg)
            .accessibilityAddTraits(.isHeader)
    }
}

/// One record of a list, in a bordered card.
struct AdminCard<Content: View>: View {
    @ViewBuilder let content: Content
    @Environment(\.mbTheme) private var theme

    var body: some View {
        let shape = RoundedRectangle(cornerRadius: theme.radius.control)
        VStack(alignment: .leading, spacing: Tokens.Space.s1) { content }
            .padding(Tokens.Space.s3)
            .frame(maxWidth: .infinity, alignment: .leading)
            .background(theme.colors.raised, in: shape)
            .overlay(shape.strokeBorder(theme.colors.line, lineWidth: Tokens.Size.hair))
    }
}

/// A line of text inside a card or a page, in the theme's colours.
struct AdminText: View {
    enum Style { case title, body, small }
    let text: String
    var style: Style = .body
    var muted = false
    @Environment(\.mbTheme) private var theme

    var body: some View {
        let font = switch style {
        case .title: theme.type.bodyStrong
        case .body: theme.type.body
        case .small: theme.type.small
        }
        Text(verbatim: text).mbText(font).foregroundStyle(muted ? theme.colors.fg2 : theme.colors.fg)
            .frame(maxWidth: .infinity, alignment: .leading)
            .fixedSize(horizontal: false, vertical: true)
    }
}
