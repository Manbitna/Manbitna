import Foundation
import Conversations031

typealias ConvWire = Conversations031.Components.Schemas

/// Isolates unsent drafts by school, role, conversation, visibility, and reply target (031 FR-003, FR-009).
struct ConversationDraftKey: Hashable, Sendable {
    var schoolId: String
    var role: String
    var conversationId: String
    var visibility: String
    var targetId: String = "root"
}

struct PendingConversationSend: Identifiable, Equatable, Sendable {
    var id: String { clientId }
    var clientId: String
    var scope: ConversationDraftKey
    var text: String
    var parentPostId: String?
    var quotedPostId: String?
    var failed: Bool = false
}

protocol ConversationsService: Sendable {
    func list(kind: String) async throws(APIError) -> ConvWire.ConversationListResponse
    func changes(conversationId: String, cursor: String?) async throws(APIError) -> ConvWire.ConversationChangesResponse
    func createPost(
        conversationId: String,
        clientId: String,
        text: String,
        parentPostId: String?,
        quotedPostId: String?,
        pollOptions: [String]?
    ) async throws(APIError) -> ConvWire.ConversationPost
    func updateMe(conversationId: String, lastReadPos: Int64?, muted: Bool?) async throws(APIError)
    func vote(
        conversationId: String,
        postId: String,
        clientId: String,
        voteKind: String,
        active: Bool,
        pollOptionId: String?
    ) async throws(APIError)
    func search(query: String) async throws(APIError) -> ConvWire.SearchResponse
}

struct LiveConversationsService: ConversationsService {
    let client: Conversations031.Client
    let membershipId: String

    func list(kind: String) async throws(APIError) -> ConvWire.ConversationListResponse {
        let (client, id) = (client, membershipId)
        return try await API.run {
            let parsedKind = Operations.ListConversations.Input.Query.KindPayload(rawValue: kind)
            return try await client.listConversations(
                path: .init(membershipId: id),
                query: .init(kind: parsedKind)
            ).ok.body.json
        }
    }

    func changes(conversationId: String, cursor: String?) async throws(APIError) -> ConvWire.ConversationChangesResponse {
        let (client, id) = (client, membershipId)
        return try await API.run {
            try await client.getConversationChanges(
                path: .init(membershipId: id, conversationId: conversationId),
                query: .init(cursor: cursor)
            ).ok.body.json
        }
    }

    func createPost(
        conversationId: String,
        clientId: String,
        text: String,
        parentPostId: String?,
        quotedPostId: String?,
        pollOptions: [String]?
    ) async throws(APIError) -> ConvWire.ConversationPost {
        let (client, id) = (client, membershipId)
        return try await API.run {
            try await client.createConversationPost(
                path: .init(membershipId: id, conversationId: conversationId),
                body: .json(.init(
                    clientId: clientId,
                    text: text,
                    parentPostId: parentPostId,
                    quotedPostId: quotedPostId,
                    pollOptions: pollOptions
                ))
            ).created.body.json
        }
    }

    func updateMe(conversationId: String, lastReadPos: Int64?, muted: Bool?) async throws(APIError) {
        let (client, id) = (client, membershipId)
        _ = try await API.run {
            try await client.updateConversationParticipation(
                path: .init(membershipId: id, conversationId: conversationId),
                body: .json(.init(lastReadPos: lastReadPos, muted: muted))
            ).ok.body.json
        }
    }

    func vote(
        conversationId: String,
        postId: String,
        clientId: String,
        voteKind: String,
        active: Bool,
        pollOptionId: String?
    ) async throws(APIError) {
        let (client, id) = (client, membershipId)
        _ = try await API.run {
            guard let kind = ConvWire.VoteRequest.VoteKindPayload(rawValue: voteKind) else {
                throw APIError.transport(.unrecognized)
            }
            return try await client.voteOnConversationPost(
                path: .init(membershipId: id, conversationId: conversationId, postId: postId),
                body: .json(.init(
                    clientId: clientId,
                    voteKind: kind,
                    active: active,
                    pollOptionId: pollOptionId
                ))
            ).ok.body.json
        }
    }

    func search(query: String) async throws(APIError) -> ConvWire.SearchResponse {
        let (client, id) = (client, membershipId)
        return try await API.run {
            try await client.searchConversations(
                path: .init(membershipId: id),
                query: .init(q: query)
            ).ok.body.json
        }
    }
}

@MainActor
@Observable
final class ConversationsModel {
    private let service: any ConversationsService
    let schoolId: String
    let role: String
    private let newUuid: () -> String

    var filterKind: String = "all"
    var items: [ConvWire.ConversationSummary] = []
    var searchHits: [ConvWire.SearchHit] = []
    var activeSummary: ConvWire.ConversationSummary?
    var posts: [ConvWire.ConversationPost] = []
    var cursor: String?
    var accessDenied = false
    var lastError: String?
    var pendingSends: [PendingConversationSend] = []
    private var drafts: [ConversationDraftKey: String] = [:]

    init(
        service: any ConversationsService,
        schoolId: String,
        role: String,
        newUuid: @escaping () -> String = { UUID().uuidString.lowercased() }
    ) {
        self.service = service
        self.schoolId = schoolId
        self.role = role
        self.newUuid = newUuid
    }

    func draft(for conversationId: String, visibility: String, targetId: String = "root") -> String {
        drafts[ConversationDraftKey(
            schoolId: schoolId, role: role, conversationId: conversationId, visibility: visibility, targetId: targetId
        )] ?? ""
    }

