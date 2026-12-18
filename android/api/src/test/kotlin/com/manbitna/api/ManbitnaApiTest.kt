package com.manbitna.api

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

class ManbitnaApiTest {
    @Test
    fun attachesBearerTokenAndDecodesProblemDetails() = runTest {
        var seenAuth: String? = null
        var seenLang: String? = null
        val engine = MockEngine { request ->
            seenAuth = request.headers[HttpHeaders.Authorization]
            seenLang = request.headers[HttpHeaders.AcceptLanguage]
            when (request.url.encodedPath) {
                "/api/v1/auth/code/request" -> respond(
                    content = """{"resend_after_seconds":60}""",
                    status = HttpStatusCode.Accepted,
                    headers = headersOf(HttpHeaders.ContentType, ContentType.Application.Json.toString()),
                )
                "/api/v1/m/m1/admin/memberships/m2/end" -> respond(
                    content = """{"type":"about:blank","title":"لا يمكن إنهاء دور آخر مدير","status":409,"code":"last_manager"}""",
                    status = HttpStatusCode.Conflict,
                    headers = headersOf(HttpHeaders.ContentType, "application/problem+json"),
                )
                else -> respond("", HttpStatusCode.NotFound)
            }
        }
        val api = KtorManbitnaApi(
            baseUrl = "https://manbitna.com/api/v1",
            engine = engine,
            tokenProvider = { "secret-tok" },
            languageProvider = { "ar" },
        )

        val accepted = api.requestCode("amina@example.test")
        assertEquals(60, accepted.resendAfterSeconds)
        assertEquals(null, seenAuth)
        assertEquals("ar", seenLang)

        val err = assertFailsWith<ProblemException> {
            api.endMembership("m1", "m2", "2026-12-01", "leaving")
        }
        assertEquals("Bearer secret-tok", seenAuth)
        assertEquals("last_manager", err.problem.code)
        assertEquals(409, err.problem.status)
    }

    /** 032 FR-014: a fresh client id per call, the server id on the refusal, and no identifier in the route. */
    @Test
    fun sendsFreshClientRequestIdAndReportsRouteTemplates() = runTest {
        val sent = mutableListOf<String?>()
        val seen = mutableListOf<List<Any?>>()
        val engine = MockEngine { request ->
            sent += request.headers[CLIENT_REQUEST_ID]
            respond(
                content = """{"type":"about:blank","title":"x","status":500,"code":"boom"}""",
                status = HttpStatusCode.InternalServerError,
                headers = headersOf(HttpHeaders.ContentType to listOf("application/problem+json"), REQUEST_ID to listOf("req-9")),
            )
        }
        val api = KtorManbitnaApi(
            baseUrl = "https://manbitna.com/api/v1",
            engine = engine,
            tokenProvider = { null },
            observer = { route, status, requestId, clientId -> seen += listOf(route, status, requestId, clientId) },
        )
        val first = assertFailsWith<ProblemException> { api.home("0b1c2d3e-0000-4000-8000-000000000001") }
        assertFailsWith<ProblemException> { api.home("0b1c2d3e-0000-4000-8000-000000000001") }
        assertEquals("req-9", first.requestId)
        assertEquals(2, sent.toSet().size)
        assertEquals("/api/v1/m/:id/home", seen[0][0])
        assertEquals(500, seen[0][1])
        assertEquals("req-9", seen[0][2])
        assertEquals(sent[0], seen[0][3])
    }
}
