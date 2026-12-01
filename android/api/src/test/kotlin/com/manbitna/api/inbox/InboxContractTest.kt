package com.manbitna.api.inbox

import com.manbitna.api.KtorManbitnaApi
import com.manbitna.api.ProblemException
import com.manbitna.api.inbox.generated.models.Call
import com.manbitna.api.inbox.generated.models.DraftContent
import com.manbitna.api.inbox.generated.models.Flags
import com.manbitna.api.inbox.generated.models.Problem
import com.manbitna.api.inbox.generated.models.Receipt
import com.manbitna.api.inbox.generated.models.Selection
import com.manbitna.api.manbitnaJson
import io.ktor.client.engine.mock.MockEngine
import io.ktor.client.engine.mock.respond
import io.ktor.http.HttpHeaders
import io.ktor.http.HttpMethod
import io.ktor.http.HttpStatusCode
import io.ktor.http.content.TextContent
import io.ktor.http.headersOf
import kotlinx.coroutines.test.runTest
import kotlinx.serialization.json.JsonNull
import kotlinx.serialization.json.jsonObject
import kotlin.test.Test
import kotlin.test.assertEquals
import kotlin.test.assertFailsWith
import kotlin.test.assertNull

class InboxContractTest {
    @Test
    fun decodesSharedResponseAndProblemUnderTheExactMembership() = runTest {
        val success = fixture("acknowledged.json")
        val problem = fixture("acknowledgement-unavailable.json")
        val expectedProblem = manbitnaJson.decodeFromString<Problem>(problem)
        var requests = 0
        val engine = MockEngine { request ->
            assertEquals(HttpMethod.Post, request.method)
            assertEquals("/api/v1/m/$membership/inbox/notices/$notice/acknowledgements", request.url.encodedPath)
            assertEquals("Bearer $token", request.headers[HttpHeaders.Authorization])
            assertEquals("en", request.headers[HttpHeaders.AcceptLanguage])
            assertEquals(command, request.headers["Idempotency-Key"])
            assertEquals("""{"sequence":1}""", (request.body as TextContent).text)
            if (requests++ == 0) {
                respond(problem, HttpStatusCode.Conflict, headersOf(HttpHeaders.ContentType, "application/problem+json"))
            } else {
                respond(success, HttpStatusCode.OK, headersOf(HttpHeaders.ContentType, "application/json"))
            }
        }
        val inbox = KtorManbitnaApi("https://manbitna.com/api/v1", engine, { "different-session" }, { "en" })
            .inbox.withSession(token).forMembership(membership)
        val error = assertFailsWith<ProblemException> { inbox.acknowledge(notice, 1, command) }
        assertEquals(expectedProblem.status, error.problem.status)
        assertEquals(expectedProblem.code, error.problem.code)
        assertEquals(expectedProblem.title, error.problem.title)
        val receipt = inbox.acknowledge(notice, 1, command)
        assertEquals(manbitnaJson.decodeFromString<Receipt>(success), receipt)
        assertEquals(Receipt.State.ACKNOWLEDGED, receipt.state)
    }

    @Test
    fun optionalAudienceFieldsStayAbsentAndRequiredNullsRoundTrip() = runTest {
        val engine = MockEngine { request ->
            val json = manbitnaJson.parseToJsonElement((request.body as TextContent).text).jsonObject
            assertEquals(JsonNull, json.getValue("flags").jsonObject["pinUntil"])
            assertNull(json.getValue("selection").jsonObject["groupIds"])
            respond(
                """{"id":"$notice","revision":1,"content":${(request.body as TextContent).text}}""",
                HttpStatusCode.Created,
                headersOf(HttpHeaders.ContentType, "application/json"),
            )
        }
        val inbox = KtorManbitnaApi("https://manbitna.com/api/v1", engine, { token }).inbox.forMembership(membership)
        val content = DraftContent("درس الغد في B2", Selection(Selection.Mode.ALL_STAFF), Flags(false, true, null))
        assertEquals(content, inbox.createDraft(content, command).content)
    }

    @Test
    fun anAuthorizedContactAttemptUsesTheNoticeRecipientAndChild() = runTest {
        val engine = MockEngine { request ->
            assertEquals(HttpMethod.Post, request.method)
            assertEquals("/api/v1/m/$membership/inbox/notices/$notice/recipients/$recipient/calls", request.url.encodedPath)
            assertEquals(command, request.headers["Idempotency-Key"])
            assertEquals("""{"childId":"$child"}""", (request.body as TextContent).text)
            respond(
                """{"attemptId":"$command","telUri":"tel:+12025550123"}""",
                HttpStatusCode.Created, headersOf(HttpHeaders.ContentType, "application/json"),
            )
        }
        val inbox = KtorManbitnaApi("https://manbitna.com/api/v1", engine, { token }).inbox.forMembership(membership)
        assertEquals("tel:+12025550123", inbox.call(notice, recipient, Call(child), command).telUri)
    }

    private fun fixture(name: String) = requireNotNull(javaClass.getResource("/$name")).readText()

    private companion object {
        const val membership = "00000000-0000-4000-8000-000000000001"
        const val notice = "00000000-0000-4000-8000-000000000002"
        const val command = "00000000-0000-4000-8000-000000000003"
        const val recipient = "00000000-0000-4000-8000-000000000004"
        const val child = "00000000-0000-4000-8000-000000000005"
        const val token = "fictional-test-token"
    }
}
