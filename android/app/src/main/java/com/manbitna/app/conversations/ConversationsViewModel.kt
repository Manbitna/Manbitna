package com.manbitna.app.conversations

import com.manbitna.app.obs.Obs
import com.manbitna.app.obs.action
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.setValue
import com.manbitna.app.api.ConversationOptionsResult
import com.manbitna.app.api.ConversationPostItem
import com.manbitna.app.api.ConversationSearchHit
import com.manbitna.app.api.ConversationSettings
import com.manbitna.app.api.ConversationSummary
import com.manbitna.app.api.ConversationsApi
import com.manbitna.app.api.RoomPreviewResult
import com.manbitna.app.api.SegmentSpec
import java.util.UUID

/** Draft key isolating unsent text by school, role, conversation, visibility, and reply target (FR-003, FR-009). */
data class DraftScopeKey(
    val schoolId: String,
    val role: String,
    val conversationId: String,
    val visibility: String,
    val targetId: String = "root",
)

data class PendingSend(
    val clientId: String,
    val scope: DraftScopeKey,
    val text: String,
    val parentPostId: String? = null,
    val quotedPostId: String? = null,
    val failed: Boolean = false,
)

/**
 * Pure state holder for feature 031 (school conversations).
 * Enforces in-memory draft separation, clientId idempotent retry, cursor reset on access change,
 * and full state wipe on revocation or context switch (FR-003, FR-009, FR-010).
 */
