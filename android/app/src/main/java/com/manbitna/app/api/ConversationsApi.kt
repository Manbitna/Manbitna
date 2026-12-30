package com.manbitna.app.api

import okhttp3.OkHttpClient
import okhttp3.Request
import okhttp3.Response
import okhttp3.WebSocket
import okhttp3.WebSocketListener
import org.json.JSONArray
import org.json.JSONObject
import java.util.concurrent.Executors
import java.util.concurrent.ScheduledExecutorService
import java.util.concurrent.TimeUnit
import java.util.concurrent.atomic.AtomicBoolean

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
    /** 054: the other person of a direct conversation; its name is the conversation's title. */
    val peerName: String? = null,
    val peerRole: String? = null,
    val peerForm: String? = null,
    /** An older private thread: its kind, subject and child, in words. */
    val detail: String? = null,
    /** 054: the other person's page (`staff` or `guardian`, and its id), only when the viewer may see it. */
    val peerProfile: Pair<String, String>? = null,
    /** 054: the administration's readings, shown to both people. */
    val reviews: List<ConversationReview> = emptyList(),
) {
    val isDirect: Boolean get() = kind == "direct"
    val title: String get() = peerName ?: name
}

/**
 * 054: a page of the one list. An older private thread is carried as a row of kind "thread": its label is the
 * name, its title the excerpt.
 */
data class MessagePage(
    val items: List<ConversationSummary>,
    val nextBefore: String? = null,
    val enquiries: Boolean = false,
    val handover: Boolean = false,
)

data class MessageSearch(
    val conversations: List<ConversationSummary> = emptyList(),
    val people: List<MessageRecipient> = emptyList(),
    val posts: List<ConversationSearchHit> = emptyList(),
)

data class ConversationReview(val at: String, val actor: String, val reason: String)

data class MessageRecipient(
    val personId: String,
    val name: String,
    /** "staff" or "guardian". */
    val audience: String,
    val role: String?,
    val joined: Boolean,
    val phone: String?,
    /** The id asked for in [ConversationsApi.writable]. */
    val requestedId: String? = null,
    val form: String? = null,
    /** 054 FR-022: a guardian's pupils the viewer may see, each with its class. */
    val pupils: List<Pair<String, String?>> = emptyList(),
)

data class RecipientList(val items: List<MessageRecipient>, val hasMore: Boolean)

data class DirectReport(
    val id: String,
    val conversationId: String,
    val participants: String,
    val reason: String,
    val createdAt: String,
)

data class ReviewedConversation(val participants: String, val posts: List<ConversationPostItem>)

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

data class VoteResult(
    val postId: String,
    val usefulCount: Int,
    val usefulVoted: Boolean,
    val likeCount: Int,
    val liked: Boolean,
    val pollOptions: List<PollOptionItem>?,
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
    suspend fun voteReturning(
        conversationId: String,
        postId: String,
        clientId: String,
        voteKind: String,
        active: Boolean = true,
        pollOptionId: String? = null,
    ): VoteResult? {
        vote(conversationId, postId, clientId, voteKind, active, pollOptionId)
        return null
    }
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
    fun liveConnect(onState: (Boolean) -> Unit, onRefresh: () -> Unit): AutoCloseable? = null

    suspend fun messages(kind: String = "all", only: String? = null, before: String? = null): MessagePage =
        MessagePage(list().items)
    suspend fun searchMessages(query: String): MessageSearch = MessageSearch(posts = search(query))

    suspend fun recipients(query: String): RecipientList = error("unsupported")
    /** The conversation to open, or null when the person has not joined yet. */
    suspend fun openDirect(personId: String, audience: String): String? = error("unsupported")

    /** 054 FR-014: which of these people, staff or guardian records may be written to. */
    suspend fun writable(ids: List<String>): List<MessageRecipient> = emptyList()
    suspend fun directReports(): List<DirectReport> = error("unsupported")
    suspend fun closeDirectReport(reportId: String, status: String): Unit = error("unsupported")
    suspend fun reviewDirect(conversationId: String, reason: String, key: String): ReviewedConversation =
        error("unsupported")
}

