package com.manbitna.app.suggestions

import com.manbitna.app.api.ApiProblem
import com.manbitna.app.api.ProblemException
import com.manbitna.app.api.Suggestion
import com.manbitna.app.api.SuggestionAccess
import com.manbitna.app.api.SuggestionPage
import com.manbitna.app.api.SuggestionsApi
import com.manbitna.app.api.TransportFailure
import com.manbitna.app.home.ScopedEntryDrafts
import java.util.UUID
import kotlinx.coroutines.runBlocking
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertNotEquals
import org.junit.Assert.assertTrue
import org.junit.Test

private class FakeSuggestionsApi : SuggestionsApi {
    val sends = mutableListOf<Pair<String, String>>()
    var fail: ApiProblem? = null
    var current = suggestion("s1", "فكرة", version = 1)

    override suspend fun send(id: String, text: String): Suggestion {
        sends += id to text
        fail?.let { throw ProblemException(it) }
        return suggestion(id, text)
    }

    override suspend fun detail(id: String) = current
    override suspend fun act(id: String, version: Int, state: String, explanation: String?, correctionReason: String?): Suggestion {
        fail?.let { throw ProblemException(it) }
        return current
    }

    override suspend fun access(): SuggestionAccess = throw NotImplementedError()
    override suspend fun list(answered: Boolean, cursor: String?): SuggestionPage = throw NotImplementedError()
    override suspend fun participation(staff: Boolean, guardians: Boolean, reason: String): SuggestionAccess = throw NotImplementedError()

    fun suggestion(id: String, text: String, version: Int = 1) =
        Suggestion(id, text, "2026-12-16T10:00:00Z", "received", version, false, null, null, emptyList())
}

/** 030 FR-003 and FR-006. */
class SuggestionsViewModelTest {
    private var minted = 0
    private val api = FakeSuggestionsApi()
    private fun draft() = SuggestionDraft(api) { "id-${++minted}" }

    @Test
    fun textAndSendIdSurviveAFailedSendAndRotateAfterDelivery() = runBlocking {
        val draft = draft()
        draft.text = "  نغير القاعات  "
        api.fail = TransportFailure.Offline.problem()
        assertFalse(draft.send())
        assertEquals("  نغير القاعات  ", draft.text)
        assertEquals("id-1", draft.id)

        api.fail = null
        assertTrue(draft.send())
        assertEquals(listOf("id-1" to "نغير القاعات", "id-1" to "نغير القاعات"), api.sends)
        assertEquals("", draft.text)
        assertEquals("id-2", draft.id)
    }

    @Test
    fun aContextChangeDropsTheDraftAndItsId() {
        val store = ScopedEntryDrafts()
        val first = store.remember("school-a/teacher", 1, "suggestion", ::draft)
        first.text = "فكرة"
        assertEquals(first, store.remember("school-a/teacher", 1, "suggestion", ::draft))

        val second = store.remember("school-b/teacher", 1, "suggestion", ::draft)
        assertEquals("", second.text)
        assertNotEquals(first.id, second.id)
        assertTrue(api.sends.isEmpty())
    }

    @Test
    fun aStaleDecisionShowsTheNewerStateAndKeepsTheTypedExplanation() = runBlocking {
        val detail = SuggestionDetail(api, "s1")
        detail.load()
        detail.choice = "adopted"
        detail.explanation = "سنفعل"
        api.current = api.suggestion("s1", "فكرة", version = 2)
        api.fail = ApiProblem(status = 409, code = "stale_revision", title = "")
        detail.decide()
        assertTrue(detail.stale)
        assertEquals(2, detail.item?.version)
        assertEquals("سنفعل", detail.explanation)
    }

    @Test
    fun sendIdIsAUuidV7() {
        val id = UUID.fromString(uuidV7(now = 0x0123456789ABL))
        assertEquals(7, id.version())
        assertEquals(2, id.variant())
        assertEquals(0x0123456789ABL, id.mostSignificantBits ushr 16)
    }
}
