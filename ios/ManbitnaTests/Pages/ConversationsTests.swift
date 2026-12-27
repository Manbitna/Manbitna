import Foundation
import Testing
import Conversations031
@testable import Manbitna

private actor FakeConversationsService: ConversationsService {
    func directReports() async throws(APIError) -> [ConvDirectReport] {
        [.init(id: "r1", conversationId: "c1", participants: "participants", reason: "reason", createdAt: Date())]
    }

    var failNextSend = false
    var failNextSync404 = false
    var forceResetOnce = false
    var receivedClientIds: [String] = []

    func setFailNextSend(_ v: Bool) { failNextSend = v }
    func setFailNextSync404(_ v: Bool) { failNextSync404 = v }
    func setForceResetOnce(_ v: Bool) { forceResetOnce = v }
    func clientIds() -> [String] { receivedClientIds }

    private var summary: ConvWire.ConversationSummary {
        .init(
            id: "conv-1",
            kind: .groupRoom,
            name: "فريق الرحلة",
            purpose: "تنظيم",
            state: .active,
            memberCount: 4,
            unreadCount: 0,
            muted: false,
            canPost: true,
            canModerate: true,
            isPublisher: true,
            includesGuardians: false,
            lastPostPos: 1,
            lastChangePos: 1,
            updatedAt: Date()
        )
    }

    func list(kind: String) async throws(APIError) -> ConvWire.ConversationListResponse {
        .init(
            items: [summary],
            settings: .init(groupChatEnabled: true, noticeDiscussionsEnabled: true, canManage: true),
            liveEnabled: true
        )
    }

    func changes(conversationId: String, cursor: String?) async throws(APIError) -> ConvWire.ConversationChangesResponse {
        if failNextSync404 {
            throw APIError.problem(APIProblem(status: 404, code: "not_found", title: "Not found", errors: nil))
        }
        if forceResetOnce && cursor != nil {
            forceResetOnce = false
            return .init(conversation: summary, posts: [], changes: [], hasMore: false, resetRequired: true)
        }
        return .init(
            conversation: summary,
            posts: [
                .init(
                    id: "p-1", conversationId: conversationId, postPos: 1, kind: .message,
                    authorLabel: "سلمى مراد", authorRole: "teacher", isOwn: true,
                    isOfficialAnswer: false, body: "السلام عليكم",
                    usefulCount: 0, usefulVoted: false, likeCount: 0, liked: false,
                    hidden: false, createdAt: Date()
                ),
            ],
            changes: [],
            nextCursor: "c1.fresh",
            hasMore: false,
            resetRequired: false
        )
    }

    func createPost(
        conversationId: String, clientId: String, text: String,
        parentPostId: String?, quotedPostId: String?, pollOptions: [String]?
    ) async throws(APIError) -> ConvWire.ConversationPost {
        receivedClientIds.append(clientId)
        if failNextSend {
            failNextSend = false
            throw APIError.transport(.offline)
        }
        return .init(
            id: "p-2", conversationId: conversationId, postPos: 2, kind: .message,
            authorLabel: "سلمى مراد", authorRole: "teacher", isOwn: true,
            isOfficialAnswer: false, body: text,
            usefulCount: 0, usefulVoted: false, likeCount: 0, liked: false,
            hidden: false, createdAt: Date()
        )
    }

    func updateMe(conversationId: String, lastReadPos: Int64?, muted: Bool?) async throws(APIError) {}
    func vote(conversationId: String, postId: String, clientId: String, voteKind: String, active: Bool, pollOptionId: String?) async throws(APIError) {}
    func search(query: String) async throws(APIError) -> ConvWire.SearchResponse { .init(items: []) }
}

@MainActor
struct ConversationsTests {
    @Test func onlyTheDirectorAndAdministratorsAskForTheReportList() async {
        for (role, expected) in [("director", 1), ("administrator", 1), ("teacher", 0), ("guardian", 0)] {
            let model = ConversationsModel(service: FakeConversationsService(), schoolId: "s-1", role: role)
            await model.loadReports()
            #expect(model.reports.count == expected)
        }
    }

