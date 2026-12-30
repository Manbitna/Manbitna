package com.manbitna.api.inbox

import com.manbitna.api.Problem
import com.manbitna.api.ProblemException
import com.manbitna.api.inbox.generated.models.*
import com.manbitna.api.manbitnaJson
import io.ktor.client.HttpClient
import io.ktor.client.call.body
import io.ktor.client.plugins.timeout
import io.ktor.client.request.header
import io.ktor.client.request.parameter
import io.ktor.client.request.request
import io.ktor.client.request.setBody
import io.ktor.client.statement.bodyAsText
import io.ktor.http.ContentType
import io.ktor.http.HttpHeaders
import io.ktor.http.HttpMethod
import io.ktor.http.content.TextContent
import io.ktor.http.isSuccess
import kotlinx.serialization.Serializable
import kotlinx.serialization.encodeToString
import kotlinx.serialization.json.Json
import kotlinx.serialization.json.buildJsonObject
import kotlinx.serialization.json.put

@Serializable
data class NotificationCategory(
    val category: String,
    val mandatory: Boolean,
    /** Push. */
    val enabled: Boolean,
    val emailEnabled: Boolean,
)

@Serializable
data class NotificationCategories(val categories: List<NotificationCategory>, val emailAvailable: Boolean)

@Serializable
private data class NotificationCategoryUpdate(val category: String, val enabled: Boolean, val channel: String)

