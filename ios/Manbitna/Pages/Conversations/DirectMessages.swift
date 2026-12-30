import SwiftUI
import Conversations031

/// A person to write to, or to call while they have not joined.
struct RecipientRow: View {
    let person: ConvRecipient
    let onPick: () -> Void

    @Environment(\.l10n) private var l10n
    @Environment(\.openURL) private var openURL

    /// Teachers know pupils, not parents (054 FR-022).
    private var detail: String? {
        let pupils = person.pupils ?? []
        if pupils.isEmpty { return person._as == .staff ? person.role.map { roleTitle($0, formOfAddress: person.formOfAddress, l10n) } : nil }
        let names = pupils.map { [$0.name, $0.className].compactMap { $0 }.joined(separator: " · ") }
        return l10n.t("inbox-thread-guardian-of", names.joined(separator: "، "))
    }

    var body: some View {
        MbListRow(
            primary: person.name,
            secondary: person.joined ? detail : l10n.t("conversations-direct-not-joined"),
            trailingIsAction: person.phone != nil,
            onTap: person.joined ? onPick : nil,
            leading: { EmptyView() },
            trailing: {
                if let url = SchoolContact.dialURL(person.phone) {
                    MbButton(l10n.t("conversations-direct-call"), variant: .secondary) { openURL(url) }
                }
            }
        )
    }
}

/// 054: everyone the person may write to; someone who has not joined is listed with their number.
struct RecipientSheet: View {
    @Bindable var model: ConversationsModel
    let onOpen: (String) -> Void
    /// 054 FR-022: what can be made, listed above the people while nothing is typed.
    var create = AnyView(EmptyView())

    @State private var query = ""
    @State private var notJoined = false
    @Environment(\.mbTheme) private var theme
    @Environment(\.l10n) private var l10n

    var body: some View {
        NavigationStack {
            ScrollView {
                LazyVStack(spacing: 0) {
                    MbTextField(label: l10n.t("conversations-direct-search"), text: $query)
                        .padding(Tokens.Space.s4)
                    if notJoined {
                        MbBanner(kind: .info, text: l10n.t("conversations-direct-not-joined-error"))
                            .padding(.horizontal, Tokens.Space.s4)
                    }
                    if query.isEmpty { create }
                    let people = model.recipients?.items ?? []
                    if model.recipients != nil && people.isEmpty {
                        MbEmptyState(text: l10n.t("conversations-direct-none"), icon: "search")
                    }
                    section("conversations-direct-staff", people.filter { $0._as == .staff })
                    section("conversations-direct-guardians", people.filter { $0._as == .guardian })
                    if model.recipients?.hasMore == true {
                        Text(verbatim: l10n.t("conversations-direct-more"))
                            .mbText(theme.type.caption)
                            .foregroundStyle(theme.colors.fg2)
                            .padding(Tokens.Space.s4)
                    }
                }
            }
            .background(theme.colors.bg)
            .navigationTitle(l10n.t("conversations-new-title"))
            .navigationBarTitleDisplayMode(.inline)
        }
        .task(id: query) {
            if !query.isEmpty { try? await Task.sleep(nanoseconds: 250_000_000) }
            guard !Task.isCancelled else { return }
            await model.loadRecipients(query.trimmingCharacters(in: .whitespacesAndNewlines))
        }
    }

    @ViewBuilder
    private func section(_ header: String, _ people: [ConvRecipient]) -> some View {
        if !people.isEmpty {
            MbSectionHeader(text: l10n.t(header))
            ForEach(people, id: \.personId) { person in
                RecipientRow(person: person) { pick(person) }
            }
        }
    }

    private func pick(_ person: ConvRecipient) {
        Task {
            if let id = await model.openDirect(person) { onOpen(id) } else { notJoined = true }
        }
    }
}

/// 054: the director's and administrators' list of reported private conversations. Reading one needs a reason.
struct DirectReportsSheet: View {
    @Bindable var model: ConversationsModel

    @State private var open: ConvDirectReport?
    @State private var reason = ""
    @State private var closed = false
    @WrittenDates private var dates
    @Environment(\.mbTheme) private var theme
    @Environment(\.l10n) private var l10n

    var body: some View {
        NavigationStack {
            ScrollView {
                LazyVStack(alignment: .leading, spacing: 0) {
                    if closed {
                        MbBanner(kind: .info, text: l10n.t("conversations-direct-report-closed"))
                            .padding(Tokens.Space.s4)
                    }
                    if let error = model.lastError, !error.isEmpty {
                        MbBanner(kind: .error, text: error).padding(Tokens.Space.s4)
                    }
                    if let report = open { detail(report) } else { list }
                }
            }
            .background(theme.colors.bg)
            .navigationTitle(l10n.t("conversations-direct-reports"))
            .navigationBarTitleDisplayMode(.inline)
        }
    }

    @ViewBuilder
    private var list: some View {
        if model.reports.isEmpty {
            MbEmptyState(text: l10n.t("conversations-direct-reports-empty"), icon: "lock")
        }
        ForEach(model.reports, id: \.id) { report in
            MbListRow(
                primary: report.participants,
                secondary: "\(report.reason) · \(dates.moment(report.createdAt))",
                onTap: { open = report; reason = ""; closed = false; model.reviewed = nil },
                leading: { EmptyView() }, trailing: { MbChevron() }
            )
        }
    }

    @ViewBuilder
    private func detail(_ report: ConvDirectReport) -> some View {
        MbListRow(primary: report.participants, secondary: report.reason, leading: { EmptyView() }, trailing: { EmptyView() })
        if let posts = model.reviewed {
            MbSectionHeader(text: l10n.t("conversations-direct-review-upto"))
            ForEach(posts, id: \.id) { post in
                MbListRow(
                    primary: post.authorLabel,
                    below: AnyView(
                        Text(verbatim: post.body).mbText(theme.type.body).foregroundStyle(theme.colors.fg)
                            .frame(maxWidth: .infinity, alignment: .leading)
                    ),
                    leading: { EmptyView() },
                    trailing: { EmptyView() }
                )
            }
        } else {
            VStack(alignment: .leading, spacing: Tokens.Space.s3) {
                Text(verbatim: l10n.t("conversations-direct-review-warning"))
                    .mbText(theme.type.caption)
                    .foregroundStyle(theme.colors.fg2)
                MbTextField(label: l10n.t("conversations-direct-review-reason"), text: $reason)
                MbButton(l10n.t("conversations-direct-review"),
                    enabled: !reason.trimmingCharacters(in: .whitespacesAndNewlines).isEmpty
                ) {
                    Task { await model.review(conversationId: report.conversationId, reason: reason) }
                }
            }
            .padding(Tokens.Space.s4)
        }
        MbButtonRow {
            MbButton(l10n.t("conversations-direct-report-dismissed"), variant: .secondary, size: .wide) {
                close(report, reviewed: false)
            }
            MbButton(l10n.t("conversations-direct-report-reviewed"), size: .wide) { close(report, reviewed: true) }
        }
        .padding(Tokens.Space.s4)
    }

    private func close(_ report: ConvDirectReport, reviewed: Bool) {
        Task {
            if await model.closeReport(report.id, reviewed: reviewed) {
                open = nil
                closed = true
            }
        }
    }
}