    @Test func draftsStayIsolatedAcrossVisibilityAndConversations() {
        let model = ConversationsModel(service: FakeConversationsService(), schoolId: "s-1", role: "teacher")
        model.setDraft("سؤال خاص", for: "conv-1", visibility: "private")
        model.setDraft("سؤال عام", for: "conv-1", visibility: "public")
        #expect(model.draft(for: "conv-1", visibility: "private") == "سؤال خاص")
        #expect(model.draft(for: "conv-1", visibility: "public") == "سؤال عام")
        #expect(model.draft(for: "conv-2", visibility: "public") == "")
    }

    @Test func failedSendRetriesWithOriginalClientId() async {
        let fake = FakeConversationsService()
        await fake.setFailNextSend(true)
        let model = ConversationsModel(service: fake, schoolId: "s-1", role: "teacher", newUuid: { "uuid-1" })
        await model.sendPost(conversationId: "conv-1", visibility: "public", text: "مرحبا")
        #expect(model.pendingSends.count == 1)
        #expect(model.pendingSends.first?.failed == true)

        await model.retryPending(clientId: "uuid-1")
        #expect(model.pendingSends.isEmpty)
        #expect(await fake.clientIds() == ["uuid-1", "uuid-1"])
        #expect(model.posts.count == 1)
    }

    @Test func resetRequiredAndRevocationClearLocalState() async {
        let fake = FakeConversationsService()
        let model = ConversationsModel(service: fake, schoolId: "s-1", role: "teacher")
        await model.sync(conversationId: "conv-1", fullReload: true)
        #expect(model.cursor == "c1.fresh")

        await fake.setForceResetOnce(true)
        await model.sync(conversationId: "conv-1", fullReload: false)
        #expect(model.posts.count == 1)

        model.setDraft("مسودة", for: "conv-1", visibility: "public")
        await fake.setFailNextSync404(true)
        await model.sync(conversationId: "conv-1", fullReload: false)
        #expect(model.accessDenied)
        #expect(model.posts.isEmpty)
        #expect(model.draft(for: "conv-1", visibility: "public") == "")
    }
}

/// 031 FR-013: chips, chip removal and select all of the group audience picker.
@Suite struct RoomAudienceTests {
    let groups = ["g1", "g2", "g3"]
    let staff = ["m1", "m2"]

    @Test func aFullyChosenClassSectionIsOneChip() {
        let audience = RoomAudience(groupTeachers: ["g2"], groupGuardians: ["g1", "g2", "g3"], committee: ["m2"])
        #expect(audience.chips(groupIds: groups, staffIds: staff) == [.allGuardians, .teachers("g2"), .member("m2")])
        #expect(audience.count == 5)
    }

    @Test func removingAChipClearsOnlyItsAudiences() {
        var audience = RoomAudience(allStaff: true, groupTeachers: ["g1"], groupGuardians: ["g1", "g2", "g3"])
        audience.remove(.allGuardians)
        #expect(audience == RoomAudience(allStaff: true, groupTeachers: ["g1"]))
    }

    @Test func selectAllAddsTheVisibleItemsThenClearsThem() {
        var set: Set<String> = ["g1"]
        RoomAudience.toggleAll(&set, visible: ["g1", "g2"])
        #expect(set == ["g1", "g2"])
        RoomAudience.toggleAll(&set, visible: ["g1", "g2"])
        #expect(set.isEmpty)
        var filtered: Set<String> = ["g1", "g3"]
        RoomAudience.toggleAll(&filtered, visible: ["g1"])
        #expect(filtered == ["g3"])
    }

    @Test func segmentsKeepTheServerOrder() {
        let audience = RoomAudience(teachersOnly: true, groupTeachers: ["g1"], groupGuardians: ["g2"], committee: ["m1"])
        #expect(audience.segments.map(\.kind) == ["teachers_only", "group_teachers", "group_guardians", "committee_member"])
    }
}
