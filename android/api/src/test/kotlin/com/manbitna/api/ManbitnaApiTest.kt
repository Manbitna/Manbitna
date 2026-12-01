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
}
