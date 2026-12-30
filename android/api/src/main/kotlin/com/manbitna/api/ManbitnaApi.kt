package com.manbitna.api

import com.manbitna.api.demo.DemoApi
import com.manbitna.api.demo.KtorDemoApi
import com.manbitna.api.inbox.InboxApi
import io.ktor.client.HttpClient
import io.ktor.client.call.body
import io.ktor.client.engine.HttpClientEngine
import io.ktor.client.plugins.contentnegotiation.ContentNegotiation
import io.ktor.client.plugins.HttpTimeout
import io.ktor.client.plugins.api.createClientPlugin
import io.ktor.client.request.HttpRequestBuilder
import io.ktor.client.request.delete
import io.ktor.client.request.get
import io.ktor.client.request.header
import io.ktor.client.request.parameter
import io.ktor.client.request.patch
import io.ktor.client.request.post
import io.ktor.client.request.put
import io.ktor.client.request.setBody
import io.ktor.client.statement.HttpResponse
import io.ktor.client.statement.bodyAsText
import io.ktor.client.statement.request
import io.ktor.http.ContentType
import io.ktor.http.HttpHeaders
import io.ktor.http.URLBuilder
import io.ktor.http.contentType
import io.ktor.http.encodedPath
import io.ktor.http.isSuccess
import io.ktor.serialization.kotlinx.json.json
import kotlinx.serialization.json.Json
import java.util.UUID

/** Contract of the 001 JSON API (`specs/001-school-workspace-access/contracts/openapi.yaml`). */
interface ManbitnaApi {
    // Auth
    suspend fun requestCode(email: String): CodeRequestAccepted
    suspend fun verifyCode(email: String, code: String, deviceLabel: String): SessionResponse
    suspend fun acceptInvitation(token: String, deviceLabel: String): SessionResponse
    suspend fun signOut()
    suspend fun signOutAll()
    suspend fun listMySessions(): List<AccountSession>

    // Context & homes
    suspend fun me(): Me
    suspend fun updatePreferences(update: PreferencesUpdate): Me
    suspend fun context(membershipId: String): MembershipContext
    suspend fun home(membershipId: String): Home
    suspend fun children(membershipId: String): List<ChildSummary>

    // Branding & settings
    suspend fun brandingCatalog(): BrandingCatalog
    suspend fun settings(membershipId: String): SchoolSettings
    suspend fun updateSettings(membershipId: String, update: SettingsUpdate): SchoolSettings
    suspend fun uploadLogo(membershipId: String, bytes: ByteArray, contentType: String): SchoolIdentity
    suspend fun deleteLogo(membershipId: String): SchoolIdentity
    suspend fun campuses(membershipId: String): List<Campus>
    suspend fun createCampus(membershipId: String, name: String): Campus
    suspend fun archiveCampus(membershipId: String, campusId: String, reason: String): Campus

    // People & invitations
    suspend fun people(
        membershipId: String,
        q: String? = null,
        role: String? = null,
        status: String? = null,
        cursor: String? = null,
    ): PeoplePage
    /** The people of the data view (046): `view`, `q`, `show`, `role`, `cursor`. */
    suspend fun peopleList(membershipId: String, query: Map<String, String>): PeoplePage = PeoplePage(emptyList())
    suspend fun createPerson(membershipId: String, body: PersonCreate): Person
    suspend fun updatePersonEmail(membershipId: String, personId: String, email: String?): Person
    suspend fun createInvitation(membershipId: String, body: InvitationCreate): Invitation

    /** As [createInvitation], also saying whether this call made it: an earlier one is returned untouched (057). */
    suspend fun inviteOnce(membershipId: String, body: InvitationCreate): Pair<Invitation, Boolean> =
        createInvitation(membershipId, body) to true
    /** 057 FR-010: with [preview] nothing is sent and the answer is the summary to confirm. */
    suspend fun inviteMany(membershipId: String, body: InviteMany, preview: Boolean): InviteManyResult = error("Unavailable")
    suspend fun revokeInvitation(membershipId: String, invitationId: String, reason: String): Invitation
    suspend fun resendInvitation(membershipId: String, invitationId: String): Invitation

    // Memberships
    suspend fun endMembership(membershipId: String, targetMembershipId: String, endsOn: String, reason: String): PersonMembership
    suspend fun endMemberSessions(membershipId: String, targetMembershipId: String, reason: String)

    // Grants
    suspend fun grants(membershipId: String): List<Grant>
    suspend fun createGrant(membershipId: String, body: GrantCreate): Grant
    suspend fun revokeGrant(membershipId: String, grantId: String, reason: String): Grant

    // Audit
    suspend fun audit(
        membershipId: String,
        personId: String? = null,
        action: String? = null,
        from: String? = null,
        to: String? = null,
        cursor: String? = null,
    ): AuditPage

