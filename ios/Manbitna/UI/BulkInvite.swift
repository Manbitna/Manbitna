import Observation
import SwiftUI

/// 057 FR-010: whom a bulk invitation names. Pupils mean their current guardians.
enum InviteMany: Equatable, Sendable {
    case persons([String])
    case students([String])
}

/// The counts of a preview, or of what one call did; `remaining` is sent again as persons.
struct InviteManyResult: Equatable, Sendable {
    var invited = 0
    var queued = 0
    var noEmail = 0
    var alreadySent = 0
    var hasAccount = 0
    /// Of those invited, the ones with a relationship nobody verified: no notices before it is.
    var unverified = 0
    var remaining: [String] = []
}

protocol BulkInviteService: Sendable {
    func inviteMany(_ whom: InviteMany, preview: Bool) async throws(APIError) -> InviteManyResult
}

/// One bulk invitation (057 FR-010 to FR-012; Android `BulkInvite`): the summary first, then at most 50 people a call
/// until nobody remains.
@Observable @MainActor
final class BulkInvite: Identifiable {
    private(set) var summary: InviteManyResult?
    /// What the calls did so far, added up.
    private(set) var sent = InviteManyResult()
    private(set) var done = false
    private(set) var busy = false
    private(set) var failure: APIError?

    private let service: any BulkInviteService
    private let whom: @MainActor () async throws -> InviteMany
    /// What the next call names: the choice at first, then whoever the school says remains.
    private var next: InviteMany?

    init(service: any BulkInviteService, whom: @escaping @MainActor () async throws -> InviteMany) {
        self.service = service
        self.whom = whom
    }

    var toSend: Int { (summary?.invited ?? 0) + (summary?.queued ?? 0) }
    var started: Bool { sent != InviteManyResult() }
    var left: Int { max(0, toSend - sent.invited - sent.queued) }

    func preview() async {
        await attempt {
            let body = if let next { next } else { try await whom() }
            next = body
            summary = try await service.inviteMany(body, preview: true)
        }
    }

    /// Sends the rest. After a failure another press continues where it stopped; a call repeated invites nobody twice.
    func send() async {
        await attempt {
            while !done, let body = next {
                let answer = try await service.inviteMany(body, preview: false)
                sent.invited += answer.invited
                sent.queued += answer.queued
                sent.noEmail += answer.noEmail
                sent.alreadySent += answer.alreadySent
                sent.hasAccount += answer.hasAccount
                sent.unverified += answer.unverified
                // A school that answers with the same people again would keep the loop for ever.
                if answer.remaining.isEmpty || body == .persons(answer.remaining) { done = true } else { next = .persons(answer.remaining) }
            }
        }
    }

    private func attempt(_ work: () async throws -> Void) async {
        guard !busy else { return }
        busy = true
        failure = nil
        defer { busy = false }
        do {
            try await work()
        } catch {
            failure = (error as? StudentFailure)?.api ?? APIError.from(error)
        }
    }
}

struct BulkInviteSheet: View {
    let bulk: BulkInvite
    let onClose: () -> Void

    @Environment(\.l10n) private var l10n
    @Environment(\.mbTheme) private var theme
    @Environment(\.schoolDigits) private var digits
    @Environment(\.mbSheetSurface) private var surface

    var body: some View {
        MbBottomSheetSurface(
            title: l10n.t(bulk.done ? "invite-bulk-done" : "invite-bulk-title"), hasFooter: bulk.summary != nil, onHeight: surface.onHeight
        ) {
            VStack(alignment: .leading, spacing: Tokens.Space.s3) {
                if let failure = bulk.failure { MbBanner(kind: .error, text: failure.userMessage(l10n)) }
                if let summary = bulk.summary { counts(summary) } else if bulk.failure == nil { MbSkeleton() }
            }
            .padding(Tokens.Space.s4)
            .frame(maxWidth: .infinity, alignment: .leading)
        } footer: {
            if bulk.done || bulk.toSend == 0 {
                MbButton(l10n.t("action-close"), size: .wide, action: onClose)
            } else {
                MbSheetButtons(confirm: digits.format(l10n.t("invite-bulk-confirm", bulk.left)), loading: bulk.busy) { Task { await bulk.send() } }
            }
        }
        .interactiveDismissDisabled(bulk.busy)
        .task { if bulk.summary == nil { await bulk.preview() } }
    }

    private var sentence: String? {
        if bulk.done { return nil }
        if bulk.busy || bulk.started { return l10n.t("invite-bulk-sending") + " · " + l10n.t("invite-bulk-left") + " " + digits.format(bulk.left) }
        return l10n.t(bulk.toSend == 0 ? "invite-bulk-none" : "invite-bulk-intro")
    }

    @ViewBuilder private func counts(_ summary: InviteManyResult) -> some View {
        // The counts of the summary stay until the result replaces them.
        let shown = bulk.done ? bulk.sent : summary
        if let sentence { Text(verbatim: sentence).mbText(theme.type.body).foregroundStyle(theme.colors.fg) }
        MbDetails(rows: [
            (bulk.done ? "invite-bulk-sent" : "invite-bulk-now", shown.invited), ("invite-bulk-later", shown.queued),
            ("invite-bulk-no-email", shown.noEmail), ("invite-bulk-already", shown.alreadySent), ("invite-bulk-account", shown.hasAccount),
        ].filter { $0.1 > 0 }.map { MbDetailRow(label: l10n.t($0.0), value: digits.format($0.1)) })
        if shown.unverified > 0 { MbBanner(kind: .warning, text: digits.format(l10n.t("invite-bulk-unverified", shown.unverified))) }
    }
}
