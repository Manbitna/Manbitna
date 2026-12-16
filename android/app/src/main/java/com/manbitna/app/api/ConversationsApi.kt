package com.manbitna.app.api

import org.json.JSONArray
import org.json.JSONObject

data class ConversationSettings(
    val groupChatEnabled: Boolean,
    val noticeDiscussionsEnabled: Boolean,
    val canManage: Boolean,
)

data class ConversationSummary(
    val id: String,
    val kind: String,
    val noticeId: String?,
    val name: String,
    val purpose: String,
    val state: String,
    val moderatorLabel: String,
    val memberCount: Int,
    val unreadCount: Int,
    val muted: Boolean,
    val canPost: Boolean,
    val canModerate: Boolean,
    val isPublisher: Boolean,
    val includesGuardians: Boolean,
    val pinnedPostId: String?,
    val pinnedText: String?,
    val latestExcerpt: String?,
    val lastPostPos: Long,
    val lastChangePos: Long,
    val updatedAt: String,
)

data class ConversationListResult(
    val items: List<ConversationSummary>,
    val settings: ConversationSettings,
    val liveEnabled: Boolean,
)

data class PollOptionItem(
    val id: String,
    val index: Int,
    val label: String,
    val votes: Int,
    val selected: Boolean,
)

data class QuotedPreview(
    val postId: String,
    val authorLabel: String,
    val body: String,
)

data class ConversationPostItem(
    val id: String,
    val conversationId: String,
    val postPos: Long,
    val kind: String,
    val authorLabel: String,
    val authorRole: String,
    val isOwn: Boolean,
    val parentPostId: String?,
    val quotedPost: QuotedPreview?,
    val correctsPostId: String?,
    val isOfficialAnswer: Boolean,
    val body: String,
    val usefulCount: Int,
    val usefulVoted: Boolean,
    val likeCount: Int,
    val liked: Boolean,
    val pollOptions: List<PollOptionItem>,
    val hidden: Boolean,
    val createdAt: String,
)

data class ConversationChangesResult(
    val conversation: ConversationSummary,
    val posts: List<ConversationPostItem>,
    val nextCursor: String?,
    val hasMore: Boolean,
    val resetRequired: Boolean,
)

data class ConversationSearchHit(
    val conversationId: String,
    val conversationName: String,
    val conversationKind: String,
    val postId: String,
    val postPos: Long,
    val authorLabel: String,
    val excerpt: String,
    val createdAt: String,
)

data class SegmentSpec(
    val kind: String,
    val groupId: String? = null,
    val membershipId: String? = null,
)

data class RoomPreviewResult(
    val uniqueReach: Int,
    val segmentLabels: List<String>,
    val moderatorMembershipId: String,
    val moderatorLabel: String,
    val includesGuardians: Boolean,
    val previewToken: String,
)

data class ConversationOptionsResult(
    val canCreateRoom: Boolean,
    val canTargetAllStaff: Boolean,
    val canTargetTeachersOnly: Boolean,
    val groups: List<Pair<String, String>>,
    val staff: List<Triple<String, String, String>>,
    val groupChatEnabled: Boolean,
    val noticeDiscussionsEnabled: Boolean,
)

/** School conversations endpoints (031 contracts/openapi.yaml). */
interface ConversationsApi {
    suspend fun list(kind: String = "all"): ConversationListResult
    suspend fun options(): ConversationOptionsResult
    suspend fun previewRoom(segments: List<SegmentSpec>, moderatorMembershipId: String? = null): RoomPreviewResult
    suspend fun createRoom(
        clientId: String,
        name: String,
        purpose: String,
        segments: List<SegmentSpec>,
        previewToken: String,
        moderatorMembershipId: String? = null,
    ): ConversationSummary
    suspend fun changes(conversationId: String, cursor: String? = null): ConversationChangesResult
    suspend fun createPost(
        conversationId: String,
        clientId: String,
        text: String,
        parentPostId: String? = null,
        quotedPostId: String? = null,
        pollOptions: List<String>? = null,
    ): ConversationPostItem
    suspend fun updateMe(conversationId: String, lastReadPos: Long? = null, muted: Boolean? = null)
    suspend fun vote(
        conversationId: String,
        postId: String,
        clientId: String,
        voteKind: String,
        active: Boolean = true,
        pollOptionId: String? = null,
    )
    suspend fun report(conversationId: String, clientId: String, postId: String, reason: String)
    suspend fun action(
        conversationId: String,
        clientId: String,
        action: String,
        reason: String,
        targetPostId: String? = null,
        correctionText: String? = null,
    ): ConversationSummary
    suspend fun search(query: String): List<ConversationSearchHit>
    suspend fun updateSettings(
        clientId: String,
        groupChatEnabled: Boolean,
        noticeDiscussionsEnabled: Boolean,
        reason: String,
    ): ConversationSettings
}

