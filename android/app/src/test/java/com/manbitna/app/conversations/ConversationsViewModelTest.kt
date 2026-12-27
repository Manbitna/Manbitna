package com.manbitna.app.conversations

import com.manbitna.app.api.ConversationChangesResult
import com.manbitna.app.api.ConversationListResult
import com.manbitna.app.api.ConversationOptionsResult
import com.manbitna.app.api.ConversationPostItem
import com.manbitna.app.api.ConversationSearchHit
import com.manbitna.app.api.ConversationSettings
import com.manbitna.app.api.ConversationSummary
import com.manbitna.app.api.ConversationsApi
import com.manbitna.app.api.RoomPreviewResult
import com.manbitna.app.api.SegmentSpec
import kotlinx.coroutines.test.runTest
import org.junit.Assert.assertEquals
import org.junit.Assert.assertTrue
import org.junit.Test

class ConversationsViewModelTest {

    private class FakeConversationsApi : ConversationsApi {
        override suspend fun directReports() =
            listOf(com.manbitna.app.api.DirectReport("r1", "c1", "participants", "reason", "2026-01-01T00:00:00Z"))

        var failNextSend = false
        var failNextSync404 = false
        var forceResetOnce = false
        val receivedClientIds = mutableListOf<String>()

        private val sampleSummary = ConversationSummary(
            id = "conv-1",
            kind = "group_room",
            noticeId = null,
            name = "فريق الرحلة",
            purpose = "تنظيم الرحلة",
            state = "active",
            moderatorLabel = "سلمى مراد",
            memberCount = 5,
            unreadCount = 0,
            muted = false,
            canPost = true,
            canModerate = true,
            isPublisher = true,
            includesGuardians = false,
            pinnedPostId = null,
            pinnedText = null,
            latestExcerpt = null,
            lastPostPos = 1,
            lastChangePos = 1,
            updatedAt = "2026-12-16T09:00:00Z",
        )

        override suspend fun list(kind: String) = ConversationListResult(
            items = listOf(sampleSummary),
            settings = ConversationSettings(true, true, true),
            liveEnabled = true,
        )

        override suspend fun options() = ConversationOptionsResult(true, true, true, emptyList(), emptyList(), true, true)
        override suspend fun previewRoom(segments: List<SegmentSpec>, moderatorMembershipId: String?) =
            RoomPreviewResult(3, listOf("all_staff"), "m-1", "سلمى", false, "tok-1")

        override suspend fun createRoom(
            clientId: String, name: String, purpose: String, segments: List<SegmentSpec>,
            previewToken: String, moderatorMembershipId: String?,
        ) = sampleSummary

        override suspend fun changes(conversationId: String, cursor: String?): ConversationChangesResult {
            if (failNextSync404) throw RuntimeException("HTTP 404 not found")
            if (forceResetOnce && cursor != null) {
                forceResetOnce = false
                return ConversationChangesResult(sampleSummary, emptyList(), null, false, resetRequired = true)
            }
            return ConversationChangesResult(
                conversation = sampleSummary,
                posts = listOf(
                    ConversationPostItem(
                        id = "p-1", conversationId = conversationId, postPos = 1, kind = "message",
                        authorLabel = "سلمى مراد", authorRole = "teacher", isOwn = true,
                        parentPostId = null, quotedPost = null, correctsPostId = null,
                        isOfficialAnswer = false, body = "السلام عليكم",
                        usefulCount = 0, usefulVoted = false, likeCount = 0, liked = false,
                        pollOptions = emptyList(), hidden = false, createdAt = "2026-12-16T09:00:00Z",
                    ),
                ),
                nextCursor = "c1.fresh",
                hasMore = false,
                resetRequired = false,
            )
        }

