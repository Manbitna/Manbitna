package com.manbitna.app.inbox

import com.manbitna.api.KtorManbitnaApi
import com.manbitna.api.inbox.generated.models.ChildItem
import io.ktor.client.engine.mock.MockEngine
import io.ktor.client.engine.mock.respond
import io.ktor.http.HttpHeaders
import io.ktor.http.HttpStatusCode
import io.ktor.http.headersOf
import java.util.concurrent.CopyOnWriteArrayList
import kotlinx.coroutines.runBlocking
import org.junit.Assert.assertEquals
import org.junit.Assert.assertNotNull
import org.junit.Assert.assertNull
import org.junit.Test

/** 005 FR-033/FR-034 and 037 FR-016, FR-021 on the client: the wire contract of the foundation, read with fakes. */
class ChildItemsApiTest {
    private val json = headersOf(HttpHeaders.ContentType, "application/json")
    private val requests = CopyOnWriteArrayList<String>()

    private fun inbox(body: String) = KtorManbitnaApi(
        "https://manbitna.com/api/v1",
        MockEngine { request -> requests += request.url.toString(); respond(body, HttpStatusCode.OK, json) },
        { "fictional-test-token" },
    ).inbox

    @Test
    fun childItemsAskForTheStateAndTheChildAndKeepTheSchoolsOrder() = runBlocking {
        val items = inbox(
            """{"items":[
              {"noticeId":"n1","studentId":"s1","itemType":"test_item","urgent":true,"state":"open","title":"عاجل","sentAt":"2026-12-20T08:00:00Z",
               "closedAt":null,"acknowledgementRequested":true,"acknowledged":false,"lastRemindedAt":"2026-12-20T09:00:00Z"},
              {"noticeId":"n2","studentId":"s1","itemType":"test_item","urgent":false,"state":"closed","title":"قديم","sentAt":"2026-12-19T08:00:00Z",
               "closedAt":"2026-12-19T10:00:00Z","acknowledgementRequested":false,"acknowledged":true}]}""",
        ).withSession("t").forMembership("m1").childItems("s1", "open")
        assertEquals(listOf("n1", "n2"), items.map { it.noticeId })
        assertEquals(listOf(ChildItem.State.OPEN, ChildItem.State.CLOSED), items.map { it.state })
        assertNotNull(items[0].lastRemindedAt)
        assertNull(items[1].lastRemindedAt)
        assertEquals("https://manbitna.com/api/v1/m/m1/inbox/child-items?studentId=s1&state=open&kinds=true", requests.single())
    }

    @Test
    fun aLinkNamesItsChildItemOnlyForAChildSpecificNotice() = runBlocking {
        val plain = inbox("""{"membershipId":"m1","noticeId":"n1","childItem":null}""").resolveLink("x")
        assertNull(plain.childItem)
        val item = inbox("""{"membershipId":"m1","noticeId":"n1","childItem":{"studentId":"s1","itemType":"test_item"}}""").resolveLink("x", "01940000-0000-7000-8000-000000000042")
        assertEquals("s1", item.childItem?.studentId)
        assertEquals("https://manbitna.com/api/v1/inbox/links/x?d=01940000-0000-7000-8000-000000000042", requests.last())
    }

    @Test
    fun onlyTheUrgentPushNamesItsChannel() {
        assertEquals(inboxUrgentChannel, inboxChannelFor(mapOf("channel" to "presence_urgent", "category" to "urgent_presence_requests")))
        assertEquals(inboxAlertChannel, inboxChannelFor(mapOf("category" to "school_notices")))
        assertEquals(inboxAlertChannel, inboxChannelFor(mapOf("channel" to "something_else")))
    }

    @Test
    fun settingsKnowTheNewCategoriesAndStillIgnoreUnknownOnes() {
        listOf("urgent_presence_requests", "teacher_notes", "extra_sessions", "school_notices").forEach {
            assertNotNull(it, notificationCategoryLabel(it))
        }
        assertNull(notificationCategoryLabel("a_category_from_a_newer_school"))
    }
}
