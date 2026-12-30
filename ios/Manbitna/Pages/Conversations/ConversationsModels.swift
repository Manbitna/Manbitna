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
    var pollOptions: [String]?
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

    func voteReturning(
        conversationId: String,
        postId: String,
        clientId: String,
        voteKind: String,
        active: Bool,
        pollOptionId: String?
    ) async throws(APIError) -> ConvWire.VoteResponse?
    func options() async throws(APIError) -> ConvWire.ConversationOptions?
    func previewRoom(segments: [ConvWire.SegmentInput], moderatorMembershipId: String?) async throws(APIError) -> ConvWire.RoomPreviewResponse?
    func createRoom(
        clientId: String,
        name: String,
        purpose: String,
        segments: [ConvWire.SegmentInput],
        previewToken: String,
        moderatorMembershipId: String?
    ) async throws(APIError) -> ConvWire.ConversationSummary?
    func report(conversationId: String, clientId: String, postId: String, reason: String) async throws(APIError)
    func action(
        conversationId: String,
        clientId: String,
        action: String,
        reason: String,
        targetPostId: String?,
        correctionText: String?
    ) async throws(APIError) -> ConvWire.ConversationSummary?
    func updateSettings(
        clientId: String,
        groupChatEnabled: Bool,
        noticeDiscussionsEnabled: Bool,
        reason: String
    ) async throws(APIError) -> ConvWire.ConversationSettings?
    func liveRequest() async -> URLRequest?
    func messages(kind: String, only: String?, before: Date?) async throws(APIError) -> ConvPage?
    func searchMessages(query: String) async throws(APIError) -> ConvFound?
    func recipients(query: String) async throws(APIError) -> ConvRecipients?
    /// The conversation to open, or nil when the person has not joined yet.
    func openDirect(personId: String, audience: ConvRecipient.AsPayload) async throws(APIError) -> String?
    /// 054 FR-014: which of these people, staff or guardian records may be written to.
    func writable(ids: [String]) async throws(APIError) -> [ConvRecipient]
    func directReports() async throws(APIError) -> [ConvDirectReport]
    func closeDirectReport(reportId: String, reviewed: Bool) async throws(APIError)
    func reviewDirect(conversationId: String, reason: String, key: String) async throws(APIError) -> [ConvWire.ConversationPost]
}

typealias ConvRecipients = Operations.ListMessageRecipients.Output.Ok.Body.JsonPayload
typealias ConvRecipient = ConvWire.MessageRecipient
typealias ConvPage = Operations.ListAllMessages.Output.Ok.Body.JsonPayload
typealias ConvFound = Operations.SearchAllMessages.Output.Ok.Body.JsonPayload

/// 054: one row of the list: a conversation, or an older private thread.
enum ConvRow: Identifiable, Equatable {
    case conversation(ConvWire.ConversationSummary)
    case thread(ConvWire.MessageItem.ThreadPayload)

    var id: String {
        switch self {
        case .conversation(let c): c.id
        case .thread(let t): t.id
        }
    }

    init?(_ item: ConvWire.MessageItem) {
        if let c = item.conversation { self = .conversation(c) }
        else if let t = item.thread { self = .thread(t) }
        else { return nil }
    }
}

typealias ConvDirectReport = Operations.ListDirectReports.Output.Ok.Body.JsonPayload.ItemsPayloadPayload

extension ConvRow {
    /// What the Messages badge counts (054 FR-020).
    var reading: (muted: Bool, unread: Int) {
        switch self {
        case .conversation(let c): (c.muted, Int(c.unreadCount))
        case .thread(let t): (false, Int(t.unreadCount ?? 0))
        }
    }
}

extension ConvWire.ConversationSummary {
    var isDirect: Bool { kind == .direct }
    /// A direct conversation is titled with the other person's name.
    var title: String { peer?.name ?? name }
}

