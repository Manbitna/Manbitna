package com.manbitna.app.inbox

import com.manbitna.api.KtorManbitnaApi
import io.ktor.client.engine.mock.MockEngine
import io.ktor.client.engine.mock.respond
import io.ktor.http.HttpHeaders
import io.ktor.http.HttpStatusCode
import io.ktor.http.headersOf
import java.util.concurrent.CopyOnWriteArrayList
import kotlinx.coroutines.runBlocking
import org.junit.Assert.assertEquals
import org.junit.Test

/** 046 T018: the bulk publish sends only the drafts that are ready, at most ten. Fictional data. */
class DraftsPublishTest {
    private val published = CopyOnWriteArrayList<String>()

    private val school = MockEngine { request ->
        val parts = request.url.encodedPath.split('/')
        val id = parts[parts.size - 2]
        val json = headersOf(HttpHeaders.ContentType, "application/json")
        when {
            id == "broken" -> respond("{}", HttpStatusCode.UnprocessableEntity, json)
            parts.last() == "publish" -> {
                published += id
                respond("""{"id":"00000000-0000-4000-8000-000000000001","sequence":1}""", HttpStatusCode.OK, json)
            }
            else -> {
                val pupils = if (id == "unreachable") {
                    ""","pupils":[{"studentId":"00000000-0000-4000-8000-000000000002","label":"x","recipientCount":0,"flagged":true}]"""
                } else {
                    ""
                }
                respond(
                    """{"schoolName":"s","classLabels":[],"recipientCount":3,"draftRevision":2,"audienceDigest":"d"$pupils}""",
                    HttpStatusCode.OK, json,
                )
            }
        }
    }

    @Test fun onlyReadyDraftsArePublished() = runBlocking {
        val membership = KtorManbitnaApi("https://example.test/api/v1", school, { "t" }).inbox.withSession("t").forMembership("m")
        val chosen = (listOf("ok", "broken", "unreachable") + List(9) { "n$it" }).map { it to it }

        val checked = checkDrafts(membership, chosen)
        assertEquals(10, checked.size)
        assertEquals(listOf("broken", "unreachable"), checked.filter { it.publish == null }.map { it.id })
        assertEquals(8 to 8, publishDrafts(membership, checked))
        assertEquals(listOf("ok") + List(7) { "n$it" }, published.toList())
    }
}
