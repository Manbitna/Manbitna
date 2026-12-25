package com.manbitna.app.api

import com.manbitna.app.home.DataPage
import org.json.JSONArray
import org.json.JSONObject

/** One row of the activities list; `agreed` is null when the families are not asked. */
data class ActivitySummary(
    val id: String, val name: String, val place: String, val day: String, val state: String,
    val invited: Int, val agreed: Int?, val unanswered: Int?,
)

data class ActivityGuardian(val id: String, val name: String, val phone: String?)

data class ActivityStudent(
    val id: String, val name: String, val group: String,
    /** agree, decline, none or not_asked. */
    val answer: String,
    val note: String?, val guardian: String?, val guardians: List<ActivityGuardian>,
    val noGuardian: Boolean, val adult: Boolean, val channel: String?, val answeredAt: String?,
    /** An invitation is with the family. */
    val invited: Boolean = false,
    /** YYYY-MM-DD. */
    val birthDate: String? = null,
)

data class ActivitySupervisor(val id: String, val personId: String, val name: String, val kindLabel: String, val reply: String, val clashes: List<String>, val asked: Boolean = true)

data class ActivityDetail(
    val summary: ActivitySummary,
    val starts: String, val ends: String, val description: String?, val bring: String?,
    val consentRequired: Boolean, val replyBy: String?, val declined: Int,
    val students: List<ActivityStudent>, val supervisors: List<ActivitySupervisor>, val canRecord: Boolean,
    val canInvite: Boolean = false, val canRemind: Boolean = false, val canAsk: Boolean = false,
    val groups: List<ActivityGroup> = emptyList(),
    /** `supervisors` or `families` still to create. */
    val newGroups: List<String> = emptyList(), val chatEnabled: Boolean = true,
    /** Published and not over: it can be edited or cancelled (047 US6). */
    val canChange: Boolean = false, val cancelReason: String? = null,
)

/** One of an activity's group chats (047 US5). */
data class ActivityGroup(val kind: String, val conversationId: String, val members: Int)

/** What could be done after publishing; reading it sends nothing. */
data class NextSteps(
    val invite: Int, val inviteUnreachable: Int, val ask: Int, val askUnreachable: Int,
    val supervisorsGroup: Boolean, val familiesGroup: Boolean,
)

data class SupervisedStudent(val name: String, val group: String, val answer: String, val note: String?)

/** One activity as its supervisor reads it (047 US4); [students] is empty until they accept. */
data class Supervision(
    val activityId: String, val name: String, val place: String, val day: String, val starts: String, val ends: String,
    val description: String?, val bring: String?, val state: String,
    /** accepted, declined or none. */
    val reply: String, val canReply: Boolean, val students: List<SupervisedStudent>?,
    val cancelReason: String? = null,
)

/** One child's invitation as their guardian reads it (047 US2). */
data class FamilyActivity(
    val noticeId: String, val studentId: String, val childName: String, val title: String, val name: String,
    val place: String, val day: String, val starts: String, val ends: String, val description: String?, val bring: String?,
    val consentRequired: Boolean, val replyBy: String?,
    /** agree, decline, or null while unanswered. */
    val answer: String?, val note: String?, val canAnswer: Boolean,
    val cancelReason: String? = null,
)

data class ActivityChoice(val id: String, val name: String, val detail: String)

data class ActivityOptions(val groups: List<ActivityChoice>, val students: List<ActivityChoice>, val supervisors: List<ActivityChoice>)

data class ActivityInput(
    val clientId: String,
    val name: String, val place: String, val day: String, val starts: String, val ends: String,
    val description: String, val bring: String, val consentRequired: Boolean, val replyBy: String?,
    val groupIds: Set<String>, val studentIds: Set<String>, val supervisorIds: Set<String>,
)

/** The direction's activities (047 US1, US3): prepare, publish, record an answer and print. */
interface ActivitiesApi {
    suspend fun browse(query: Map<String, String>, cursor: String?): DataPage<ActivitySummary>
    suspend fun options(): ActivityOptions
    suspend fun detail(id: String): ActivityDetail
    suspend fun create(input: ActivityInput): ActivityDetail
    suspend fun update(id: String, input: ActivityInput): ActivityDetail
    suspend fun publish(id: String)
    /** Cancels a published activity and tells everyone invited or asked (047 US6). */
    suspend fun cancel(id: String, reason: String)
    suspend fun discard(id: String)
    suspend fun record(id: String, clientId: String, studentId: String, agrees: Boolean, note: String, guardianId: String?, channel: String)
    suspend fun printList(body: JSONObject): ByteArray
    suspend fun printActivity(id: String, invited: Boolean, phones: Boolean): ByteArray

    /** Invites the families not invited yet; returns how many pupils it reached. */
    suspend fun invite(id: String): Int
    /** Reminds the unanswered, or one pupil's family. */
    suspend fun remind(id: String, studentId: String?): Int
    /** The guardian's invitations; [openOnly] keeps today and later (Home). */
    suspend fun invitations(studentId: String?, openOnly: Boolean): List<FamilyActivity>
    suspend fun answer(noticeId: String, clientId: String, agrees: Boolean, note: String): FamilyActivity