class HttpConversationsApi(
    baseUrl: String,
    private val membershipId: String,
    private val token: String,
    language: () -> String? = { null },
) : ConversationsApi {
    private val root = schoolApiRoot(baseUrl)
    private val http = MembershipHttp(baseUrl, membershipId, token, language)

    override suspend fun list(kind: String): ConversationListResult =
        http.get("/conversations", "kind" to kind, "includeDirect" to "true").let { o ->
            ConversationListResult(
                items = o.list("items").mapJson(::parseSummary),
                settings = parseSettings(o.getJSONObject("settings")),
                liveEnabled = o.optBoolean("liveEnabled"),
            )
        }

    override suspend fun recipients(query: String): RecipientList =
        http.get("/messages/recipients", "q" to query).let { o ->
            RecipientList(
                items = o.list("items").mapJson(::parseRecipient),
                hasMore = o.optBoolean("hasMore"),
            )
        }

    override suspend fun messages(kind: String, only: String?, before: String?): MessagePage =
        http.get("/messages", "kind" to kind, "only" to only, "before" to before).let { o ->
            val filters = o.optJSONObject("filters")
            MessagePage(
                items = o.list("items").mapJson(::parseMessageRow),
                nextBefore = o.str("nextBefore"),
                enquiries = filters?.optBoolean("enquiries") == true,
                handover = filters?.optBoolean("handover") == true,
            )
        }

    override suspend fun searchMessages(query: String): MessageSearch =
        http.get("/messages/search", "q" to query).let { o ->
            MessageSearch(
                conversations = o.list("conversations").mapJson(::parseMessageRow),
                people = o.list("people").mapJson(::parseRecipient),
                posts = o.list("posts").mapJson(::parseHit),
            )
        }

    override suspend fun writable(ids: List<String>): List<MessageRecipient> =
        http.get("/messages/recipients", "ids" to ids.joinToString(",")).list("items").mapJson(::parseRecipient)

    override suspend fun openDirect(personId: String, audience: String): String? {
        val body = JSONObject().put("personId", personId).put("as", audience)
        return JSONObject(http.request("POST", "/conversations/direct", body)).str("conversationId")
    }

    override suspend fun directReports(): List<DirectReport> =
        http.get("/conversations/reports").list("items").mapJson { r ->
            DirectReport(
                id = r.getString("id"),
                conversationId = r.getString("conversationId"),
                participants = r.optString("participants"),
                reason = r.optString("reason"),
                createdAt = r.optString("createdAt"),
            )
        }

    override suspend fun closeDirectReport(reportId: String, status: String) {
        http.request("POST", "/conversations/reports/$reportId", JSONObject().put("status", status))
    }

    override suspend fun reviewDirect(conversationId: String, reason: String, key: String): ReviewedConversation {
        val body = JSONObject().put("reason", reason).put("key", key)
        val o = JSONObject(http.request("POST", "/conversations/$conversationId/review", body))
        return ReviewedConversation(o.optString("participants"), o.list("posts").mapJson(::parsePost))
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
        voteReturning(conversationId, postId, clientId, voteKind, active, pollOptionId)
    }

    override suspend fun voteReturning(
        conversationId: String,
        postId: String,
        clientId: String,
        voteKind: String,
        active: Boolean,
        pollOptionId: String?,
    ): VoteResult {
        val body = JSONObject()
            .put("clientId", clientId)
            .put("voteKind", voteKind)
            .put("active", active)
            .putOpt("pollOptionId", pollOptionId)
        val o = JSONObject(http.request("PUT", "/conversations/$conversationId/posts/$postId/vote", body))
        val pollArr = o.optJSONArray("pollOptions")
        val opts = pollArr?.mapJson { opt ->
            PollOptionItem(
                id = opt.getString("id"),
                index = opt.optInt("index"),
                label = opt.optString("label"),
                votes = opt.optInt("votes"),
                selected = opt.optBoolean("selected"),
            )
        }
        return VoteResult(
            postId = o.optString("postId", postId),
            usefulCount = o.optInt("usefulCount"),
            usefulVoted = o.optBoolean("usefulVoted"),
            likeCount = o.optInt("likeCount"),
            liked = o.optBoolean("liked"),
            pollOptions = opts,
        )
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
        http.get("/conversations/search", "q" to query).list("items").mapJson(::parseHit)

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

    override fun liveConnect(onState: (Boolean) -> Unit, onRefresh: () -> Unit): AutoCloseable {
        val wsBase = when {
            root.startsWith("https://") -> "wss://" + root.removePrefix("https://")
            root.startsWith("http://") -> "ws://" + root.removePrefix("http://")
            else -> root
        }
        val url = "$wsBase/api/v1/m/$membershipId/conversations/live"
        val client = OkHttpClient.Builder()
            .readTimeout(0, TimeUnit.MILLISECONDS)
            .pingInterval(25, TimeUnit.SECONDS)
            .build()
        val scheduler: ScheduledExecutorService = Executors.newSingleThreadScheduledExecutor()
        val closed = AtomicBoolean(false)
        var currentSocket: WebSocket? = null
        var backoffSeconds = 1L

        fun openSocket() {
            if (closed.get()) return
            val request = Request.Builder()
                .url(url)
                .header("Authorization", "Bearer $token")
                .header("Sec-WebSocket-Protocol", "manbitna.live.v1")
                .build()
            currentSocket = client.newWebSocket(request, object : WebSocketListener() {
                override fun onOpen(webSocket: WebSocket, response: Response) {
                    backoffSeconds = 1L
                    onState(true)
                }

                override fun onMessage(webSocket: WebSocket, text: String) {
                    if (text.contains("refresh")) {
                        onRefresh()
                    }
                }

                override fun onClosed(webSocket: WebSocket, code: Int, reason: String) {
                    onState(false)
                    scheduleReconnect()
                }

                override fun onFailure(webSocket: WebSocket, t: Throwable, response: Response?) {
                    onState(false)
                    scheduleReconnect()
                }

                private fun scheduleReconnect() {
                    if (closed.get()) return
                    val delay = backoffSeconds
                    backoffSeconds = (backoffSeconds * 2L).coerceAtMost(15L)
                    runCatching {
                        scheduler.schedule({ openSocket() }, delay, TimeUnit.SECONDS)
                    }
                }
            })
        }

        openSocket()

        return AutoCloseable {
            if (closed.compareAndSet(false, true)) {
                currentSocket?.close(1000, null)
                scheduler.shutdownNow()
                client.dispatcher.executorService.shutdown()
            }
        }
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
    peerName = o.optJSONObject("peer")?.str("name"),
    peerRole = o.optJSONObject("peer")?.str("role"),
    peerForm = o.optJSONObject("peer")?.str("formOfAddress"),
    peerProfile = o.optJSONObject("peer")?.optJSONObject("profile")?.let { it.optString("kind") to it.optString("id") },
    reviews = o.list("reviews").mapJson { r ->
        ConversationReview(r.optString("at"), r.optString("actor"), r.optString("reason"))
    },
)

internal fun parseRecipient(r: JSONObject) = MessageRecipient(
    personId = r.getString("personId"),
    name = r.optString("name"),
    audience = r.optString("as"),
    role = r.str("role"),
    joined = r.optBoolean("joined"),
    phone = r.str("phone"),
    requestedId = r.str("requestedId"),
    form = r.str("formOfAddress"),
    pupils = r.list("pupils").mapJson { it.optString("name") to it.str("className") },
)

private fun parseHit(o: JSONObject) = ConversationSearchHit(
    conversationId = o.getString("conversationId"),
    conversationName = o.optString("conversationName"),
    conversationKind = o.optString("conversationKind"),
    postId = o.getString("postId"),
    postPos = o.optLong("postPos"),
    authorLabel = o.optString("authorLabel"),
    excerpt = o.optString("excerpt"),
    createdAt = o.optString("createdAt"),
)

internal fun parseMessageRow(o: JSONObject): ConversationSummary {
    if (o.optString("type") != "thread") return parseSummary(o.getJSONObject("conversation"))
    val t = o.getJSONObject("thread")
    return ConversationSummary(
        id = t.getString("id"), kind = "thread", noticeId = null, name = t.optString("label"), purpose = "",
        state = t.optString("state"), moderatorLabel = "", memberCount = 2, unreadCount = t.optInt("unreadCount"), muted = false,
        canPost = t.optBoolean("canReply"), canModerate = false, isPublisher = false, includesGuardians = false,
        pinnedPostId = null, pinnedText = null, latestExcerpt = t.str("lastMessage"), lastPostPos = 0, lastChangePos = 0,
        updatedAt = t.optString("updatedAt"), detail = t.str("detail")?.ifBlank { null },
    )
}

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