extension ConversationsService {
    func messages(kind: String, only: String?, before: Date?) async throws(APIError) -> ConvPage? { nil }
    func searchMessages(query: String) async throws(APIError) -> ConvFound? { nil }
    func recipients(query: String) async throws(APIError) -> ConvRecipients? { nil }
    func openDirect(personId: String, audience: ConvRecipient.AsPayload) async throws(APIError) -> String? { nil }
    func writable(ids: [String]) async throws(APIError) -> [ConvRecipient] { [] }
    func directReports() async throws(APIError) -> [ConvDirectReport] { [] }
    func closeDirectReport(reportId: String, reviewed: Bool) async throws(APIError) {}
    func reviewDirect(conversationId: String, reason: String, key: String) async throws(APIError) -> [ConvWire.ConversationPost] { [] }

    func voteReturning(
        conversationId: String,
        postId: String,
        clientId: String,
        voteKind: String,
        active: Bool,
        pollOptionId: String?
    ) async throws(APIError) -> ConvWire.VoteResponse? {
        try await vote(
            conversationId: conversationId,
            postId: postId,
            clientId: clientId,
            voteKind: voteKind,
            active: active,
            pollOptionId: pollOptionId
        )
        return nil
    }

    func options() async throws(APIError) -> ConvWire.ConversationOptions? { nil }
    func previewRoom(segments: [ConvWire.SegmentInput], moderatorMembershipId: String?) async throws(APIError) -> ConvWire.RoomPreviewResponse? { nil }
    func createRoom(
        clientId: String,
        name: String,
        purpose: String,
        segments: [ConvWire.SegmentInput],
        previewToken: String,
        moderatorMembershipId: String?
    ) async throws(APIError) -> ConvWire.ConversationSummary? { nil }
    func report(conversationId: String, clientId: String, postId: String, reason: String) async throws(APIError) {}
    func action(
        conversationId: String,
        clientId: String,
        action: String,
        reason: String,
        targetPostId: String?,
        correctionText: String?
    ) async throws(APIError) -> ConvWire.ConversationSummary? { nil }
    func updateSettings(
        clientId: String,
        groupChatEnabled: Bool,
        noticeDiscussionsEnabled: Bool,
        reason: String
    ) async throws(APIError) -> ConvWire.ConversationSettings? { nil }
    func liveRequest() async -> URLRequest? { nil }
}

struct LiveConversationsService: ConversationsService {
    let api: API
    let membershipId: String

    private var client: Conversations031.Client { api.conversations }

    func list(kind: String) async throws(APIError) -> ConvWire.ConversationListResponse {
        let (client, id) = (client, membershipId)
        return try await API.run {
            let parsedKind = Operations.ListConversations.Input.Query.KindPayload(rawValue: kind)
            return try await client.listConversations(
                path: .init(membershipId: id),
                query: .init(kind: parsedKind, includeDirect: true)
            ).ok.body.json
        }
    }

    func messages(kind: String, only: String?, before: Date?) async throws(APIError) -> ConvPage? {
        let (client, id) = (client, membershipId)
        return try await API.run {
            try await client.listAllMessages(
                path: .init(membershipId: id),
                query: .init(kind: .init(rawValue: kind), only: only.flatMap { .init(rawValue: $0) }, before: before)
            ).ok.body.json
        }
    }

    func searchMessages(query: String) async throws(APIError) -> ConvFound? {
        let (client, id) = (client, membershipId)
        return try await API.run {
            try await client.searchAllMessages(path: .init(membershipId: id), query: .init(q: query)).ok.body.json
        }
    }

    func recipients(query: String) async throws(APIError) -> ConvRecipients? {
        let (client, id) = (client, membershipId)
        return try await API.run {
            try await client.listMessageRecipients(path: .init(membershipId: id), query: .init(q: query)).ok.body.json
        }
    }