    suspend fun nextSteps(id: String): NextSteps
    /** Runs the ticked steps; what is already done is skipped. */
    suspend fun runNext(id: String, invite: Boolean, ask: Boolean, supervisorsGroup: Boolean, familiesGroup: Boolean)
    /** [kind] is `supervisors` or `families`. */
    suspend fun createGroup(id: String, kind: String)

    /** Asks the supervisors not asked yet; returns how many. */
    suspend fun ask(id: String): Int
    /** The direction's record of a supervisor's reply. */
    suspend fun recordReply(id: String, clientId: String, supervisorId: String, accepted: Boolean)
    /** The person's own supervisions (047 US4). */
    suspend fun supervisions(): List<Supervision>
    suspend fun supervision(id: String): Supervision
    suspend fun reply(id: String, clientId: String, accepted: Boolean): Supervision
}

class HttpActivitiesApi(baseUrl: String, membershipId: String, token: String, language: () -> String? = { null }) : ActivitiesApi {
    private val http = MembershipHttp(baseUrl, membershipId, token, language)

    override suspend fun browse(query: Map<String, String>, cursor: String?): DataPage<ActivitySummary> {
        val answer = http.get("/activities", "view" to query["view"], "q" to query["q"])
        return DataPage(
            answer.list("items").mapJson(::parseSummary), null,
            answer.list("views").mapJson { it.getString("key") to it.getInt("count") }, answer.optInt("total"),
        )
    }

    override suspend fun options(): ActivityOptions = http.get("/activities/options").let { o ->
        ActivityOptions(
            o.list("groups").mapJson { ActivityChoice(it.getString("id"), it.optString("label"), it.optInt("students").toString()) },
            o.list("students").mapJson { ActivityChoice(it.getString("id"), it.optString("name"), it.optString("group")) },
            o.list("supervisors").mapJson { ActivityChoice(it.getString("person_id"), it.optString("name"), it.optString("kind_label")) },
        )
    }

    override suspend fun detail(id: String): ActivityDetail = parseDetail(http.get("/activities/$id"))

    private fun body(i: ActivityInput) = JSONObject()
        .put("client_id", i.clientId).put("name", i.name).put("place", i.place).put("day", i.day)
        .put("starts", i.starts).put("ends", i.ends).put("description", i.description).put("bring", i.bring)
        .put("consent_required", i.consentRequired).put("reply_by", i.replyBy ?: JSONObject.NULL)
        .put("group_ids", JSONArray(i.groupIds.toList())).put("student_ids", JSONArray(i.studentIds.toList()))
        .put("supervisors", JSONArray(i.supervisorIds.map { JSONObject().put("person_id", it) }))

    override suspend fun create(input: ActivityInput): ActivityDetail =
        parseDetail(JSONObject(http.request("POST", "/activities", body(input))))

    override suspend fun update(id: String, input: ActivityInput): ActivityDetail =
        parseDetail(JSONObject(http.request("PUT", "/activities/$id", body(input))))

    override suspend fun publish(id: String) {
        http.request("POST", "/activities/$id/publish", JSONObject())
    }

    override suspend fun cancel(id: String, reason: String) {
        http.request("POST", "/activities/$id/cancel", JSONObject().put("reason", reason))
    }

    override suspend fun discard(id: String) {
        // 204: the client wants JSON text back, and an empty body passes.
        http.request("DELETE", "/activities/$id")
    }

    override suspend fun record(id: String, clientId: String, studentId: String, agrees: Boolean, note: String, guardianId: String?, channel: String) {
        http.request(
            "POST", "/activities/$id/answers",
            JSONObject().put("client_id", clientId).put("student_id", studentId).put("answer", if (agrees) "agree" else "decline")
                .put("note", note).put("guardian_id", guardianId ?: JSONObject.NULL).put("channel", channel),
        )
    }

    override suspend fun printList(body: JSONObject): ByteArray =
        http.request("POST", "/activities/print", body, pdf = true).toByteArray(Charsets.ISO_8859_1)

    override suspend fun printActivity(id: String, invited: Boolean, phones: Boolean): ByteArray =
        http.request("POST", "/activities/$id/print", JSONObject().put("scope", if (invited) "invited" else "participants").put("phones", phones), pdf = true)
            .toByteArray(Charsets.ISO_8859_1)

    override suspend fun invite(id: String): Int =
        JSONObject(http.request("POST", "/activities/$id/invitations", JSONObject())).optInt("sent")

    override suspend fun remind(id: String, studentId: String?): Int =
        JSONObject(http.request("POST", "/activities/$id/reminders", JSONObject().apply { studentId?.let { put("student_id", it) } })).optInt("sent")

    override suspend fun invitations(studentId: String?, openOnly: Boolean): List<FamilyActivity> =
        http.get("/activities/invitations", "studentId" to studentId, "state" to "open".takeIf { openOnly })
            .list("items").mapJson(::parseInvitation)