    // Support grants

    // Operator access (053): the school's side, then the operator's own.
    suspend fun schoolAccesses(membershipId: String): List<SchoolAccessRecord>
    suspend fun endSchoolAccess(membershipId: String, accessId: String)
    suspend fun operatorAccesses(): List<OperatorAccess>
    suspend fun operatorMembers(accessId: String, search: String? = null): List<OperatorMember>
    suspend fun enterAccess(accessId: String, membershipId: String?): OperatorSession
    suspend fun endOperatorAccess(accessId: String)
}

val manbitnaJson: Json = Json {
    ignoreUnknownKeys = true
    encodeDefaults = false
    explicitNulls = false
}

/** Sees every finished call of [KtorManbitnaApi]: route template and status only (032 FR-011, FR-014). */
fun interface ApiObserver {
    fun onCall(route: String, status: Int, requestId: String?, clientRequestId: String?)
}

const val CLIENT_REQUEST_ID = "X-Client-Request-ID"
const val REQUEST_ID = "X-Request-ID"

private val idSegment = Regex("^([0-9]+|[0-9a-fA-F]{8}-[0-9a-fA-F-]{27}|[0-9a-fA-F]{16,})$")

/** `/m/<uuid>/students/42` becomes `/m/:id/students/:id`, so no identifier reaches a report. */
fun routeTemplate(path: String): String =
    path.split('/').joinToString("/") { if (idSegment.matches(it)) ":id" else it }