class HttpConversationsApi(
    baseUrl: String,
    membershipId: String,
    token: String,
    language: () -> String? = { null },
) : ConversationsApi {
    private val http = MembershipHttp(baseUrl, membershipId, token, language)

    override suspend fun list(kind: String): ConversationListResult =
        http.get("/conversations", "kind" to kind).let { o ->
            ConversationListResult(
                items = o.list("items").mapJson(::parseSummary),
                settings = parseSettings(o.getJSONObject("settings")),
                liveEnabled = o.optBoolean("liveEnabled"),
            )
        }

    override suspend fun options(): ConversationOptionsResult =
        http.get("/conversations/options").let { o ->
            ConversationOptionsResult(
                canCreateRoom = o.optBoolean("canCreateRoom"),
                canTargetAllStaff = o.optBoolean("canTargetAllStaff"),
                canTargetTeachersOnly = o.optBoolean("canTargetTeachersOnly"),
                groups = o.list("groups").mapJson { g -> g.getString("id") to g.optString("label") },
                staff = o.list("staff").mapJson { s ->
                    Triple(s.getString("membershipId"), s.optString("label"), s.optString("role"))
                },
                groupChatEnabled = o.optBoolean("groupChatEnabled"),
                noticeDiscussionsEnabled = o.optBoolean("noticeDiscussionsEnabled"),
            )
        }

    override suspend fun previewRoom(segments: List<SegmentSpec>, moderatorMembershipId: String?): RoomPreviewResult {
        val body = JSONObject().put("segments", encodeSegments(segments))
            .putOpt("moderatorMembershipId", moderatorMembershipId)
        val o = JSONObject(http.request("POST", "/conversations/preview", body))
        val labels = mutableListOf<String>()
        val arr = o.optJSONArray("segmentLabels") ?: JSONArray()
        for (i in 0 until arr.length()) labels += arr.optString(i)
        return RoomPreviewResult(
            uniqueReach = o.optInt("uniqueReach"),
            segmentLabels = labels,
            moderatorMembershipId = o.optString("moderatorMembershipId"),
            moderatorLabel = o.optString("moderatorLabel"),
            includesGuardians = o.optBoolean("includesGuardians"),
            previewToken = o.optString("previewToken"),
        )
    }

    override suspend fun createRoom(
        clientId: String,
        name: String,
        purpose: String,
        segments: List<SegmentSpec>,
        previewToken: String,
        moderatorMembershipId: String?,
    ): ConversationSummary {
        val body = JSONObject()
            .put("clientId", clientId)
            .put("name", name)
            .put("purpose", purpose)
            .put("segments", encodeSegments(segments))
            .put("previewToken", previewToken)
            .putOpt("moderatorMembershipId", moderatorMembershipId)
        return parseSummary(JSONObject(http.request("POST", "/conversations", body)))
    }

    override suspend fun changes(conversationId: String, cursor: String?): ConversationChangesResult =
        http.get("/conversations/$conversationId/changes", "cursor" to cursor).let { o ->
            ConversationChangesResult(
                conversation = parseSummary(o.getJSONObject("conversation")),
                posts = o.list("posts").mapJson(::parsePost),
                nextCursor = o.str("nextCursor"),
                hasMore = o.optBoolean("hasMore"),
                resetRequired = o.optBoolean("resetRequired"),
            )
        }

    override suspend fun createPost(
        conversationId: String,
        clientId: String,
        text: String,
        parentPostId: String?,
        quotedPostId: String?,
        pollOptions: List<String>?,
    ): ConversationPostItem {
        val body = JSONObject()
            .put("clientId", clientId)
            .put("text", text)
            .putOpt("parentPostId", parentPostId)
            .putOpt("quotedPostId", quotedPostId)
        if (pollOptions != null) {
            val arr = JSONArray()
            pollOptions.forEach { arr.put(it) }
            body.put("pollOptions", arr)
        }
        return parsePost(JSONObject(http.request("POST", "/conversations/$conversationId/posts", body)))
    }

    override suspend fun updateMe(conversationId: String, lastReadPos: Long?, muted: Boolean?) {
        val body = JSONObject()
        if (lastReadPos != null) body.put("lastReadPos", lastReadPos)
        if (muted != null) body.put("muted", muted)
        http.request("PUT", "/conversations/$conversationId/me", body)
    }

    override suspend fun vote(
        conversationId: String,
        postId: String,
        clientId: String,
        voteKind: String,
        active: Boolean,
        pollOptionId: String?,
    ) {
        val body = JSONObject()
            .put("clientId", clientId)
            .put("voteKind", voteKind)
            .put("active", active)
            .putOpt("pollOptionId", pollOptionId)
        http.request("PUT", "/conversations/$conversationId/posts/$postId/vote", body)
    }

    override suspend fun report(conversationId: String, clientId: String, postId: String, reason: String) {
        val body = JSONObject()
            .put("clientId", clientId)
            .put("postId", postId)
            .put("reason", reason)
        http.request("POST", "/conversations/$conversationId/reports", body)
    }

    override suspend fun action(
        conversationId: String,
        clientId: String,
        action: String,
        reason: String,
        targetPostId: String?,
        correctionText: String?,
    ): ConversationSummary {
        val body = JSONObject()
            .put("clientId", clientId)
            .put("action", action)
            .put("reason", reason)
            .putOpt("targetPostId", targetPostId)
            .putOpt("correctionText", correctionText)
        val o = JSONObject(http.request("POST", "/conversations/$conversationId/actions", body))
        return parseSummary(o.getJSONObject("conversation"))
    }

    override suspend fun search(query: String): List<ConversationSearchHit> =
        http.get("/conversations/search", "q" to query).list("items").mapJson { o ->
            ConversationSearchHit(
                conversationId = o.getString("conversationId"),
                conversationName = o.optString("conversationName"),
                conversationKind = o.optString("conversationKind"),
                postId = o.getString("postId"),
                postPos = o.optLong("postPos"),
                authorLabel = o.optString("authorLabel"),
                excerpt = o.optString("excerpt"),
                createdAt = o.optString("createdAt"),
            )
        }

    override suspend fun updateSettings(
        clientId: String,
        groupChatEnabled: Boolean,
        noticeDiscussionsEnabled: Boolean,
        reason: String,
    ): ConversationSettings {
        val body = JSONObject()
            .put("clientId", clientId)
            .put("groupChatEnabled", groupChatEnabled)
            .put("noticeDiscussionsEnabled", noticeDiscussionsEnabled)
            .put("reason", reason)
        return parseSettings(JSONObject(http.request("PUT", "/conversations/settings", body)))
    }
}