        override suspend fun createPost(
            conversationId: String, clientId: String, text: String,
            parentPostId: String?, quotedPostId: String?, pollOptions: List<String>?,
        ): ConversationPostItem {
            receivedClientIds += clientId
            if (failNextSend) {
                failNextSend = false
                throw RuntimeException("network offline")
            }
            return ConversationPostItem(
                id = "p-2", conversationId = conversationId, postPos = 2, kind = "message",
                authorLabel = "سلمى مراد", authorRole = "teacher", isOwn = true,
                parentPostId = parentPostId, quotedPost = null, correctsPostId = null,
                isOfficialAnswer = false, body = text,
                usefulCount = 0, usefulVoted = false, likeCount = 0, liked = false,
                pollOptions = emptyList(), hidden = false, createdAt = "2026-12-16T09:05:00Z",
            )
        }

        override suspend fun updateMe(conversationId: String, lastReadPos: Long?, muted: Boolean?) {}
        override suspend fun vote(conversationId: String, postId: String, clientId: String, voteKind: String, active: Boolean, pollOptionId: String?) {}
        override suspend fun report(conversationId: String, clientId: String, postId: String, reason: String) {}
        override suspend fun action(conversationId: String, clientId: String, action: String, reason: String, targetPostId: String?, correctionText: String?) = sampleSummary
        override suspend fun search(query: String): List<ConversationSearchHit> = emptyList()
        override suspend fun updateSettings(clientId: String, groupChatEnabled: Boolean, noticeDiscussionsEnabled: Boolean, reason: String) =
            ConversationSettings(groupChatEnabled, noticeDiscussionsEnabled, true)
    }

    @Test
    fun draftsStayIsolatedBetweenPublicAndPrivateVisibility() {
        val vm = ConversationsViewModel(FakeConversationsApi(), "school-1", "teacher")
        vm.setDraft("conv-1", "private", "سؤال شخصي")
        vm.setDraft("conv-1", "public", "سؤال عام")
        assertEquals("سؤال شخصي", vm.draftFor("conv-1", "private"))
        assertEquals("سؤال عام", vm.draftFor("conv-1", "public"))
        assertEquals("", vm.draftFor("conv-2", "public"))
    }

    @Test
    fun failedSendRetriesWithSameClientId() = runTest {
        val api = FakeConversationsApi().apply { failNextSend = true }
        val vm = ConversationsViewModel(api, "school-1", "teacher", newUuid = { "uuid-1" })
        vm.sendPost("conv-1", "public", "مرحبا")
        assertEquals(1, vm.pendingSends.size)
        assertTrue(vm.pendingSends.first().failed)

        vm.retryPending("uuid-1")
        assertTrue(vm.pendingSends.isEmpty())
        assertEquals(listOf("uuid-1", "uuid-1"), api.receivedClientIds)
        assertEquals(1, vm.posts.size)
    }

    @Test
    fun staleCursorResetAndRevocationClearsLocalState() = runTest {
        val api = FakeConversationsApi()
        val vm = ConversationsViewModel(api, "school-1", "teacher")
        vm.syncConversation("conv-1", fullReload = true)
        assertEquals("c1.fresh", vm.cursor)

        api.forceResetOnce = true
        vm.syncConversation("conv-1", fullReload = false)
        assertEquals(1, vm.posts.size)

        vm.setDraft("conv-1", "public", "مسودة")
        api.failNextSync404 = true
        vm.syncConversation("conv-1", fullReload = false)
        assertTrue(vm.accessDenied)
        assertTrue(vm.posts.isEmpty())
        assertEquals("", vm.draftFor("conv-1", "public"))
    }

    @Test fun onlyTheDirectorAndAdministratorsAskForTheReportList() = kotlinx.coroutines.runBlocking {
        for ((role, expected) in listOf("director" to 1, "administrator" to 1, "teacher" to 0, "guardian" to 0)) {
            val vm = ConversationsViewModel(FakeConversationsApi(), "school-1", role)
            vm.loadReports()
            assertEquals(role, expected, vm.reports.size)
        }
    }
}
