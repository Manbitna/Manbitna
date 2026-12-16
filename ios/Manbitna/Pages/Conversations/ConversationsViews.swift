import SwiftUI
import Conversations031

@MainActor
enum ConversationsPages: PageArea {
    static func view(_ context: PageContext) -> AnyView? {
        guard let active = context.app.context else { return nil }
        let service = LiveConversationsService(
            client: context.app.api.conversations,
            membershipId: active.membershipId
        )
        switch context.route.page {
        case .Conversations:
            return AnyView(ConversationsListView(
                service: service,
                schoolId: active.schoolId,
                role: active.role,
                onOpen: { id in context.open(SchoolRoute(.ConversationDetail, id: id)) }
            ))
        case .ConversationDetail:
            guard let convId = context.route.id else { return nil }
            return AnyView(ConversationDetailView(
                service: service,
                schoolId: active.schoolId,
                role: active.role,
                conversationId: convId
            ))
        default:
            return nil
        }
    }
}

private struct ConversationsListView: View {
    @State private var model: ConversationsModel
    @State private var query = ""
    @State private var showPartnerConcept = false
    let onOpen: (String) -> Void

    init(service: any ConversationsService, schoolId: String, role: String, onOpen: @escaping (String) -> Void) {
        _model = State(initialValue: ConversationsModel(service: service, schoolId: schoolId, role: role))
        self.onOpen = onOpen
    }

    var body: some View {
        ScrollView {
            VStack(alignment: .leading, spacing: 12) {
                HStack(spacing: 8) {
                    filterButton("all", key: "conversations-filter-all")
                    filterButton("notice_discussion", key: "conversations-filter-notices")
                    filterButton("group_room", key: "conversations-filter-groups")
                }

                TextField(String(localized: "conversations-search-placeholder"), text: $query)
                    .textFieldStyle(.roundedBorder)
                    .onChange(of: query) { _, next in
                        Task { await model.search(next) }
                    }

                if showPartnerConcept {
                    VStack(alignment: .leading, spacing: 6) {
                        Text("conversations-partner-preview").font(.headline)
                        Text("conversations-partner-step1-body").font(.footnote)
                        Text("conversations-partner-step2-body").font(.footnote)
                        Text("conversations-partner-step3-body").font(.footnote)
                        Text("conversations-partner-unavailable").font(.caption).foregroundStyle(.secondary)
                    }
                    .padding()
                    .background(.regularMaterial, in: RoundedRectangle(cornerRadius: 12))
                }

                if !query.trimmingCharacters(in: .whitespacesAndNewlines).isEmpty {
                    ForEach(model.searchHits, id: \.postId) { hit in
                        Button { onOpen(hit.conversationId) } label: {
                            VStack(alignment: .leading, spacing: 4) {
                                Text(hit.conversationName).font(.headline)
                                Text("\(hit.authorLabel) · \(hit.excerpt)").font(.subheadline).foregroundStyle(.secondary)
                            }
                            .frame(maxWidth: .infinity, alignment: .leading)
                            .padding()
                            .background(.regularMaterial, in: RoundedRectangle(cornerRadius: 12))
                        }
                        .buttonStyle(.plain)
                    }
                } else if model.items.isEmpty {
                    Text("conversations-empty").foregroundStyle(.secondary).padding(.top, 24)
                } else {
                    ForEach(model.items, id: \.id) { item in
                        Button { onOpen(item.id) } label: {
                            VStack(alignment: .leading, spacing: 4) {
                                HStack {
                                    Text(item.name).font(.headline)
                                    Spacer()
                                    if item.unreadCount > 0 {
                                        Text("\(item.unreadCount)").font(.caption.bold())
                                    }
                                }
                                if let excerpt = item.latestExcerpt, !excerpt.isEmpty {
                                    Text(excerpt).font(.subheadline).foregroundStyle(.secondary).lineLimit(1)
                                }
                            }
                            .frame(maxWidth: .infinity, alignment: .leading)
                            .padding()
                            .background(.regularMaterial, in: RoundedRectangle(cornerRadius: 12))
                        }
                        .buttonStyle(.plain)
                    }
                }

                HStack {
                    Button(String(localized: "conversations-refresh")) {
                        Task { await model.loadList() }
                    }
                    Spacer()
                    Button(String(localized: "conversations-partner-preview")) {
                        showPartnerConcept.toggle()
                    }
                }
                .padding(.top, 8)
            }
            .padding()
        }
        .task { await model.loadList() }
    }

    private func filterButton(_ kind: String, key: LocalizedStringKey) -> some View {
        Button {
            Task { await model.loadList(kind: kind) }
        } label: {
            Text(key)
                .font(.subheadline)
                .padding(.horizontal, 10)
                .padding(.vertical, 6)
                .background(model.filterKind == kind ? Color.accentColor.opacity(0.2) : Color.secondary.opacity(0.1), in: Capsule())
        }
        .buttonStyle(.plain)
    }
}

private struct ConversationDetailView: View {
    @State private var model: ConversationsModel
    @State private var draft = ""
    @State private var replyTargetId: String?
    let conversationId: String

    init(service: any ConversationsService, schoolId: String, role: String, conversationId: String) {
        _model = State(initialValue: ConversationsModel(service: service, schoolId: schoolId, role: role))
        self.conversationId = conversationId
    }

