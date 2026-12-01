package com.manbitna.api.demo

import com.manbitna.api.KtorManbitnaApi
import com.manbitna.api.ProblemException
import io.ktor.client.engine.mock.MockEngine
import io.ktor.client.engine.mock.respond
import io.ktor.http.ContentType
import io.ktor.http.HttpHeaders
import io.ktor.http.HttpStatusCode
import io.ktor.http.headersOf
import kotlinx.coroutines.test.runTest
import kotlin.test.Test
import kotlin.test.assertEquals
import kotlin.test.assertFailsWith
import kotlin.test.assertNull
import kotlin.test.assertTrue

class DemoApiContractTest {
    @Test
    fun personasReturnsNullOn404ForProductServers() = runTest {
        val engine = MockEngine { respond("", HttpStatusCode.NotFound) }
        val api = KtorManbitnaApi("https://manbitna.com/api/v1", engine, tokenProvider = { null })
        assertNull(api.demo.personas())
    }

    @Test
    fun demoEndpointsFollowOpenApiContractAndHeaders() = runTest {
        val seenVisits = mutableListOf<String?>()
        val seenAuths = mutableListOf<String?>()
        val engine = MockEngine { request ->
            seenVisits += request.headers["X-Demo-Visit"]
            seenAuths += request.headers[HttpHeaders.Authorization]
            when (request.url.encodedPath) {
                "/api/v1/demo/personas" -> respond(
                    content = """
                        {
                          "has_copy": true,
                          "personas": [
                            {
                              "key": "director",
                              "name": "عبد الرحمن بن علي",
                              "role": "المدير",
                              "description": "يدير المدرسة",
                              "try": [{"title": "سجّل تلميذًا", "path": "/s/{slug}/director/students/new"}]
                            }
                          ]
                        }
                    """.trimIndent(),
                    status = HttpStatusCode.OK,
                    headers = headersOf(HttpHeaders.ContentType, ContentType.Application.Json.toString()),
                )
                "/api/v1/demo/enter" -> respond(
                    content = """{"session_token":"s1","visit_token":"v1","membership_id":"m1","persona":"director"}""",
                    status = HttpStatusCode.OK,
                    headers = headersOf(HttpHeaders.ContentType, ContentType.Application.Json.toString()),
                )
                "/api/v1/demo/role" -> respond(
                    content = """{"session_token":"s2","visit_token":"v1","membership_id":"m2","persona":"teacher"}""",
                    status = HttpStatusCode.OK,
                    headers = headersOf(HttpHeaders.ContentType, ContentType.Application.Json.toString()),
                )
                "/api/v1/demo/start-over" -> respond(
                    content = """{"type":"about:blank","title":"Ended","status":409,"code":"demo_copy_ended"}""",
                    status = HttpStatusCode.Conflict,
                    headers = headersOf(HttpHeaders.ContentType, "application/problem+json"),
                )
                "/api/v1/demo/mailbox" -> respond(
                    content = """
                        {
                          "messages": [
                            {
                              "id": "msg-1",
                              "kind": "invitation",
                              "recipient": "teacher@example.test",
                              "subject": "دعوة",
                              "body": "نص",
                              "created_at": "2026-12-01T10:00:00Z"
                            }
                          ],
                          "next_cursor": "c2"
                        }
                    """.trimIndent(),
                    status = HttpStatusCode.OK,
                    headers = headersOf(HttpHeaders.ContentType, ContentType.Application.Json.toString()),
                )
                else -> respond("", HttpStatusCode.NotFound)
            }
        }
        val api = KtorManbitnaApi("https://demo.manbitna.com/api/v1", engine, tokenProvider = { "tok-1" })

        val personas = api.demo.personas("v0")!!
        assertTrue(personas.hasCopy)
        assertEquals("director", personas.personas.single().key)
        assertEquals(1, personas.personas.single().tryItems.size)

        val entered = api.demo.enter("director")
        assertEquals("s1", entered.sessionToken)
        assertEquals("v1", entered.visitToken)

        val switched = api.demo.switchRole("teacher", "v1")
        assertEquals("teacher", switched.persona)
        assertEquals("m2", switched.membershipId)

        val err = assertFailsWith<ProblemException> { api.demo.startOver("v1", "teacher") }
        assertEquals("demo_copy_ended", err.problem.code)
        assertEquals(409, err.problem.status)

        val mail = api.demo.mailbox("c1")
        assertEquals("msg-1", mail.messages.single().id)
        assertEquals("c2", mail.nextCursor)

        assertEquals(listOf("v0", null, "v1", "v1", null), seenVisits)
        assertEquals(listOf(null, null, "Bearer tok-1", "Bearer tok-1", "Bearer tok-1"), seenAuths)
    }
}