private fun encodeSegments(segments: List<SegmentSpec>): JSONArray = JSONArray().apply {
    segments.forEach { s ->
        put(JSONObject().put("kind", s.kind).putOpt("groupId", s.groupId).putOpt("membershipId", s.membershipId))
    }
}

private fun parseSettings(o: JSONObject) = ConversationSettings(
    groupChatEnabled = o.optBoolean("groupChatEnabled"),
    noticeDiscussionsEnabled = o.optBoolean("noticeDiscussionsEnabled"),
    canManage = o.optBoolean("canManage"),
)

private fun parseSummary(o: JSONObject) = ConversationSummary(
    id = o.getString("id"),
    kind = o.optString("kind"),
    noticeId = o.str("noticeId"),
    name = o.optString("name"),
    purpose = o.optString("purpose"),
    state = o.optString("state"),
    moderatorLabel = o.optString("moderatorLabel"),
    memberCount = o.optInt("memberCount"),
    unreadCount = o.optInt("unreadCount"),
    muted = o.optBoolean("muted"),
    canPost = o.optBoolean("canPost"),
    canModerate = o.optBoolean("canModerate"),
    isPublisher = o.optBoolean("isPublisher"),
    includesGuardians = o.optBoolean("includesGuardians"),
    pinnedPostId = o.str("pinnedPostId"),
    pinnedText = o.str("pinnedText"),
    latestExcerpt = o.str("latestExcerpt"),
    lastPostPos = o.optLong("lastPostPos"),
    lastChangePos = o.optLong("lastChangePos"),
    updatedAt = o.optString("updatedAt"),
)

private fun parsePost(o: JSONObject) = ConversationPostItem(
    id = o.getString("id"),
    conversationId = o.getString("conversationId"),
    postPos = o.optLong("postPos"),
    kind = o.optString("kind"),
    authorLabel = o.optString("authorLabel"),
    authorRole = o.optString("authorRole"),
    isOwn = o.optBoolean("isOwn"),
    parentPostId = o.str("parentPostId"),
    quotedPost = o.optJSONObject("quotedPost")?.let { q ->
        QuotedPreview(q.getString("postId"), q.optString("authorLabel"), q.optString("body"))
    },
    correctsPostId = o.str("correctsPostId"),
    isOfficialAnswer = o.optBoolean("isOfficialAnswer"),
    body = o.optString("body"),
    usefulCount = o.optInt("usefulCount"),
    usefulVoted = o.optBoolean("usefulVoted"),
    likeCount = o.optInt("likeCount"),
    liked = o.optBoolean("liked"),
    pollOptions = o.list("pollOptions").mapJson { opt ->
        PollOptionItem(
            id = opt.getString("id"),
            index = opt.optInt("index"),
            label = opt.optString("label"),
            votes = opt.optInt("votes"),
            selected = opt.optBoolean("selected"),
        )
    },
    hidden = o.optBoolean("hidden"),
    createdAt = o.optString("createdAt"),
)