class ConversationsViewModel(
    private val api: ConversationsApi,
    private val schoolId: String,
    private val role: String,
    private val newUuid: () -> String = { UUID.randomUUID().toString() },
) {
    var filterKind: String by mutableStateOf("all")
        private set
    var items: List<ConversationSummary> by mutableStateOf(emptyList())
        private set
    var settings: ConversationSettings? by mutableStateOf(null)
        private set
    var options: ConversationOptionsResult? by mutableStateOf(null)
        private set
    var searchHits: List<ConversationSearchHit> by mutableStateOf(emptyList())
        private set
    var activeSummary: ConversationSummary? by mutableStateOf(null)
        private set
    var posts: List<ConversationPostItem> by mutableStateOf(emptyList())
        private set
    var cursor: String? by mutableStateOf(null)
        private set
    var liveEnabled: Boolean by mutableStateOf(false)
        private set
    var isLiveConnected: Boolean by mutableStateOf(false)
        private set
    var isLoading: Boolean by mutableStateOf(false)
        private set
    var accessDenied: Boolean by mutableStateOf(false)
        private set
    var lastError: String? by mutableStateOf(null)
        private set
    var pendingSends: List<PendingSend> by mutableStateOf(emptyList())
        private set

    fun updateLiveConnected(connected: Boolean) {
        isLiveConnected = connected
    }

    fun connectLive(onStateChanged: (Boolean) -> Unit, onRefresh: () -> Unit): AutoCloseable? =
        api.liveConnect(
            onState = onStateChanged,
            onRefresh = onRefresh,
        )

    suspend fun updateSettings(
        groupChatEnabled: Boolean,
        noticeDiscussionsEnabled: Boolean,
        reason: String,
    ): Boolean = try {
        settings = api.updateSettings(newUuid(), groupChatEnabled, noticeDiscussionsEnabled, reason)
        loadOptions()
        loadList()
        true
    } catch (e: Exception) {
        lastError = e.message
        false
    }

    private val drafts = mutableMapOf<DraftScopeKey, String>()

    fun draftFor(conversationId: String, visibility: String, targetId: String = "root"): String =
        drafts[DraftScopeKey(schoolId, role, conversationId, visibility, targetId)].orEmpty()

    fun setDraft(conversationId: String, visibility: String, text: String, targetId: String = "root") {
        val key = DraftScopeKey(schoolId, role, conversationId, visibility, targetId)
        if (text.isEmpty()) drafts.remove(key) else drafts[key] = text
    }

    /** Clears all local state, drafts, cursor, and pending sends (FR-010: context switch or revocation). */
    fun clearAllState() {
        items = emptyList()
        searchHits = emptyList()
        activeSummary = null
        posts = emptyList()
        cursor = null
        pendingSends = emptyList()
        drafts.clear()
    }

    suspend fun loadList(kind: String = filterKind) {
        filterKind = kind
        lastError = null
        try {
            val res = api.list(kind)
            items = res.items
            settings = res.settings
            liveEnabled = res.liveEnabled
            accessDenied = false
        } catch (e: Exception) {
            handleFailure(e)
        }
    }

    suspend fun loadOptions() {
        try {
            options = api.options()
        } catch (e: Exception) {
            lastError = e.message
        }
    }

    suspend fun previewRoom(segments: List<SegmentSpec>): RoomPreviewResult? = try {
        api.previewRoom(segments)
    } catch (e: Exception) {
        lastError = e.message
        null
    }

    suspend fun createRoom(
        name: String,
        purpose: String,
        segments: List<SegmentSpec>,
        previewToken: String,
    ): ConversationSummary? = try {
        val created = api.createRoom(newUuid(), name, purpose, segments, previewToken)
        loadList()
        created
    } catch (e: Exception) {
        lastError = e.message
        null
    }

    suspend fun search(query: String) {
        if (query.isBlank()) {
            searchHits = emptyList()
            return
        }
        try {
            searchHits = api.search(query)
        } catch (e: Exception) {
            handleFailure(e)
        }
    }

    suspend fun syncConversation(conversationId: String, fullReload: Boolean = false) {
        lastError = null
        val useCursor = if (fullReload || activeSummary?.id != conversationId) null else cursor
        try {
            val res = api.changes(conversationId, useCursor)
            if (res.resetRequired) {
                // Stale cursor (access generation changed): discard local pages and reload cleanly.
                cursor = null
                posts = emptyList()
                val fresh = api.changes(conversationId, null)
                activeSummary = fresh.conversation
                posts = fresh.posts.filterNot { it.hidden }
                cursor = fresh.nextCursor
            } else {
                activeSummary = res.conversation
                posts = if (useCursor == null) {
                    res.posts.filterNot { it.hidden }
                } else {
                    mergePosts(posts, res.posts)
                }
                cursor = res.nextCursor
            }
            accessDenied = false
            val maxPos = activeSummary?.lastPostPos ?: 0L
            if (maxPos > 0L) {
                runCatching { api.updateMe(conversationId, lastReadPos = maxPos) }
            }
        } catch (e: Exception) {
            handleFailure(e)
        }
    }

    suspend fun sendPost(
        conversationId: String,
        visibility: String,
        text: String,
        parentPostId: String? = null,
        quotedPostId: String? = null,
        pollOptions: List<String>? = null,
    ): ConversationPostItem? {
        val trimmed = text.trim()
        if (trimmed.isEmpty()) return null
        Obs.telemetry.action("send")
        val targetId = parentPostId ?: quotedPostId ?: "root"
        val scope = DraftScopeKey(schoolId, role, conversationId, visibility, targetId)
        val pending = PendingSend(
            clientId = newUuid(),
            scope = scope,
            text = trimmed,
            parentPostId = parentPostId,
            quotedPostId = quotedPostId,
        )
        pendingSends = pendingSends + pending
        drafts.remove(scope)
        return executePending(pending, pollOptions)
    }

    /** Retries a failed send using its original clientId so the server deduplicates (FR-005, FR-009). */
    suspend fun retryPending(clientId: String): ConversationPostItem? {
        val target = pendingSends.firstOrNull { it.clientId == clientId } ?: return null
        if (target.scope.schoolId != schoolId || target.scope.role != role) {
            pendingSends = pendingSends.filterNot { it.clientId == clientId }
            return null
        }
        return executePending(target.copy(failed = false), null)
    }

    private suspend fun executePending(
        pending: PendingSend,
        pollOptions: List<String>?,
    ): ConversationPostItem? = try {
        val committed = api.createPost(
            conversationId = pending.scope.conversationId,
            clientId = pending.clientId,
            text = pending.text,
            parentPostId = pending.parentPostId,
            quotedPostId = pending.quotedPostId,
            pollOptions = pollOptions,
        )
        pendingSends = pendingSends.filterNot { it.clientId == pending.clientId }
        posts = mergePosts(posts, listOf(committed))
        committed
    } catch (e: Exception) {
        if (isAccessRevoked(e)) {
            handleFailure(e)
        } else {
            pendingSends = pendingSends.map {
                if (it.clientId == pending.clientId) it.copy(failed = true) else it
            }
            lastError = e.message
        }
        null
    }

    suspend fun toggleMute(conversationId: String) {
        val current = activeSummary?.muted ?: return
        runCatching {
            api.updateMe(conversationId, muted = !current)
            activeSummary = activeSummary?.copy(muted = !current)
        }
    }

    suspend fun vote(
        conversationId: String,
        postId: String,
        voteKind: String,
        active: Boolean,
        pollOptionId: String? = null,
    ) {
        runCatching {
            val updated = api.voteReturning(conversationId, postId, newUuid(), voteKind, active, pollOptionId)
            if (updated != null) {
                posts = posts.map { p ->
                    if (p.id == updated.postId) {
                        p.copy(
                            likeCount = updated.likeCount,
                            liked = updated.liked,
                            usefulCount = updated.usefulCount,
                            usefulVoted = updated.usefulVoted,
                            pollOptions = updated.pollOptions ?: p.pollOptions,
                        )
                    } else {
                        p
                    }
                }
            } else {
                syncConversation(conversationId, fullReload = true)
            }
        }
    }

    suspend fun report(conversationId: String, postId: String, reason: String) {
        runCatching {
            api.report(conversationId, newUuid(), postId, reason)
        }
    }

    suspend fun moderate(
        conversationId: String,
        action: String,
        reason: String,
        targetPostId: String? = null,
        correctionText: String? = null,
    ) {
        runCatching {
            activeSummary = api.action(conversationId, newUuid(), action, reason, targetPostId, correctionText)
            syncConversation(conversationId, fullReload = true)
        }
    }

    private fun mergePosts(existing: List<ConversationPostItem>, incoming: List<ConversationPostItem>): List<ConversationPostItem> {
        val byId = LinkedHashMap<String, ConversationPostItem>()
        existing.forEach { byId[it.id] = it }
        incoming.forEach { post ->
            if (post.hidden) byId.remove(post.id) else byId[post.id] = post
        }
        return byId.values.sortedBy { it.postPos }
    }

    private fun isAccessRevoked(e: Exception): Boolean {
        val msg = e.message.orEmpty()
        return msg.contains("404") || msg.contains("401") || msg.contains("403")
    }

    private fun handleFailure(e: Exception) {
        if (isAccessRevoked(e)) {
            accessDenied = true
            clearAllState()
        }
        lastError = e.message
    }
}