class InboxApi internal constructor(
    private val base: String,
    private val client: HttpClient,
    private val token: suspend () -> String?,
    private val language: () -> String,
) {
    // Explicit nulls preserve required nullable fields, including clearing a pin or an assignment.
    private val wireJson = Json(manbitnaJson) { explicitNulls = true }

    suspend fun resolveLink(locator: String, dispatchId: String? = null): LinkTarget =
        read("/inbox/links/$locator", "d" to dispatchId)

    fun withSession(bearerToken: String): InboxApi = InboxApi(base, client, { bearerToken }, language)

    fun forMembership(membershipId: String): Membership = Membership("/m/$membershipId/inbox")

    inner class Membership internal constructor(private val path: String) {
        suspend fun options(kind: String, cursor: String? = null, group: String? = null): Options =
            read("$path/options", "kind" to kind, "cursor" to cursor, "groupId" to group)

        suspend fun drafts(cursor: String? = null): Drafts = read("$path/drafts", "cursor" to cursor)
        suspend fun draft(id: String): Draft = read("$path/drafts/$id")
        suspend fun createDraft(input: DraftContent, key: String): Draft =
            write(HttpMethod.Post, "$path/drafts", key, input)
        suspend fun saveDraft(id: String, input: DraftUpdate, key: String): Draft =
            write(HttpMethod.Put, "$path/drafts/$id", key, input)
        suspend fun preview(id: String): Preview = request(HttpMethod.Post, "$path/drafts/$id/preview")
        suspend fun publish(id: String, input: Publish, key: String): NoticeRef =
            write(HttpMethod.Post, "$path/drafts/$id/publish", key, input)

        suspend fun notices(view: String, child: String?, cursor: String? = null): NoticePage =
            read("$path/notices", "view" to view, "childId" to child, "cursor" to cursor)
        suspend fun notice(id: String): NoticeDetail = read("$path/notices/$id", "actions" to "1")
        /** Child-specific items for a guardian: [state] is `open` or `all`, [studentId] narrows to one child. */
        suspend fun childItems(studentId: String? = null, state: String = "all"): List<ChildItem> =
            read<ChildItems>("$path/child-items", "studentId" to studentId, "state" to state, "kinds" to "true").items
        suspend fun opened(id: String, sequence: Int, key: String): Receipt =
            write(HttpMethod.Post, "$path/notices/$id/opened", key, Open(sequence))
        suspend fun acknowledge(id: String, sequence: Int, key: String): Receipt =
            write(HttpMethod.Post, "$path/notices/$id/acknowledgements", key, Open(sequence))
        suspend fun history(id: String, cursor: String? = null): History =
            read("$path/notices/$id/history", "cursor" to cursor)
        /** [q] narrows to a recipient's name or a pupil's (FR-019). */
        suspend fun recipients(id: String, cursor: String? = null, view: String? = null, q: String? = null): StatusPage =
            read("$path/notices/$id/recipients", "cursor" to cursor, "view" to view, "q" to q?.ifBlank { null })
        /** 046: the PDF of a list, `notices/{id}/recipients`; [state] is the openapi `ListPrint` body. */
        suspend fun printList(list: String, state: String): ByteArray = request(HttpMethod.Post, "$path/$list/print", json = state)
        suspend fun remind(id: String, sequence: Int, key: String): ReminderResult =
            write(HttpMethod.Post, "$path/notices/$id/reminders", key, Reminder(sequence))
        suspend fun call(id: String, recipient: String, input: Call, key: String): CallResult =
            write(HttpMethod.Post, "$path/notices/$id/recipients/$recipient/calls", key, input)
        suspend fun correct(id: String, input: Correction, key: String): NoticeRef =
            write(HttpMethod.Post, "$path/notices/$id/corrections", key, input)
        suspend fun archive(id: String, input: Archive, key: String): NoticeRef =
            write(HttpMethod.Post, "$path/notices/$id/archive", key, input)

        suspend fun threads(view: String, cursor: String? = null): ThreadPage =
            read("$path/threads", "view" to view, "cursor" to cursor)
        suspend fun thread(id: String, cursor: String? = null): ThreadDetail =
            read("$path/threads/$id", "cursor" to cursor)
        suspend fun startThread(input: ThreadInput, key: String): ThreadRef =
            write(HttpMethod.Post, "$path/threads", key, input)
        suspend fun review(id: String, input: Review, key: String): ThreadDetail =
            write(HttpMethod.Post, "$path/threads/$id/reviews", key, input)
        suspend fun message(id: String, input: Message, key: String): ThreadRef =
            write(HttpMethod.Post, "$path/threads/$id/messages", key, input)
        suspend fun assign(id: String, input: Assignment, key: String): ThreadRef =
            write(HttpMethod.Put, "$path/threads/$id/assignment", key, input)
        suspend fun resolve(id: String, key: String): ThreadRef =
            request(HttpMethod.Post, "$path/threads/$id/resolve", key = key)

        private val centerPath get() = "${path.removeSuffix("/inbox")}/notifications"
        suspend fun center(filter: String, cursor: String? = null): com.manbitna.api.notifications.generated.models.Page =
            read(centerPath, "filter" to filter, "cursor" to cursor)
        suspend fun openCenterAlert(id: String, key: String): com.manbitna.api.notifications.generated.models.OpenResult =
            request(HttpMethod.Post, "$centerPath/$id/open", key = key)
        suspend fun readAllCenterAlerts(key: String): com.manbitna.api.notifications.generated.models.Badge =
            request(HttpMethod.Post, "$centerPath/read-all", key = key)

        suspend fun notificationCategories(): NotificationCategories =
            read("${path.removeSuffix("/inbox")}/notification-preferences")
        /** [channel] is `push` or `email` (050). */
        suspend fun setNotificationCategory(category: String, enabled: Boolean, channel: String, key: String): NotificationCategories =
            write(HttpMethod.Put, "${path.removeSuffix("/inbox")}/notification-preferences", key,
                NotificationCategoryUpdate(category, enabled, channel))
        suspend fun preferences(): NotificationPreferences = read("$path/preferences")
        suspend fun registerDevice(fcmToken: String?, key: String): DeviceResult {
            val device = buildJsonObject {
                put("kind", if (fcmToken == null) "demo" else "fcm")
                if (fcmToken != null) put("token", fcmToken)
            }
            return write(HttpMethod.Post, "$path/devices", key, device)
        }
        suspend fun revokeDevice(id: String, key: String) {
            request<Unit>(HttpMethod.Delete, "$path/devices/$id", key = key)
        }

        suspend fun settings(): Settings = read("$path/settings")
        suspend fun setSettings(input: Settings, key: String): Settings =
            write(HttpMethod.Put, "$path/settings", key, input)
    }

    private suspend inline fun <reified T> read(path: String, vararg query: Pair<String, String?>): T =
        request(HttpMethod.Get, path, query = query)

    private suspend inline fun <reified B, reified T> write(
        method: HttpMethod, path: String, key: String, body: B,
    ): T = request(method, path, key = key, json = wireJson.encodeToString(body))

    private suspend inline fun <reified T> request(
        verb: HttpMethod,
        path: String,
        query: Array<out Pair<String, String?>> = emptyArray(),
        key: String? = null,
        json: String? = null,
    ): T {
        val response = client.request("$base$path") {
            method = verb
            timeout { requestTimeoutMillis = 12_000 }
            header(HttpHeaders.AcceptLanguage, language())
            token()?.let { header(HttpHeaders.Authorization, "Bearer $it") }
            key?.let { header("Idempotency-Key", it) }
            query.forEach { (name, value) -> if (value != null) parameter(name, value) }
            if (json != null) setBody(TextContent(json, ContentType.Application.Json))
        }
        if (!response.status.isSuccess()) {
            val raw = response.bodyAsText()
            val problem = runCatching { wireJson.decodeFromString<Problem>(raw) }
                .getOrElse { Problem(title = response.status.description, status = response.status.value,
                    code = "http_${response.status.value}") }
            throw ProblemException(problem)
        }
        return if (T::class == Unit::class) Unit as T else response.body()
    }
}