    func setDraft(_ text: String, for conversationId: String, visibility: String, targetId: String = "root") {
        let key = ConversationDraftKey(
            schoolId: schoolId, role: role, conversationId: conversationId, visibility: visibility, targetId: targetId
        )
        if text.isEmpty { drafts.removeValue(forKey: key) } else { drafts[key] = text }
    }

    func clearAllState() {
        items = []
        searchHits = []
        activeSummary = nil
        posts = []
        cursor = nil
        pendingSends = []
        drafts.removeAll()
    }

    func loadList(kind: String? = nil) async {
        if let kind { filterKind = kind }
        lastError = nil
        do {
            let res = try await service.list(kind: filterKind)
            items = res.items
            accessDenied = false
        } catch {
            handleFailure(error)
        }
    }

    func search(_ query: String) async {
        let trimmed = query.trimmingCharacters(in: .whitespacesAndNewlines)
        guard !trimmed.isEmpty else {
            searchHits = []
            return
        }
        do {
            searchHits = try await service.search(query: trimmed).items
        } catch {
            handleFailure(error)
        }
    }

    func sync(conversationId: String, fullReload: Bool = false) async {
        lastError = nil
        let useCursor = (fullReload || activeSummary?.id != conversationId) ? nil : cursor
        do {
            let res = try await service.changes(conversationId: conversationId, cursor: useCursor)
            if res.resetRequired {
                cursor = nil
                posts = []
                let fresh = try await service.changes(conversationId: conversationId, cursor: nil)
                activeSummary = fresh.conversation
                posts = fresh.posts.filter { !$0.hidden }
                cursor = fresh.nextCursor
            } else {
                activeSummary = res.conversation
                posts = useCursor == nil ? res.posts.filter { !$0.hidden } : merge(posts, res.posts)
                cursor = res.nextCursor
            }
            accessDenied = false
            if let last = activeSummary?.lastPostPos, last > 0 {
                try? await service.updateMe(conversationId: conversationId, lastReadPos: last, muted: nil)
            }
        } catch {
            handleFailure(error)
        }
    }

    func sendPost(
        conversationId: String,
        visibility: String,
        text: String,
        parentPostId: String? = nil,
        quotedPostId: String? = nil
    ) async {
        let trimmed = text.trimmingCharacters(in: .whitespacesAndNewlines)
        guard !trimmed.isEmpty else { return }
        let targetId = parentPostId ?? quotedPostId ?? "root"
        let scope = ConversationDraftKey(
            schoolId: schoolId, role: role, conversationId: conversationId, visibility: visibility, targetId: targetId
        )
        let pending = PendingConversationSend(
            clientId: newUuid(), scope: scope, text: trimmed, parentPostId: parentPostId, quotedPostId: quotedPostId
        )
        pendingSends.append(pending)
        drafts.removeValue(forKey: scope)
        await execute(pending)
    }

    func retryPending(clientId: String) async {
        guard let idx = pendingSends.firstIndex(where: { $0.clientId == clientId }) else { return }
        var target = pendingSends[idx]
        guard target.scope.schoolId == schoolId && target.scope.role == role else {
            pendingSends.remove(at: idx)
            return
        }
        target.failed = false
        pendingSends[idx] = target
        await execute(target)
    }

    func toggleMute(conversationId: String) async {
        guard let current = activeSummary else { return }
        let next = !current.muted
        try? await service.updateMe(conversationId: conversationId, lastReadPos: nil, muted: next)
        await sync(conversationId: conversationId, fullReload: true)
    }

    func vote(conversationId: String, postId: String, voteKind: String, active: Bool, pollOptionId: String? = nil) async {
        try? await service.vote(
            conversationId: conversationId,
            postId: postId,
            clientId: newUuid(),
            voteKind: voteKind,
            active: active,
            pollOptionId: pollOptionId
        )
        await sync(conversationId: conversationId, fullReload: true)
    }

    private func execute(_ pending: PendingConversationSend) async {
        do {
            let created = try await service.createPost(
                conversationId: pending.scope.conversationId,
                clientId: pending.clientId,
                text: pending.text,
                parentPostId: pending.parentPostId,
                quotedPostId: pending.quotedPostId,
                pollOptions: nil
            )
            pendingSends.removeAll { $0.clientId == pending.clientId }
            posts = merge(posts, [created])
        } catch {
            if isAccessLost(error) {
                handleFailure(error)
            } else if let idx = pendingSends.firstIndex(where: { $0.clientId == pending.clientId }) {
                pendingSends[idx].failed = true
                lastError = error.localizedDescription
            }
        }
    }

    private func merge(_ existing: [ConvWire.ConversationPost], _ incoming: [ConvWire.ConversationPost]) -> [ConvWire.ConversationPost] {
        var map = Dictionary(uniqueKeysWithValues: existing.map { ($0.id, $0) })
        for post in incoming {
            if post.hidden { map.removeValue(forKey: post.id) } else { map[post.id] = post }
        }
        return map.values.sorted { $0.postPos < $1.postPos }
    }

    private func isAccessLost(_ error: APIError) -> Bool {
        switch error {
        case .unauthenticated: true
        case .problem(let p): p.status == 401 || p.status == 403 || p.status == 404
        case .transport: false
        }
    }

    private func handleFailure(_ error: APIError) {
        if isAccessLost(error) {
            accessDenied = true
            clearAllState()
        }
        lastError = error.localizedDescription
    }
}
