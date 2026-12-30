import SwiftUI

// The sender's drafts as a data view (046 T018): a folder of the inbox list and the page of its own.
// Several can be published together, after a confirmation that names each one and whom it reaches.

/// One bulk publish: every chosen draft is previewed, then those ready are published one by one.
@MainActor
struct DraftsPublisher {
    /// The most drafts of one bulk publish, as on the web.
    static let most = 10

    struct Ready: Identifiable {
        let id: String
        let label: String
        /// Nil when the draft cannot be sent as it is: no preview, nobody to receive it (FR-037), or a pupil nobody would reach (FR-030).
        let preview: InboxSchemas.Preview?
        /// Made once per review, so that a lost answer is retried safely.
        let key: String
    }

    let service: any InboxService
    let recovery: DraftRecovery
    var onFailure: @MainActor (APIError) -> Void = { _ in }

    func review(_ drafts: [(id: String, label: String)]) async -> [Ready] {
        var all: [Ready] = []
        for draft in drafts.prefix(Self.most) {
            var preview: InboxSchemas.Preview?
            do throws(APIError) {
                let found = try await service.preview(draft: draft.id)
                if found.recipientCount > 0, !(found.pupils ?? []).contains(where: \.flagged) { preview = found }
            } catch {
                onFailure(error)
            }
            all.append(Ready(id: draft.id, label: draft.label, preview: preview, key: InboxActions.commandKey()))
        }
        return all
    }

    /// A draft that changed since, or whose audience did, stays a draft.
    func publish(_ reviewed: [Ready]) async -> (sent: Int, total: Int) {
        var sent = 0, total = 0
        for draft in reviewed {
            guard let preview = draft.preview else { continue }
            total += 1
            do throws(APIError) {
                let ref = try await service.publish(
                    draft: draft.id,
                    InboxSchemas.Publish(draftRevision: preview.draftRevision, audienceDigest: preview.audienceDigest),
                    key: draft.key
                )
                recovery.clear(routeId: draft.id)
                if recovery.load(routeId: nil)?.noticeId == ref.id || recovery.load(routeId: nil)?.noticeId == draft.id {
                    recovery.clear(routeId: nil)
                }
                sent += 1
            } catch {
                onFailure(error)
            }
        }
        return (sent, total)
    }
}

struct DraftsList: View {
    struct Item: Decodable, Sendable {
        let id: String
        let label: String
        let audience: String
    }

    private struct Chosen {
        let drafts: [(id: String, label: String)]
        /// Leaves the selection and reads the list again.
        let done: () -> Void
    }

    let env: InboxEnv
    /// Bumped by the list after a change of the app's own; loads again in place.
    var refresh = 0
    /// The page of its own offers a new draft above the list.
    var newDraft = false
    let onOpen: (String?) -> Void

    @State private var chosen: Chosen?
    /// Nil while the chosen drafts are being checked.
    @State private var reviewed: [DraftsPublisher.Ready]?
    @State private var publishing = false
    @State private var result: (sent: Int, total: Int)?

    @Environment(\.l10n) private var l10n
    @Environment(\.schoolDigits) private var digits

    private var publisher: DraftsPublisher {
        DraftsPublisher(service: env.service, recovery: env.recovery, onFailure: env.onFailure)
    }

    var body: some View {
        QueueView<Item>(
            source: env.queue, path: "/inbox/drafts/rows",
            views: [], filters: [("group", l10n.t("ui-col-group"))],
            searchLabel: l10n.t("inbox-drafts-search"), emptyText: l10n.t("inbox-no-drafts"),
            printName: l10n.t("inbox-drafts"),
            onOpen: { onOpen($0.id) },
            header: { _ in header },
            refresh: refresh,
            confirmBulk: (MbDataAction(label: l10n.t("inbox-drafts-publish"), icon: "send"), { items, done in
                review(Chosen(drafts: items.map { ($0.id, $0.label) }, done: done))
            }),
            row: { item, _ in
                (item.id, MbDataRow(
                    id: item.id, title: item.label, second: item.audience,
                    menu: [MbDataAction(label: l10n.t("inbox-drafts-open"), icon: "pencil") { onOpen(item.id) }]
                ))
            }
        )
        .mbBottomSheet(isPresented: confirming, title: l10n.t("inbox-drafts-confirm-title")) {
            confirmation
        } footer: {
            MbButton(
                l10n.t("inbox-publish"), size: .wide, loading: publishing,
                enabled: reviewed?.contains { $0.preview != nil } ?? false
            ) { publish() }
        }
    }

    private var header: AnyView? {
        guard newDraft || result != nil else { return nil }
        return AnyView(VStack(spacing: Tokens.Space.s2) {
            if newDraft { InboxButton(l10n.t("inbox-new-draft")) { onOpen(nil) } }
            if let result {
                MbBanner(
                    kind: result.sent == result.total ? .success : .warning,
                    text: l10n.t("inbox-drafts-sent", digits.format(result.sent), digits.format(result.total))
                )
            }
        }.padding(.vertical, Tokens.Space.s2))
    }

    private var confirming: Binding<Bool> {
        Binding(get: { chosen != nil }, set: { if !$0 { chosen = nil } })
    }

    @ViewBuilder private var confirmation: some View {
        if let reviewed {
            VStack(spacing: 0) {
                ForEach(reviewed) { draft in
                    MbListRow(
                        primary: draft.label,
                        secondary: draft.preview.map { l10n.t("inbox-preview-count", digits.format($0.recipientCount)) }
                            ?? l10n.t("inbox-drafts-not-ready")
                    )
                }
            }
        } else {
            MbSkeleton().padding(Tokens.Space.s4)
        }
    }

    private func review(_ next: Chosen) {
        chosen = next
        reviewed = nil
        result = nil
        Task { reviewed = await publisher.review(next.drafts) }
    }

    private func publish() {
        guard !publishing, let reviewed, let done = chosen?.done else { return }
        publishing = true
        TelemetryHub.current.action("send")
        Task {
            result = await publisher.publish(reviewed)
            publishing = false
            chosen = nil
            done()
        }
    }
}
