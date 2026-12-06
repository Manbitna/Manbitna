#if DEMO
import Demo010
import Foundation
import Observation
import SwiftUI

// DemoMailbox (feature 017 T073, parity P12; Android `demo/DemoScreens.kt` `DemoMailboxScreen` and the
// mailbox part of `DemoViewModel.kt`, 010 US4, FR-012). It only reads what the demo school kept instead of
// sending: nothing is ever sent from the demo build (FR-030). Compiled in the `Demo` configuration only.

/// A message the demo school would have sent. `createdAt` is an RFC 3339 timestamp, worded by `formatMoment`.
struct DemoMailboxMessage: Sendable, Equatable, Identifiable {
    let id: String
    let kind: String
    let recipient: String
    let subject: String
    let body: String
    let createdAt: String
}

struct DemoMailboxPage: Sendable, Equatable {
    let messages: [DemoMailboxMessage]
    let nextCursor: String?
}

/// `GET /demo/mailbox`. `APIDemoService` is the real one; tests pass a stub.
protocol DemoMailboxService: Sendable {
    func mailbox(cursor: String?) async throws(APIError) -> DemoMailboxPage
}

extension APIDemoService: DemoMailboxService {
    func mailbox(cursor: String?) async throws(APIError) -> DemoMailboxPage {
        let answer = try await API.run { try await api.demo.listDemoMailbox(query: .init(cursor: cursor)).ok.body.json }
        let stamp = ISO8601DateFormatter()
        return DemoMailboxPage(
            messages: answer.messages.map {
                DemoMailboxMessage(
                    id: $0.id, kind: $0.kind, recipient: $0.recipient, subject: $0.subject, body: $0.body,
                    createdAt: stamp.string(from: $0.createdAt)
                )
            },
            nextCursor: answer.nextCursor
        )
    }
}

@MainActor
@Observable
final class DemoMailboxModel {
    private(set) var messages: [DemoMailboxMessage] = []
    private(set) var nextCursor: String?
    private(set) var loading = false
    /// Why the mailbox could not be read: the school's own sentence or a line in the app's language, never exception text.
    private(set) var notice: DemoNotice?

    private let service: any DemoMailboxService

    init(service: any DemoMailboxService) {
        self.service = service
    }

    /// `reset` reads the newest messages again; without it the next page is added.
    func load(reset: Bool = true) async {
        let cursor = reset ? nil : nextCursor
        if !reset, cursor == nil { return }
        loading = true
        notice = nil
        defer { loading = false }
        do {
            let page = try await service.mailbox(cursor: cursor)
            guard !Task.isCancelled else { return }
            messages = reset ? page.messages : messages + page.messages
            nextCursor = page.nextCursor
        } catch {
            guard !Task.isCancelled else { return }
            notice = DemoModel.describe(error)
        }
    }
}

struct DemoMailboxView: View {
    @State private var model: DemoMailboxModel
    private let timezone: String
    private let monthNames: String?
    @State private var selected: DemoMailboxMessage?

    @Environment(\.mbTheme) private var theme
    @Environment(\.l10n) private var l10n
    @Environment(\.schoolDigits) private var digits

    init(model: DemoMailboxModel, timezone: String, monthNames: String?) {
        _model = State(initialValue: model)
        self.timezone = timezone
        self.monthNames = monthNames
    }

    var body: some View {
        let colors = theme.colors
        ScrollView {
            VStack(alignment: .leading, spacing: Tokens.Space.s3) {
                Text(verbatim: l10n.t("demo-mailbox-title"))
                    .mbText(theme.type.title).foregroundStyle(colors.fg)
                    .accessibilityAddTraits(.isHeader)
                Text(verbatim: l10n.t("demo-mailbox-intro"))
                    .mbText(theme.type.small).foregroundStyle(colors.fg2)
                    .fixedSize(horizontal: false, vertical: true)
                if let notice = model.notice {
                    MbBanner(
                        kind: .error, text: text(of: notice.message),
                        actionLabel: l10n.t("sync-retry"), onAction: { Task { await model.load() } }
                    )
                }
            }
            .padding(.horizontal, Tokens.Space.s4)
            .padding(.vertical, Tokens.Space.s3)
            list
        }
        .background(colors.bg)
        .task { await model.load() }
        .refreshable { await model.load() }
        .mbBottomSheet(
            isPresented: Binding(get: { selected != nil }, set: { if !$0 { selected = nil } }),
            title: selected?.subject
        ) {
            if let message = selected { detail(message) }
        } footer: {
            MbButton(l10n.t("action-close"), variant: .secondary) { selected = nil }
        }
    }

    @ViewBuilder private var list: some View {
        if model.loading && model.messages.isEmpty {
            MbSkeleton(rows: 4).padding(.horizontal, Tokens.Space.s4)
        } else if model.messages.isEmpty {
            if model.notice == nil {
                MbEmptyState(
                    text: l10n.t("demo-mailbox-empty"), detail: l10n.t("demo-mailbox-empty-detail"), icon: "mail"
                )
            }
        } else {
            LazyVStack(spacing: 0) {
                ForEach(model.messages) { message in
                    MbListRow(
                        primary: message.subject,
                        secondary: "\(kindLabel(message.kind)) · \(isolate(message.recipient)) · \(time(message.createdAt))",
                        onTap: { selected = message }
                    )
                }
                if model.nextCursor != nil {
                    MbButton(l10n.t("inbox-more"), variant: .secondary, loading: model.loading) {
                        Task { await model.load(reset: false) }
                    }
                    .padding(Tokens.Space.s4)
                }
            }
        }
    }

    private func detail(_ message: DemoMailboxMessage) -> some View {
        VStack(alignment: .leading, spacing: Tokens.Space.s2) {
            Text(verbatim: labelled("demo-mailbox-to", isolate(message.recipient)))
            Text(verbatim: labelled("demo-mailbox-kind", kindLabel(message.kind)))
            Text(verbatim: labelled("demo-mailbox-time", time(message.createdAt)))
            MbHairline()
            Text(verbatim: message.body)
                .mbText(theme.type.body).foregroundStyle(theme.colors.fg)
                .textSelection(.enabled)
        }
        .mbText(theme.type.small).foregroundStyle(theme.colors.fg2)
        .fixedSize(horizontal: false, vertical: true)
        .padding(.horizontal, Tokens.Space.s4)
        .padding(.vertical, Tokens.Space.s2)
    }

    private func labelled(_ id: String, _ value: String) -> String {
        "\(l10n.t(id)): \(value)"
    }

    private func time(_ timestamp: String) -> String {
        let text = formatMoment(
            timestamp, zone: timezone, language: l10n.language.rawValue, monthNames: monthNames, digits: digits
        )
        return text == timestamp ? l10n.t("demo-mailbox-time-unavailable") : text
    }

    private func kindLabel(_ kind: String) -> String {
        switch kind {
        case "invitation": l10n.t("demo-mailbox-kind-invitation")
        case "sign_in_code": l10n.t("demo-mailbox-kind-sign-in-code")
        case "inbox_push": l10n.t("demo-mailbox-kind-inbox-push")
        case "inbox_email": l10n.t("demo-mailbox-kind-inbox-email")
        default: l10n.t("demo-mailbox-message")
        }
    }

    private func text(of message: DemoMessage) -> String {
        switch message {
        case .fluent(let id): l10n.t(id)
        case .sentence(let sentence): sentence
        }
    }
}
#endif