    override suspend fun answer(noticeId: String, clientId: String, agrees: Boolean, note: String): FamilyActivity = parseInvitation(
        JSONObject(
            http.request(
                "POST", "/activities/invitations/$noticeId/answer",
                JSONObject().put("client_id", clientId).put("answer", if (agrees) "agree" else "decline").put("note", note),
            ),
        ),
    )

    override suspend fun nextSteps(id: String): NextSteps = http.get("/activities/$id/next").let { o ->
        NextSteps(
            o.optInt("invite"), o.optInt("invite_unreachable"), o.optInt("ask"), o.optInt("ask_unreachable"),
            o.optBoolean("supervisors_group"), o.optBoolean("families_group"),
        )
    }

    override suspend fun runNext(id: String, invite: Boolean, ask: Boolean, supervisorsGroup: Boolean, familiesGroup: Boolean) {
        http.request(
            "POST", "/activities/$id/next",
            JSONObject().put("invite", invite).put("ask", ask).put("supervisors_group", supervisorsGroup).put("families_group", familiesGroup),
        )
    }

    override suspend fun createGroup(id: String, kind: String) {
        http.request("POST", "/activities/$id/groups", JSONObject().put("kind", kind))
    }

    override suspend fun ask(id: String): Int =
        JSONObject(http.request("POST", "/activities/$id/supervisor-requests", JSONObject())).optInt("sent")

    override suspend fun recordReply(id: String, clientId: String, supervisorId: String, accepted: Boolean) {
        http.request(
            "POST", "/activities/$id/supervisor-record",
            JSONObject().put("client_id", clientId).put("supervisor_id", supervisorId).put("accepted", accepted),
        )
    }

    override suspend fun supervisions(): List<Supervision> = http.get("/activities/supervising").list("items").mapJson(::parseSupervision)

    override suspend fun supervision(id: String): Supervision = parseSupervision(http.get("/activities/supervising/$id"))

    override suspend fun reply(id: String, clientId: String, accepted: Boolean): Supervision = parseSupervision(
        JSONObject(http.request("POST", "/activities/$id/supervisor-reply", JSONObject().put("client_id", clientId).put("accepted", accepted))),
    )
}

private fun parseSupervision(o: JSONObject) = Supervision(
    o.getString("activity_id"), o.optString("name"), o.optString("place"), o.optString("day"), o.optString("starts"), o.optString("ends"),
    o.str("description"), o.str("bring"), o.optString("state"), o.optString("reply"), o.optBoolean("can_reply"),
    o.optJSONArray("students")?.let {
        o.list("students").mapJson { s -> SupervisedStudent(s.optString("name"), s.optString("group"), s.optString("answer"), s.str("note")) }
    },
    o.str("cancel_reason"),
)

private fun parseInvitation(o: JSONObject) = FamilyActivity(
    o.getString("notice_id"), o.getString("student_id"), o.optString("child_name"), o.optString("title"), o.optString("name"),
    o.optString("place"), o.optString("day"), o.optString("starts"), o.optString("ends"), o.str("description"), o.str("bring"),
    o.optBoolean("consent_required"), o.str("reply_by"), o.str("answer"), o.str("note"), o.optBoolean("can_answer"), o.str("cancel_reason"),
)

private fun parseSummary(o: JSONObject) = ActivitySummary(
    o.getString("id"), o.optString("name"), o.optString("place"), o.optString("day"), o.optString("state"),
    o.optInt("invited"), o.int("agreed"), o.int("unanswered"),
)

internal fun parseDetail(o: JSONObject) = ActivityDetail(
    parseSummary(o),
    o.optString("starts"), o.optString("ends"), o.str("description"), o.str("bring"),
    o.optBoolean("consent_required"), o.str("reply_by"), o.optInt("declined"),
    o.list("students").mapJson { s ->
        ActivityStudent(
            s.getString("student_id"), s.optString("name"), s.optString("group"), s.optString("answer"), s.str("note"), s.str("guardian"),
            s.list("guardians").mapJson { g -> ActivityGuardian(g.getString("id"), g.optString("name"), g.str("phone")) },
            s.optBoolean("no_guardian"), s.optBoolean("adult"), s.str("channel"), s.str("answered_at"), s.optBoolean("invited"), s.str("birth_date"),
        )
    },
    o.list("supervisors").mapJson { s ->
        ActivitySupervisor(s.getString("id"), s.getString("person_id"), s.optString("name"), s.optString("kind_label"), s.optString("reply"), s.list("clash_labels").strings(), s.optBoolean("asked", true))
    },
    o.optBoolean("can_record"), o.optBoolean("can_invite"), o.optBoolean("can_remind"), o.optBoolean("can_ask"),
    o.optJSONArray("groups")?.let { o.list("groups").mapJson { g -> ActivityGroup(g.getString("kind"), g.getString("conversation_id"), g.optInt("members")) } }.orEmpty(),
    o.optJSONArray("new_groups")?.let { o.list("new_groups").strings() }.orEmpty(), o.optBoolean("chat_enabled", true),
    o.optBoolean("can_change"), o.str("cancel_reason"),
)