    var body: some View {
        VStack(spacing: 0) {
            if model.accessDenied {
                Text("conversations-error-denied").foregroundStyle(.secondary).padding()
            } else {
                ScrollView {
                    VStack(alignment: .leading, spacing: 12) {
                        if let summary = model.activeSummary {
                            HStack {
                                Text(summary.name).font(.title3.bold())
                                Spacer()
                                Button(String(localized: "conversations-refresh")) {
                                    Task { await model.sync(conversationId: conversationId) }
                                }
                                if summary.kind == .groupRoom {
                                    Button(summary.muted ? String(localized: "conversations-unmute") : String(localized: "conversations-mute")) {
                                        Task { await model.toggleMute(conversationId: conversationId) }
                                    }
                                }
                            }
                            if summary.includesGuardians {
                                Text("conversations-guardian-warning").font(.caption).foregroundStyle(.secondary)
                            }
                            if let pin = summary.pinnedText {
                                Text(pin).font(.footnote).padding(8).background(.regularMaterial, in: RoundedRectangle(cornerRadius: 8))
                            }
                        }

                        ForEach(model.posts, id: \.id) { post in
                            VStack(alignment: .leading, spacing: 6) {
                                HStack {
                                    Text(post.authorLabel).font(.subheadline.bold())
                                    if post.isOfficialAnswer {
                                        Text("conversations-official-answer").font(.caption.bold()).foregroundStyle(.tint)
                                    }
                                }
                                if let q = post.quotedPost {
                                    Text("❝ \(q.authorLabel): \(q.body)").font(.caption).foregroundStyle(.secondary)
                                }
                                Text(post.body).font(.body)
                                if let opts = post.pollOptions, !opts.isEmpty {
                                    ForEach(opts, id: \.id) { opt in
                                        Button("\(opt.label) (\(opt.votes))") {
                                            Task {
                                                await model.vote(
                                                    conversationId: conversationId,
                                                    postId: post.id,
                                                    voteKind: "poll",
                                                    active: true,
                                                    pollOptionId: opt.id
                                                )
                                            }
                                        }
                                        .buttonStyle(.bordered)
                                    }
                                }
                                HStack(spacing: 12) {
                                    if model.activeSummary?.kind == .noticeDiscussion && post.kind == .question {
                                        Button("\(String(localized: "conversations-useful")) · \(post.usefulCount)") {
                                            Task {
                                                await model.vote(
                                                    conversationId: conversationId,
                                                    postId: post.id,
                                                    voteKind: "useful",
                                                    active: !post.usefulVoted
                                                )
                                            }
                                        }
                                    } else if model.activeSummary?.kind == .groupRoom {
                                        Button("\(String(localized: "conversations-like")) · \(post.likeCount)") {
                                            Task {
                                                await model.vote(
                                                    conversationId: conversationId,
                                                    postId: post.id,
                                                    voteKind: "like",
                                                    active: !post.liked
                                                )
                                            }
                                        }
                                    }
                                    if model.activeSummary?.canPost == true {
                                        Button(String(localized: "conversations-reply")) {
                                            replyTargetId = post.id
                                        }
                                    }
                                }
                                .font(.caption)
                            }
                            .frame(maxWidth: .infinity, alignment: .leading)
                            .padding()
                            .background(.regularMaterial, in: RoundedRectangle(cornerRadius: 12))
                        }

                        ForEach(model.pendingSends) { pending in
                            HStack {
                                Text(pending.text).foregroundStyle(.secondary)
                                Spacer()
                                if pending.failed {
                                    Button(String(localized: "conversations-retry")) {
                                        Task { await model.retryPending(clientId: pending.clientId) }
                                    }
                                } else {
                                    Text("conversations-pending").font(.caption)
                                }
                            }
                            .padding()
                        }
                    }
                    .padding()
                }

                if model.activeSummary?.canPost == true {
                    VStack(alignment: .leading, spacing: 6) {
                        if model.activeSummary?.kind == .noticeDiscussion {
                            Text("conversations-public-warning").font(.caption).foregroundStyle(.secondary)
                        }
                        HStack {
                            TextField(String(localized: "conversations-placeholder-chat"), text: $draft)
                                .textFieldStyle(.roundedBorder)
                                .onChange(of: draft) { _, next in
                                    model.setDraft(next, for: conversationId, visibility: "public", targetId: replyTargetId ?? "root")
                                }
                            Button(String(localized: "conversations-send-chat")) {
                                let text = draft
                                let parent = model.activeSummary?.kind == .noticeDiscussion ? replyTargetId : nil
                                let quote = model.activeSummary?.kind == .groupRoom ? replyTargetId : nil
                                draft = ""
                                replyTargetId = nil
                                Task {
                                    await model.sendPost(
                                        conversationId: conversationId,
                                        visibility: "public",
                                        text: text,
                                        parentPostId: parent,
                                        quotedPostId: quote
                                    )
                                }
                            }
                            .buttonStyle(.borderedProminent)
                        }
                    }
                    .padding()
                }
            }
        }
        .task {
            draft = model.draft(for: conversationId, visibility: "public")
            await model.sync(conversationId: conversationId, fullReload: true)
        }
    }
}