/** Ktor implementation of [ManbitnaApi] with bearer auth, Accept-Language, and RFC 9457 error decoding. */
class KtorManbitnaApi(
    baseUrl: String,
    engine: HttpClientEngine,
    private val tokenProvider: suspend () -> String?,
    private val languageProvider: () -> String = { "ar" },
    observer: ApiObserver? = null,
) : ManbitnaApi {
    private val base = baseUrl.trimEnd('/')

    private val client = HttpClient(engine) {
        install(HttpTimeout)
        install(ContentNegotiation) {
            json(manbitnaJson)
        }
        install(createClientPlugin("ClientRequestId") {
            onRequest { request, _ -> request.header(CLIENT_REQUEST_ID, UUID.randomUUID().toString()) }
            onResponse { response ->
                DataRevision.record(response.request.method.value, response.status.value)
                observer?.onCall(
                    routeTemplate(response.request.url.encodedPath),
                    response.status.value,
                    response.headers[REQUEST_ID],
                    response.request.headers[CLIENT_REQUEST_ID],
                )
            }
        })
    }

    val inbox = InboxApi(base, client, tokenProvider, languageProvider)
    val demo: DemoApi = KtorDemoApi(base, client, tokenProvider, languageProvider)

    fun close() = client.close()

    suspend fun schoolLogo(path: String): ByteArray? {
        if (!path.matches(Regex("/logos/[0-9a-f-]{36}-[0-9a-f]{16}\\.(png|webp|svg)"))) return null
        val url = URLBuilder(base).apply { encodedPath = path }.build()
        val response = client.get(url)
        return if (response.status.isSuccess()) response.body() else null
    }

    private suspend fun HttpRequestBuilder.applyHeaders(authenticated: Boolean) {
        header(HttpHeaders.AcceptLanguage, languageProvider())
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
            throw ProblemException(problem, response.headers[REQUEST_ID])
        }
        return response.body()
    }

    private suspend fun expectNoContent(response: HttpResponse) {
        if (!response.status.isSuccess()) {
            decode<Unit>(response)
        }
    }

    override suspend fun requestCode(email: String): CodeRequestAccepted =
        decode(client.post("$base/auth/code/request") {
            applyHeaders(authenticated = false)
            contentType(ContentType.Application.Json)
            setBody(CodeRequest(email))
        })

    override suspend fun verifyCode(email: String, code: String, deviceLabel: String): SessionResponse =
        decode(client.post("$base/auth/code/verify") {
            applyHeaders(authenticated = false)
            contentType(ContentType.Application.Json)
            setBody(CodeVerify(email, code, deviceLabel))
        })

    override suspend fun acceptInvitation(token: String, deviceLabel: String): SessionResponse =
        decode(client.post("$base/auth/invitations/accept") {
            applyHeaders(authenticated = false)
            contentType(ContentType.Application.Json)
            setBody(InvitationAccept(token, deviceLabel))
        })

    override suspend fun signOut() {
        expectNoContent(client.post("$base/auth/sign-out") { applyHeaders(authenticated = true) })
    }

    override suspend fun signOutAll() {
        expectNoContent(client.post("$base/auth/sign-out-all") { applyHeaders(authenticated = true) })
    }

    override suspend fun listMySessions(): List<AccountSession> =
        decode<SessionList>(client.get("$base/auth/sessions") { applyHeaders(authenticated = true) }).sessions

    override suspend fun me(): Me =
        decode(client.get("$base/me") { applyHeaders(authenticated = true) })

    override suspend fun updatePreferences(update: PreferencesUpdate): Me =
        decode(client.patch("$base/me") {
            applyHeaders(authenticated = true)
            contentType(ContentType.Application.Json)
            setBody(update)
        })

    override suspend fun context(membershipId: String): MembershipContext =
        decode(client.get("$base/m/$membershipId/context") { applyHeaders(authenticated = true) })

    override suspend fun home(membershipId: String): Home =
        decode(client.get("$base/m/$membershipId/home") { applyHeaders(authenticated = true) })

    override suspend fun children(membershipId: String): List<ChildSummary> =
        decode(client.get("$base/m/$membershipId/children") { applyHeaders(authenticated = true) })

    override suspend fun brandingCatalog(): BrandingCatalog =
        decode(client.get("$base/branding/catalog") { applyHeaders(authenticated = false) })

    override suspend fun settings(membershipId: String): SchoolSettings =
        decode(client.get("$base/m/$membershipId/admin/settings") { applyHeaders(authenticated = true) })

    override suspend fun updateSettings(membershipId: String, update: SettingsUpdate): SchoolSettings =
        decode(client.patch("$base/m/$membershipId/admin/settings") {
            applyHeaders(authenticated = true)
            contentType(ContentType.Application.Json)
            setBody(update)
        })

    override suspend fun uploadLogo(membershipId: String, bytes: ByteArray, contentType: String): SchoolIdentity =
        decode(client.put("$base/m/$membershipId/admin/settings/logo") {
            applyHeaders(authenticated = true)
            contentType(ContentType.parse(contentType))
            setBody(bytes)
        })

    override suspend fun deleteLogo(membershipId: String): SchoolIdentity =
        decode(client.delete("$base/m/$membershipId/admin/settings/logo") { applyHeaders(authenticated = true) })

    override suspend fun campuses(membershipId: String): List<Campus> =
        decode(client.get("$base/m/$membershipId/admin/campuses") { applyHeaders(authenticated = true) })

    override suspend fun createCampus(membershipId: String, name: String): Campus =
        decode(client.post("$base/m/$membershipId/admin/campuses") {
            applyHeaders(authenticated = true)
            contentType(ContentType.Application.Json)
            setBody(CampusCreate(name))
        })

    override suspend fun archiveCampus(membershipId: String, campusId: String, reason: String): Campus =
        decode(client.post("$base/m/$membershipId/admin/campuses/$campusId/archive") {
            applyHeaders(authenticated = true)
            contentType(ContentType.Application.Json)
            setBody(ReasonBody(reason))
        })

    override suspend fun people(
        membershipId: String,
        q: String?,
        role: String?,
        status: String?,
        cursor: String?,
    ): PeoplePage = decode(client.get("$base/m/$membershipId/admin/people") {
        applyHeaders(authenticated = true)
        q?.takeIf { it.isNotBlank() }?.let { parameter("q", it) }
        role?.takeIf { it.isNotBlank() }?.let { parameter("role", it) }
        status?.takeIf { it.isNotBlank() }?.let { parameter("status", it) }
        cursor?.takeIf { it.isNotBlank() }?.let { parameter("cursor", it) }
    })

    override suspend fun peopleList(membershipId: String, query: Map<String, String>): PeoplePage =
        decode(client.get("$base/m/$membershipId/admin/people") {
            applyHeaders(authenticated = true)
            query.forEach { (key, value) -> parameter(key, value) }
        })

    override suspend fun createPerson(membershipId: String, body: PersonCreate): Person =
        decode(client.post("$base/m/$membershipId/admin/people") {
            applyHeaders(authenticated = true)
            contentType(ContentType.Application.Json)
            setBody(body)
        })

    override suspend fun updatePersonEmail(membershipId: String, personId: String, email: String?): Person =
        decode(client.put("$base/m/$membershipId/admin/people/$personId/email") {
            applyHeaders(authenticated = true)
            contentType(ContentType.Application.Json)
            setBody(EmailUpdate(email))
        })

    override suspend fun createInvitation(membershipId: String, body: InvitationCreate): Invitation =
        decode(client.post("$base/m/$membershipId/admin/invitations") {
            applyHeaders(authenticated = true)
            contentType(ContentType.Application.Json)
            setBody(body)
        })

    override suspend fun inviteOnce(membershipId: String, body: InvitationCreate): Pair<Invitation, Boolean> {
        val response = client.post("$base/m/$membershipId/admin/invitations") {
            applyHeaders(authenticated = true)
            contentType(ContentType.Application.Json)
            setBody(body)
        }
        return decode<Invitation>(response) to (response.status.value == 201)
    }

    override suspend fun inviteMany(membershipId: String, body: InviteMany, preview: Boolean): InviteManyResult =
        decode(client.post("$base/m/$membershipId/admin/invitations/bulk${if (preview) "?preview=true" else ""}") {
            applyHeaders(authenticated = true)
            contentType(ContentType.Application.Json)
            setBody(body)
        })

    override suspend fun revokeInvitation(membershipId: String, invitationId: String, reason: String): Invitation =
        decode(client.post("$base/m/$membershipId/admin/invitations/$invitationId/revoke") {
            applyHeaders(authenticated = true)
            contentType(ContentType.Application.Json)
            setBody(ReasonBody(reason))
        })

    override suspend fun resendInvitation(membershipId: String, invitationId: String): Invitation =
        decode(client.post("$base/m/$membershipId/admin/invitations/$invitationId/resend") {
            applyHeaders(authenticated = true)
        })

    override suspend fun endMembership(
        membershipId: String,
        targetMembershipId: String,
        endsOn: String,
        reason: String,
    ): PersonMembership = decode(client.post("$base/m/$membershipId/admin/memberships/$targetMembershipId/end") {
        applyHeaders(authenticated = true)
        contentType(ContentType.Application.Json)
        setBody(EndMembership(endsOn, reason))
    })

    override suspend fun endMemberSessions(membershipId: String, targetMembershipId: String, reason: String) {
        expectNoContent(client.post("$base/m/$membershipId/admin/memberships/$targetMembershipId/end-sessions") {
            applyHeaders(authenticated = true)
            contentType(ContentType.Application.Json)
            setBody(ReasonBody(reason))
        })
    }

    override suspend fun grants(membershipId: String): List<Grant> =
        decode<GrantsPage>(client.get("$base/m/$membershipId/admin/grants") {
            applyHeaders(authenticated = true)
        }).items

    override suspend fun createGrant(membershipId: String, body: GrantCreate): Grant =
        decode(client.post("$base/m/$membershipId/admin/grants") {
            applyHeaders(authenticated = true)
            contentType(ContentType.Application.Json)
            setBody(body)
        })

    override suspend fun revokeGrant(membershipId: String, grantId: String, reason: String): Grant =
        decode(client.post("$base/m/$membershipId/admin/grants/$grantId/revoke") {
            applyHeaders(authenticated = true)
            contentType(ContentType.Application.Json)
            setBody(ReasonBody(reason))
        })

    override suspend fun audit(
        membershipId: String,
        personId: String?,
        action: String?,
        from: String?,
        to: String?,
        cursor: String?,
    ): AuditPage = decode(client.get("$base/m/$membershipId/admin/audit") {
        applyHeaders(authenticated = true)
        personId?.takeIf { it.isNotBlank() }?.let { parameter("person_id", it) }
        action?.takeIf { it.isNotBlank() }?.let { parameter("action", it) }
        from?.takeIf { it.isNotBlank() }?.let { parameter("from", it) }
        to?.takeIf { it.isNotBlank() }?.let { parameter("to", it) }
        cursor?.takeIf { it.isNotBlank() }?.let { parameter("cursor", it) }
    })

    override suspend fun schoolAccesses(membershipId: String): List<SchoolAccessRecord> =
        decode(client.get("$base/m/$membershipId/admin/operator-accesses") { applyHeaders(authenticated = true) })

    override suspend fun endSchoolAccess(membershipId: String, accessId: String) {
        expectNoContent(client.post("$base/m/$membershipId/admin/operator-accesses/$accessId/end") { applyHeaders(authenticated = true) })
    }

    override suspend fun operatorAccesses(): List<OperatorAccess> =
        decode(client.get("$base/operator/accesses") { applyHeaders(authenticated = true) })

    override suspend fun operatorMembers(accessId: String, search: String?): List<OperatorMember> =
        decode(client.get("$base/operator/accesses/$accessId/members") {
            applyHeaders(authenticated = true)
            search?.takeIf { it.isNotBlank() }?.let { parameter("q", it) }
        })

    override suspend fun enterAccess(accessId: String, membershipId: String?): OperatorSession =
        decode(client.post("$base/operator/accesses/$accessId/sessions") {
            applyHeaders(authenticated = true)
            contentType(ContentType.Application.Json)
            setBody(OperatorEntry(membershipId))
        })

    override suspend fun endOperatorAccess(accessId: String) {
        expectNoContent(client.post("$base/operator/accesses/$accessId/end") { applyHeaders(authenticated = true) })
    }
}
