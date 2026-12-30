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
    @State private var failed = false
    @State private var busy = false
    @State private var bulkKey: String?
    /// Bumped after a change, to read the list again.
    @State private var version = 0

    var body: some View {
        RowsView(
            source: LiveQueueSource(api: context.app.api, membershipId: membership), path: "notifications",
            printPath: "/notifications/print", title: l10n.t("notification-center-title"), emptyText: l10n.t("notification-center-empty"),
            refresh: version, header: AnyView(header), onOpen: open
        )
        .navigationTitle(l10n.t("notification-center-title"))
        .navigationBarTitleDisplayMode(.inline)
    }

    private var header: some View {
        VStack(spacing: 0) {
            HStack {
                Spacer()
                MbIconButton(icon: "circle-check", label: l10n.t("notification-center-read-all"), enabled: !busy, action: readAll)
                MbIconButton(icon: "settings", label: l10n.t("inbox-alert-preferences")) {
                    context.open(SchoolRoute(.Account, id: "notifications"))
                }
            }
            if failed { MbBanner(kind: .error, text: l10n.t("mobile-data-view-failed"), onClose: { failed = false }) }
        }
    }

    private func readAll() {
        run {
            let key = bulkKey ?? UUID().uuidString
            bulkKey = key
            _ = try await context.app.api.notificationCenter.markAllNotificationCenterAlertsRead(
                path: .init(membershipId: membership), headers: .init(idempotencyKey: key)
            ).ok.body.json
            bulkKey = nil
        }
    }

    private func open(_ id: String) {
        run {
            let target = try await context.app.api.notificationCenter.openNotificationCenterAlert(
                path: .init(membershipId: membership, alertId: id), headers: .init(idempotencyKey: UUID().uuidString)
            ).ok.body.json.target
            if let route = NotificationCenterPages.route(target) { context.open(route) }
        }
    }

    private func run(_ change: @escaping @MainActor () async throws -> Void) {
        guard !busy else { return }
        busy = true
        failed = false
        Task {
            defer { busy = false }
            do {
                try await change()
                version += 1
            } catch {
                failed = true
            }
        }
    }
}

extension NotificationCenterPages {
    /// Where an alert leads; a cover alert opens the desk on the day of the absence (041 FR-006).
    static func route(_ target: NotificationCenter041.Components.Schemas.Target) -> SchoolRoute? {
        switch target.screen.rawValue {
        case "presence_request": target.recordId.map { SchoolRoute(.PresenceRequest, id: $0) }
        case "cover_desk": SchoolRoute(.CoverDesk, date: target.date)
        case "cover_assignment": target.recordId.map { SchoolRoute(.CoverHistory, id: $0) }
        case "behaviour_note": target.recordId.map { SchoolRoute(.BehaviourNotes, id: $0) }
        case "suggestion_review": SchoolRoute(.Suggestions)
        case "extra_session": target.recordId.map { SchoolRoute(.ExtraSessions, id: $0) }
        case "pupil_absences": target.recordId.map { SchoolRoute(.PupilAbsences, id: $0) }
        case "activity": target.recordId.map { SchoolRoute(.Activities, id: $0) }
        default: nil
        }
    }
}