    func writable(ids: [String]) async throws(APIError) -> [ConvRecipient] {
        let (client, id) = (client, membershipId)
        return try await API.run {
            try await client.listMessageRecipients(path: .init(membershipId: id), query: .init(ids: ids.joined(separator: ","))).ok.body.json.items
        }
    }

    func openDirect(personId: String, audience: ConvRecipient.AsPayload) async throws(APIError) -> String? {
        let (client, id) = (client, membershipId)
        return try await API.run {
            try await client.openDirectConversation(
                path: .init(membershipId: id),
                body: .json(.init(personId: personId, _as: audience == .guardian ? .guardian : .staff))
            ).ok.body.json.conversationId
        }
    }

    func directReports() async throws(APIError) -> [ConvDirectReport] {
        let (client, id) = (client, membershipId)
        return try await API.run {
            try await client.listDirectReports(path: .init(membershipId: id)).ok.body.json.items
        }
    }

    func closeDirectReport(reportId: String, reviewed: Bool) async throws(APIError) {
        let (client, id) = (client, membershipId)
        _ = try await API.run {
            try await client.closeDirectReport(
                path: .init(membershipId: id, reportId: reportId),
                body: .json(.init(status: reviewed ? .reviewed : .dismissed))
            ).ok
        }
    }

    func reviewDirect(conversationId: String, reason: String, key: String) async throws(APIError) -> [ConvWire.ConversationPost] {
        let (client, id) = (client, membershipId)
        return try await API.run {
            try await client.reviewDirectConversation(
                path: .init(membershipId: id, conversationId: conversationId),
                body: .json(.init(reason: reason, key: key))
            ).ok.body.json.posts
        }
    }

    func options() async throws(APIError) -> ConvWire.ConversationOptions? {
        let (client, id) = (client, membershipId)
        return try await API.run {
            try await client.getConversationOptions(path: .init(membershipId: id)).ok.body.json
        }
    }

    func previewRoom(segments: [ConvWire.SegmentInput], moderatorMembershipId: String?) async throws(APIError) -> ConvWire.RoomPreviewResponse? {
        let (client, id) = (client, membershipId)
        return try await API.run {
            try await client.previewConversationRoom(
                path: .init(membershipId: id),
                body: .json(.init(segments: segments, moderatorMembershipId: moderatorMembershipId))
            ).ok.body.json
        }
    }

