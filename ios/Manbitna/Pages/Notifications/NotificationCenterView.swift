import NotificationCenter041
import SwiftUI

@MainActor
enum NotificationCenterPages: PageArea {
    static func view(_ context: PageContext) -> AnyView? {
        guard context.route.page == .NotificationCenter, let membership = context.app.context?.membershipId else { return nil }
        return AnyView(NotificationCenterView(context: context, membership: membership))
    }
}

private struct NotificationCenterView: View {
    private typealias Wire = NotificationCenter041.Components.Schemas

    let context: PageContext
    let membership: String
    @Environment(\.l10n) private var l10n
    @Environment(\.schoolDigits) private var digits
    @State private var filter: Filter = .all
    @State private var items: [Wire.Alert] = []
    @State private var cursor: String?
    @State private var busy = true
    @State private var failed = false
    @State private var bulkKey: String?

    private enum Filter: String, CaseIterable {
        case all, unread, needsFollowUp = "needs_follow_up"
        var label: String {
            switch self {
            case .all: "notification-center-all"
            case .unread: "notification-center-unread"
            case .needsFollowUp: "notification-center-follow-up"
            }
        }
    }

    var body: some View {
        InboxPage(title: l10n.t("notification-center-title"), onBack: context.back) {
            MbButton(l10n.t("inbox-alert-preferences"), variant: .secondary, icon: "settings") {
                context.open(SchoolRoute(.Account, id: "notifications"))
            }
            ForEach(Filter.allCases, id: \.self) { item in
                MbButton(l10n.t(item.label), variant: item == filter ? .primary : .secondary, enabled: !busy) {
                    filter = item
                }
            }
            MbButton(l10n.t("notification-center-read-all"), variant: .secondary, enabled: !busy) {
                Task { await run {
                    let key = bulkKey ?? UUID().uuidString
                    bulkKey = key
                    _ = try await context.app.api.notificationCenter.markAllNotificationCenterAlertsRead(
                        path: .init(membershipId: membership), headers: .init(idempotencyKey: key)
                    ).ok.body.json
                    bulkKey = nil
                    try await load()
                } }
            }
            if failed {
                MbButton(l10n.t("sync-retry"), variant: .secondary) { Task { await run { try await load() } } }
            } else if items.isEmpty && !busy {
                Text(verbatim: l10n.t("notification-center-empty"))
            }
            ForEach(items, id: \.id) { item in
                VStack(alignment: .leading, spacing: Tokens.Space.s1) {
                    MbButton(item.title, variant: item.unread ? .primary : .secondary, enabled: !busy) {
                        Task { await run {
                            let target = try await context.app.api.notificationCenter.openNotificationCenterAlert(
                                path: .init(membershipId: membership, alertId: item.id),
                                headers: .init(idempotencyKey: UUID().uuidString)
                            ).ok.body.json.target
                            if let route = destination(target) { context.open(route) }
                            try await load()
                        } }
                    }
                    Text(verbatim: details(item))
                }
            }
            if let cursor {
                MbButton(l10n.t("notification-center-more"), variant: .secondary, enabled: !busy) {
                    Task { await run { try await load(cursor: cursor) } }
                }
            }
        }
        .mbLoad(id: filter) { await run { try await load() }; return !failed }
    }

    private func load(cursor next: String? = nil) async throws {
        let response = try await context.app.api.notificationCenter.listNotificationCenter(
            path: .init(membershipId: membership),
            query: .init(filter: .init(rawValue: filter.rawValue), cursor: next)
        ).ok.body.json
        let known = Set(items.map(\.id))
        items = next == nil ? response.items : items + response.items.filter { !known.contains($0.id) }
        cursor = response.nextCursor
    }

    private func run(_ operation: () async throws -> Void) async {
        busy = true
        failed = false
        defer { busy = false }
        do { try await operation() }
        catch is CancellationError { }
        catch { failed = true }
    }

    private func details(_ item: Wire.Alert) -> String {
        let formatter = DateFormatter()
        formatter.locale = Locale(identifier: l10n.language.rawValue)
        formatter.dateStyle = .medium
        formatter.timeStyle = .short
        if let zone = context.app.context?.school.timezone { formatter.timeZone = TimeZone(identifier: zone) }
        return ([digits.format(formatter.string(from: item.occurredAt))] + [
            item.unread ? l10n.t("notification-center-unread") : nil,
            item.urgent ? l10n.t("notification-center-urgent") : nil,
            item.needsFollowUp ? l10n.t("notification-center-follow-up") : nil,
        ].compactMap { $0 }).joined(separator: " · ")
    }

    private func destination(_ target: Wire.Target) -> SchoolRoute? {
        switch target.screen.rawValue {
        case "presence_request": target.recordId.map { SchoolRoute(.PresenceRequest, id: $0) }
        case "cover_desk": SchoolRoute(.CoverDesk)
        case "cover_assignment": target.recordId.map { SchoolRoute(.CoverHistory, id: $0) }
        case "behaviour_note": target.recordId.map { SchoolRoute(.BehaviourNotes, id: $0) }
        case "suggestion_review": SchoolRoute(.Suggestions)
        case "extra_session": target.recordId.map { SchoolRoute(.ExtraSessions, id: $0) }
        default: nil
        }
    }
}
