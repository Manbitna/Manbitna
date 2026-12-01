package com.manbitna.api.demo

import com.manbitna.api.Problem
import com.manbitna.api.ProblemException
import com.manbitna.api.manbitnaJson
import io.ktor.client.HttpClient
import io.ktor.client.call.body
import io.ktor.client.request.HttpRequestBuilder
import io.ktor.client.request.get
import io.ktor.client.request.header
import io.ktor.client.request.parameter
import io.ktor.client.request.post
import io.ktor.client.request.setBody
import io.ktor.client.statement.HttpResponse
import io.ktor.client.statement.bodyAsText
import io.ktor.http.ContentType
import io.ktor.http.HttpHeaders
import io.ktor.http.HttpStatusCode
import io.ktor.http.contentType
import io.ktor.http.isSuccess
import kotlinx.serialization.SerialName
import kotlinx.serialization.Serializable

/** Contract of the 010 Demo School API (`specs/010-demo-school/contracts/openapi.yaml`). */
interface DemoApi {
    /** Returns null when the server answers 404 (not a demo deployment). */
    suspend fun personas(visitToken: String? = null): DemoPersonasResponse?
    suspend fun enter(persona: String, visitToken: String? = null): DemoSession
    suspend fun switchRole(persona: String, visitToken: String): DemoSession
    suspend fun startOver(visitToken: String, persona: String? = null): DemoSession
    suspend fun mailbox(cursor: String? = null): DemoMailboxPage
}

@Serializable
data class DemoTryItem(
    val title: String,
    val path: String,
)

@Serializable
data class DemoPersona(
    val key: String,
    val name: String,
    val role: String,
    val description: String,
    @SerialName("try") val tryItems: List<DemoTryItem> = emptyList(),
)

@Serializable
data class DemoPersonasResponse(
    @SerialName("has_copy") val hasCopy: Boolean,
    val personas: List<DemoPersona>,
)

@Serializable
data class DemoPersonaRequest(
    val persona: String,
)

@Serializable
data class DemoSession(
    @SerialName("session_token") val sessionToken: String,
    @SerialName("visit_token") val visitToken: String,
    @SerialName("membership_id") val membershipId: String,
    val persona: String,
)

@Serializable
data class DemoMailboxMessage(
    val id: String,
    val kind: String,
    val recipient: String,
    val subject: String,
    val body: String,
    @SerialName("created_at") val createdAt: String,
)

@Serializable
data class DemoMailboxPage(
    val messages: List<DemoMailboxMessage>,
    @SerialName("next_cursor") val nextCursor: String? = null,
)

class KtorDemoApi internal constructor(
    private val base: String,
    private val client: HttpClient,
    private val tokenProvider: suspend () -> String?,
    private val languageProvider: () -> String,
) : DemoApi {
    override suspend fun personas(visitToken: String?): DemoPersonasResponse? {
        val response = client.get("$base/demo/personas") {
            applyHeaders(authenticated = false, visitToken = visitToken)
        }
        if (response.status == HttpStatusCode.NotFound) return null
        return decode(response)
    }

    override suspend fun enter(persona: String, visitToken: String?): DemoSession =
        decode(client.post("$base/demo/enter") {
            applyHeaders(authenticated = false, visitToken = visitToken)
            contentType(ContentType.Application.Json)
            setBody(DemoPersonaRequest(persona))
        })

    override suspend fun switchRole(persona: String, visitToken: String): DemoSession =
        decode(client.post("$base/demo/role") {
            applyHeaders(authenticated = true, visitToken = visitToken)
            contentType(ContentType.Application.Json)
            setBody(DemoPersonaRequest(persona))
        })

    override suspend fun startOver(visitToken: String, persona: String?): DemoSession =
        decode(client.post("$base/demo/start-over") {
            applyHeaders(authenticated = true, visitToken = visitToken)
            if (persona != null) {
                contentType(ContentType.Application.Json)
                setBody(DemoPersonaRequest(persona))
            }
        })

    override suspend fun mailbox(cursor: String?): DemoMailboxPage =
        decode(client.get("$base/demo/mailbox") {
            applyHeaders(authenticated = true, visitToken = null)
            cursor?.let { parameter("cursor", it) }
        })

    private suspend fun HttpRequestBuilder.applyHeaders(authenticated: Boolean, visitToken: String?) {
        header(HttpHeaders.AcceptLanguage, languageProvider())
        if (!visitToken.isNullOrBlank()) {
            header("X-Demo-Visit", visitToken)
        }
        if (authenticated) {
            tokenProvider()?.let { token ->
                header(HttpHeaders.Authorization, "Bearer $token")
            }
        }
    }

    private suspend inline fun <reified T> decode(response: HttpResponse): T {
        if (!response.status.isSuccess()) {
            val raw = response.bodyAsText()
            val problem = runCatching { manbitnaJson.decodeFromString<Problem>(raw) }.getOrElse {
                Problem(
                    title = raw.ifBlank { response.status.description },
                    status = response.status.value,
                    code = "http_${response.status.value}",
                )
            }
            throw ProblemException(problem)
        }
        return response.body()
    }
}