    func createRoom(
        clientId: String,
        name: String,
        purpose: String,
        segments: [ConvWire.SegmentInput],
        previewToken: String,
        moderatorMembershipId: String?
    ) async throws(APIError) -> ConvWire.ConversationSummary? {
        let (client, id) = (client, membershipId)
        return try await API.run {
            try await client.createConversationRoom(
                path: .init(membershipId: id),
                body: .json(.init(
                    clientId: clientId,
                    name: name,
                    purpose: purpose,
                    segments: segments,
                    moderatorMembershipId: moderatorMembershipId,
                    previewToken: previewToken
                ))
            ).created.body.json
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
        _ = try await voteReturning(
            conversationId: conversationId,
            postId: postId,
            clientId: clientId,
            voteKind: voteKind,
            active: active,
            pollOptionId: pollOptionId
        )
    }

    func voteReturning(
        conversationId: String,
        postId: String,
        clientId: String,
        voteKind: String,
        active: Bool,
        pollOptionId: String?
    ) async throws(APIError) -> ConvWire.VoteResponse? {
        let (client, id) = (client, membershipId)
        return try await API.run {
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

    func report(conversationId: String, clientId: String, postId: String, reason: String) async throws(APIError) {
        let (client, id) = (client, membershipId)
        _ = try await API.run {
            try await client.reportConversationPost(
                path: .init(membershipId: id, conversationId: conversationId),
                body: .json(.init(clientId: clientId, postId: postId, reason: reason))
            ).created.body.json
        }
    }

    func action(
        conversationId: String,
        clientId: String,
        action: String,
        reason: String,
        targetPostId: String?,
        correctionText: String?
    ) async throws(APIError) -> ConvWire.ConversationSummary? {
        let (client, id) = (client, membershipId)
        return try await API.run {
            guard let parsed = ConvWire.ConversationActionRequest.ActionPayload(rawValue: action) else {
                throw APIError.transport(.unrecognized)
            }
            return try await client.performConversationAction(
                path: .init(membershipId: id, conversationId: conversationId),
                body: .json(.init(
                    clientId: clientId,
                    action: parsed,
                    targetPostId: targetPostId,
                    correctionText: correctionText,
                    reason: reason
                ))
            ).ok.body.json.conversation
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

    func updateSettings(
        clientId: String,
        groupChatEnabled: Bool,
        noticeDiscussionsEnabled: Bool,
        reason: String
    ) async throws(APIError) -> ConvWire.ConversationSettings? {
        let (client, id) = (client, membershipId)
        return try await API.run {
            try await client.updateConversationSettings(
                path: .init(membershipId: id),
                body: .json(.init(
                    clientId: clientId,
                    groupChatEnabled: groupChatEnabled,
                    noticeDiscussionsEnabled: noticeDiscussionsEnabled,
                    reason: reason
                ))
            ).ok.body.json
        }
    }

    func liveRequest() async -> URLRequest? {
        await api.conversationsLiveRequest(membershipId: membershipId)
    }
}

/// Formats concise relative timestamps using Manbitna's Fluent keys (`الآن`, `منذ 3 د`, `منذ 2 س`).
func relativeConversationTime(_ date: Date, l10n: L10n, now: Date = Date()) -> String {
    let seconds = max(0, Int(now.timeIntervalSince(date)))
    if seconds < 45 {
        return l10n.t("conversations-time-now")
    }
    if seconds < 60 {
        return l10n.t("conversations-time-secs", "\(seconds)")
    }
    let minutes = seconds / 60
    if minutes < 60 {
        return l10n.t("conversations-time-mins", "\(minutes)")
    }
    let hours = minutes / 60
    if hours < 24 {
        return l10n.t("conversations-time-hours", "\(hours)")
    }
    let days = hours / 24
    return l10n.t("conversations-time-days", "\(days)")
}

/// Returns up to 2 initials from an author or room display label for clean avatars.
func conversationInitials(from label: String) -> String {
    let parts = label
        .split(whereSeparator: { $0.isWhitespace || $0 == "·" || $0 == "-" })
        .filter { !$0.isEmpty }
    if parts.count >= 2, let a = parts[0].first, let b = parts[1].first {
        return "\(a)\(b)"
    }
    if let first = parts.first {
        return String(first.prefix(2))
    }
    return "؟"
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
    var settings: ConvWire.ConversationSettings?
    var options: ConvWire.ConversationOptions?
    var searchHits: [ConvWire.SearchHit] = []
    var rows: [ConvRow] = []
    var nextBefore: Date?
    /// "unread", "enquiries", "handover" or nil.
    var only: String?
    var hasEnquiries = false
    var hasHandover = false
    var searchRows: [ConvRow] = []
    var searchPeople: [ConvRecipient] = []
    var activeSummary: ConvWire.ConversationSummary?
    var posts: [ConvWire.ConversationPost] = []
    var cursor: String?
    var liveEnabled = false
    var isLiveConnected = false
    var isLoading = false
    var accessDenied = false
    var lastError: String?
    var pendingSends: [PendingConversationSend] = []
    private var drafts: [ConversationDraftKey: String] = [:]
    var recipients: ConvRecipients?
    var reports: [ConvDirectReport] = []
    var reviewed: [ConvWire.ConversationPost]?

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
        rows = []
        nextBefore = nil
        searchRows = []
        searchPeople = []
        recipients = nil
        reports = []
        reviewed = nil
        activeSummary = nil
        posts = []
        cursor = nil
        pendingSends = []
        drafts.removeAll()
    }

    func loadList(kind: String? = nil, silent: Bool = false) async {
        if let kind { filterKind = kind }
        if !silent {
            isLoading = rows.isEmpty
            lastError = nil
        }
        defer { isLoading = false }
        do {
            let res = try await service.list(kind: "all")
            items = res.items
            settings = res.settings
            liveEnabled = res.liveEnabled
            if let page = try await service.messages(kind: filterKind, only: only, before: nil) {
                rows = page.items.compactMap(ConvRow.init)
                nextBefore = page.nextBefore
                hasEnquiries = page.filters.enquiries
                hasHandover = page.filters.handover
            } else {
                rows = res.items.map(ConvRow.conversation)
            }
            accessDenied = false
            lastError = nil
        } catch {
            handleFailure(error, silent: silent)
        }
    }

    /// 054 FR-018: choosing the filter in force takes it off.
    func filter(_ value: String) async {
        only = value == only ? nil : value
        await loadList()
    }

    func loadOlder() async {
        guard let before = nextBefore else { return }
        do throws(APIError) {
            guard let page = try await service.messages(kind: filterKind, only: only, before: before) else { return }
            rows += page.items.compactMap(ConvRow.init)
            nextBefore = page.nextBefore
        } catch {
            handleFailure(error)
        }
    }

    /// Students never write to people, and guardians only answer (054).
    var canWrite: Bool { ["director", "administrator", "finance_officer", "teacher"].contains(role) }

    func loadRecipients(_ query: String) async {
        do {
            recipients = try await service.recipients(query: query)
        } catch {
            lastError = friendlyMessage(error)
        }
    }

    /// The conversation with this person, or nil when they have not joined or the request was refused.
    func openDirect(_ person: ConvRecipient) async -> String? {
        do {
            return try await service.openDirect(personId: person.personId, audience: person._as)
        } catch {
            lastError = friendlyMessage(error)
            return nil
        }
    }

    /// Only the director and administrators have a report list.
    func loadReports() async {
        guard role == "director" || role == "administrator" else { return }
        reports = (try? await service.directReports()) ?? reports
    }

    func closeReport(_ reportId: String, reviewed handled: Bool) async -> Bool {
        do {
            try await service.closeDirectReport(reportId: reportId, reviewed: handled)
            reviewed = nil
            await loadReports()
            return true
        } catch {
            lastError = friendlyMessage(error)
            return false
        }
    }

    func review(conversationId: String, reason: String) async {
        do {
            reviewed = try await service.reviewDirect(conversationId: conversationId, reason: reason, key: newUuid())
        } catch {
            lastError = friendlyMessage(error)
        }
    }

    func loadOptions() async {
        do {
            options = try await service.options()
        } catch {
            // Non-organisers may get 403 or nil; treat as no room creation option.
        }
    }

    func previewRoom(segments: [ConvWire.SegmentInput], moderatorMembershipId: String? = nil) async -> ConvWire.RoomPreviewResponse? {
        lastError = nil
        do {
            return try await service.previewRoom(segments: segments, moderatorMembershipId: moderatorMembershipId)
        } catch {
            lastError = friendlyMessage(error)
            return nil
        }
    }

    func createRoom(
        name: String,
        purpose: String,
        segments: [ConvWire.SegmentInput],
        previewToken: String,
        moderatorMembershipId: String? = nil
    ) async -> ConvWire.ConversationSummary? {
        lastError = nil
        do {
            let created = try await service.createRoom(
                clientId: newUuid(),
                name: name,
                purpose: purpose,
                segments: segments,
                previewToken: previewToken,
                moderatorMembershipId: moderatorMembershipId
            )
            if created != nil {
                await loadList(silent: true)
            }
            return created
        } catch {
            lastError = friendlyMessage(error)
            return nil
        }
    }

    func updateSettings(groupChatEnabled: Bool, noticeDiscussionsEnabled: Bool, reason: String) async -> Bool {
        lastError = nil
        do {
            if let updated = try await service.updateSettings(
                clientId: newUuid(),
                groupChatEnabled: groupChatEnabled,
                noticeDiscussionsEnabled: noticeDiscussionsEnabled,
                reason: reason
            ) {
                settings = updated
                await loadOptions()
                await loadList(silent: true)
                return true
            }
            return false
        } catch {
            lastError = friendlyMessage(error)
            return false
        }
    }

    func search(_ query: String) async {
        let trimmed = query.trimmingCharacters(in: .whitespacesAndNewlines)
        guard !trimmed.isEmpty else {
            searchHits = []
            searchRows = []
            searchPeople = []
            return
        }
        do {
            if let found = try await service.searchMessages(query: trimmed) {
                searchRows = found.conversations.compactMap(ConvRow.init)
                searchPeople = found.people
                searchHits = found.posts
            } else {
                searchHits = try await service.search(query: trimmed).items
            }
        } catch {
            handleFailure(error)
        }
    }

    func sync(conversationId: String, fullReload: Bool = false, silent: Bool = false) async {
        if !silent { lastError = nil }
        let isInitial = activeSummary?.id != conversationId
        if isInitial && !silent { isLoading = true }
        defer { isLoading = false }
        let useCursor = (fullReload || isInitial) ? nil : cursor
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
            lastError = nil
            if let last = activeSummary?.lastPostPos, last > 0 {
                try? await service.updateMe(conversationId: conversationId, lastReadPos: last, muted: nil)
            }
        } catch {
            handleFailure(error, silent: silent)
        }
    }

    /// Runs the authenticated WebSocket live-refresh loop until the calling SwiftUI `.task` cancels.
    /// Follows `manbitna.live.v1`: server sends generic `"ready"` / `"refresh"` frames; client never sends frames.
    func runLiveLoop(conversationId: String?) async {
        var backoffSeconds: UInt64 = 1
        while !Task.isCancelled {
            guard let request = await service.liveRequest() else {
                isLiveConnected = false
                try? await Task.sleep(nanoseconds: 5_000_000_000)
                continue
            }
            let session = URLSession(configuration: .ephemeral)
            let ws = session.webSocketTask(with: request)
            ws.resume()
            do {
                while !Task.isCancelled {
                    let message = try await ws.receive()
                    backoffSeconds = 1
                    isLiveConnected = true
                    let text: String?
                    switch message {
                    case .string(let s): text = s
                    case .data(let d): text = String(data: d, encoding: .utf8)
                    @unknown default: text = nil
                    }
                    if let text, text.contains("refresh") {
                        if let conversationId {
                            await sync(conversationId: conversationId, fullReload: false, silent: true)
                        } else {
                            await loadList(silent: true)
                        }
                    }
                }
            } catch {
                isLiveConnected = false
            }
            ws.cancel(with: .goingAway, reason: nil)
            session.invalidateAndCancel()
            if Task.isCancelled { break }
            try? await Task.sleep(nanoseconds: backoffSeconds * 1_000_000_000)
            backoffSeconds = min(backoffSeconds * 2, 15)
        }
        isLiveConnected = false
    }

    func sendPost(
        conversationId: String,
        visibility: String,
        text: String,
        parentPostId: String? = nil,
        quotedPostId: String? = nil,
        pollOptions: [String]? = nil
    ) async {
        let trimmed = text.trimmingCharacters(in: .whitespacesAndNewlines)
        guard !trimmed.isEmpty else { return }
        TelemetryHub.current.action("send")
        let targetId = parentPostId ?? quotedPostId ?? "root"
        let scope = ConversationDraftKey(
            schoolId: schoolId, role: role, conversationId: conversationId, visibility: visibility, targetId: targetId
        )
        let pending = PendingConversationSend(
            clientId: newUuid(),
            scope: scope,
            text: trimmed,
            parentPostId: parentPostId,
            quotedPostId: quotedPostId,
            pollOptions: pollOptions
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
        guard var current = activeSummary else { return }
        let next = !current.muted
        current.muted = next
        activeSummary = current
        do {
            try await service.updateMe(conversationId: conversationId, lastReadPos: nil, muted: next)
        } catch {
            current.muted = !next
            activeSummary = current
            lastError = friendlyMessage(error)
        }
    }

    /// Updates likes, useful votes, and poll choices in place from `VoteResponse` (zero flicker, zero scroll shift).
    func vote(conversationId: String, postId: String, voteKind: String, active: Bool, pollOptionId: String? = nil) async {
        do {
            if let updated = try await service.voteReturning(
                conversationId: conversationId,
                postId: postId,
                clientId: newUuid(),
                voteKind: voteKind,
                active: active,
                pollOptionId: pollOptionId
            ) {
                if let idx = posts.firstIndex(where: { $0.id == updated.postId }) {
                    var post = posts[idx]
                    post.likeCount = updated.likeCount
                    post.liked = updated.liked
                    post.usefulCount = updated.usefulCount
                    post.usefulVoted = updated.usefulVoted
                    if let opts = updated.pollOptions {
                        post.pollOptions = opts
                    }
                    posts[idx] = post
                }
            } else {
                await sync(conversationId: conversationId, fullReload: true)
            }
        } catch {
            handleFailure(error)
        }
    }

    func report(conversationId: String, postId: String, reason: String) async -> Bool {
        let trimmed = reason.trimmingCharacters(in: .whitespacesAndNewlines)
        guard !trimmed.isEmpty else { return false }
        do {
            try await service.report(conversationId: conversationId, clientId: newUuid(), postId: postId, reason: trimmed)
            return true
        } catch {
            lastError = friendlyMessage(error)
            return false
        }
    }

    func moderate(
        conversationId: String,
        action: String,
        reason: String,
        targetPostId: String? = nil,
        correctionText: String? = nil
    ) async -> Bool {
        let trimmed = reason.trimmingCharacters(in: .whitespacesAndNewlines)
        guard !trimmed.isEmpty else { return false }
        do {
            if let updatedSummary = try await service.action(
                conversationId: conversationId,
                clientId: newUuid(),
                action: action,
                reason: trimmed,
                targetPostId: targetPostId,
                correctionText: correctionText
            ) {
                activeSummary = updatedSummary
            }
            await sync(conversationId: conversationId, fullReload: true)
            return true
        } catch {
            lastError = friendlyMessage(error)
            return false
        }
    }

    private func execute(_ pending: PendingConversationSend) async {
        do {
            let created = try await service.createPost(
                conversationId: pending.scope.conversationId,
                clientId: pending.clientId,
                text: pending.text,
                parentPostId: pending.parentPostId,
                quotedPostId: pending.quotedPostId,
                pollOptions: pending.pollOptions
            )
            pendingSends.removeAll { $0.clientId == pending.clientId }
            posts = merge(posts, [created])
        } catch {
            if isAccessLost(error) {
                handleFailure(error)
            } else if let idx = pendingSends.firstIndex(where: { $0.clientId == pending.clientId }) {
                pendingSends[idx].failed = true
                lastError = friendlyMessage(error)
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

    private func friendlyMessage(_ error: APIError) -> String? {
        switch error {
        case .problem(let p) where !p.title.isEmpty: return p.title
        default: return nil
        }
    }

    private func handleFailure(_ error: APIError, silent: Bool = false) {
        if Task.isCancelled { return }
        if isAccessLost(error) {
            accessDenied = true
            clearAllState()
            lastError = friendlyMessage(error)
            return
        }
        if !silent {
            lastError = friendlyMessage(error)
        }
    }
}
