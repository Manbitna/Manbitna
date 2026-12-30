package com.manbitna.app.api

import org.json.JSONObject

/** A destination the server names in the home and search payloads (012 contract, `Target`). */
data class Target(val screen: String, val id: String?, val query: Map<String, String>, val webPath: String)

data class QuickAction(val id: String, val primary: Boolean, val target: Target)

data class SessionRef(val groupName: String, val start: String, val end: String)

data class RegisterRef(val session: SessionRef, val sessionId: String, val date: String)

data class Decision(
    val id: String,
    val count: Int,
    val overdue: Boolean,
    val primary: Boolean,
    val action: Target,
    val first: SessionRef?,
    val oldest: RegisterRef?,
    val remindSessionId: String?,
    val names: List<String>,
    val unverifiedGuardians: Int,
)

data class InfoLine(
    val id: String,
    val action: Target,
    val noticeId: String?,
    val families: Int,
    val opened: Int,
    val unread: Int,
    val firstName: String?,
    val firstEndsOn: String?,
    val total: Int,
)

data class AttendanceToday(
    val present: Int,
    val late: Int,
    val absent: Int,
    val excused: Int,
    val marked: Int,
    val expected: Int,
    val detailsTarget: Target,
    val absentTarget: Target,
)

data class UpcomingSession(val start: String, val end: String, val groupName: String, val room: String?, val teacherName: String?)

data class Timeline(
    val now: String,
    val done: Int,
    val doneGroups: List<String>,
    val upcoming: List<UpcomingSession>,
    val upcomingTotal: Int,
    val target: Target,
)

data class GroupTile(val id: String, val label: String, val teacherName: String?, val enrolled: Int, val capacity: Int?, val full: Boolean, val target: Target)

data class GroupTiles(val total: Int, val tiles: List<GroupTile>, val seatsTaken: Int, val seatsTotal: Int, val groupsFull: Int, val target: Target)

data class LastNotice(val noticeId: String, val quote: String, val publishedAt: String, val target: Target)

data class RecentPayment(val payerId: String, val payerName: String, val kind: String, val amount: Long, val receivedOn: String, val target: Target)

data class Fees(
    val outstanding: Long,
    val overdue: Long,
    val collectedThisMonth: Long,
    val overdueCharges: Int,
    val overduePayers: Int,
    val recentPayments: List<RecentPayment>,
    val target: Target,
    val overdueTarget: Target,
    /** Today's receipts per method (012 FR-025); null when the school does not send them. */
    val todayByMethod: List<MethodTotal>? = null,
    /** The viewer may record a payment. */
    val canRecord: Boolean = false,
)

data class MethodTotal(val method: String, val amount: Long)

/** What a card of the needs-attention block opens: a key the app resolves, an optional id and how it shows (027 FR-031). */
data class AttentionAction(val label: String, val route: String, val id: String?, val sheet: Boolean)

/** One card of the `attention` block (027 FR-028 to FR-033); the school sends them ordered and filtered for the viewer. */
data class AttentionCard(
    val id: String,
    val kind: String,
    val word: String,
    val title: String,
    val status: String,
    val action: AttentionAction,
    val urgent: Boolean,
    val escalated: Boolean,
    val since: String,
)

/** `GET /home/summary`: each block is null when the viewer may not see it (012 FR-052). */
data class HomeSummary(
    val role: String,
    val date: String,
    val weekday: Int,
    val now: String,
    val refreshSeconds: Int,
    val quickActions: List<QuickAction>,
    val decisions: List<Decision>?,
    val calm: Boolean,
    val info: List<InfoLine>,
    val attendance: AttendanceToday?,
    val timeline: Timeline?,
    val groups: GroupTiles?,
    val lastNotice: LastNotice?,
    val fees: Fees?,
    val uncoveredNone: Boolean,
    /** 027 FR-028: the cards that need the viewer, first on the director's and administrator's Home; empty when none. */
    val attention: List<AttentionCard> = emptyList(),
    val notificationUnreadBadge: Int? = null,
    /** 012 FR-021: today's absent, late and excused pupils whose family is still to contact; null when none. */
    val absentToContact: Int? = null,
    /** 059 FR-010: how many pupils are announced absent today, and their list; null when none. */
    val announcedAbsences: AnnouncedAbsences? = null,
    /** 008 FR-011: what a new school still needs, in order; empty once every required step is done. */
    val setup: List<SetupStep> = emptyList(),
)

data class AnnouncedAbsences(val count: Int, val target: Target)

/** One step of the setup checklist. [target] is null when the viewer may not complete it, or when only the web can ([webOnly]). */
data class SetupStep(val id: String, val label: String, val done: Boolean, val optional: Boolean, val webOnly: Boolean, val target: Target?)

/** One Spotlight row (044): a record, a task or a page. The server matches, ranks and checks access. */
data class SpotlightRow(
    val id: String,
    val type: String,
    val title: String,
    val subtitle: String?,
    val icon: String,
    val best: Boolean,
    /** Pass back as `record` to browse this record's tasks. */
    val record: String?,
    /** A kind of record to choose before the [task] can open. */
    val needs: String?,
    val task: String?,
    val target: Target?,
    /** `kind:uuid` of the record the row is or acts on (FR-011). */
    val subject: String? = null,
    /** Set when the row belongs to another of the person's roles (FR-023). */
    val membershipId: String? = null,
    val roleLabel: String? = null,
)

/** A replacement query for a [SpotlightPart] that needs a choice. */
data class SpotlightChoice(val label: String, val q: String)

/**
 * One typed value the server recognised (044 stage 2): a date, an amount or recipients. The client edits it only by
 * putting [without] or a choice's `q` in the field, so it never parses the words itself (FR-009).
 */
data class SpotlightPart(val kind: String, val label: String, val problem: String?, val without: String, val choices: List<SpotlightChoice>)

data class SpotlightAnswer(
    val rows: List<SpotlightRow>,
    val total: Int,
    val suggestion: String?,
    val parts: List<SpotlightPart> = emptyList(),
    /** Set with a date part: past it the answer is asked again before a row opens (FR-013). */
    val validUntil: String? = null,
)

/** The office home and global search endpoints (012 contract). */
interface OfficeApi {
    suspend fun homeSummary(): HomeSummary
    /** Every role of the person in this school; [acting] is the one a task or record belongs to (FR-023). */
    suspend fun spotlight(q: String, task: String? = null, record: String? = null, all: Boolean = false, acting: String? = null): SpotlightAnswer
    suspend fun remind(sessionId: String)
    /** 051: what waits behind each entry; a figure the person may not have is absent. */
    suspend fun menuCounts(): MenuCounts = MenuCounts()
}

/** Counts by tab id (contracts/navigation.md); [messages] is announcements and chat. */
data class MenuCounts(val tabs: Map<String, Int> = emptyMap(), val messages: Int = 0) {
    /** The figure of an entry: the sum of its tabs'. */
    fun entry(tabIds: List<String>): Int = tabIds.sumOf { tabs[it] ?: 0 }
}

internal fun parseMenuCounts(o: JSONObject): MenuCounts {
    val tabs = mutableMapOf<String, Int>()
    fun put(id: String, from: JSONObject?, key: String) {
        if (from != null && from.has(key)) tabs[id] = from.getInt(key)
    }
    put("notification-center", o, "notifications")
    val today = o.obj("today")
    put("late-registers", today, "lateRegisters")
    put("absent", today, "absentToCall")
    put("cover", today, "uncovered")
    put("behaviour-notes", o, "behaviourNotes")
    put("sheets", o, "sheets")
    put("registers", o, "myRegisters")
    return MenuCounts(tabs, o.optInt("messages"))
}

class HttpOfficeApi(
    baseUrl: String,
    membershipId: String,
    token: String,
    language: () -> String? = { null },
) : OfficeApi {
    private val http = MembershipHttp(baseUrl, membershipId, token, language)

    override suspend fun homeSummary(): HomeSummary = parseHomeSummary(http.get("/home/summary"))

    override suspend fun spotlight(q: String, task: String?, record: String?, all: Boolean, acting: String?): SpotlightAnswer = parseSpotlight(
        http.get("/spotlight", "q" to q, "task" to task, "record" to record, "all" to "true".takeIf { all }, "roles" to "all", "as" to acting, "places" to "1", "write" to "1"),
    )

    override suspend fun menuCounts(): MenuCounts = parseMenuCounts(http.get("/menu/counts"))

    override suspend fun remind(sessionId: String) {
        http.request("POST", "/sessions/$sessionId/register/remind", JSONObject())
    }
}

internal fun parseTarget(o: JSONObject): Target {
    val query = o.obj("query")?.let { q -> q.keys().asSequence().associateWith { q.optString(it) } }.orEmpty()
    return Target(o.getString("screen"), o.str("id"), query, o.optString("webPath"))
}

private fun target(o: JSONObject, key: String): Target = parseTarget(o.getJSONObject(key))

private fun parseSessionRef(o: JSONObject) = SessionRef(o.optString("groupName"), o.optString("start"), o.optString("end"))

internal fun parseHomeSummary(o: JSONObject): HomeSummary {
    val decisions = o.obj("decisions")
    return HomeSummary(
        role = o.getString("role"),
        date = o.getString("date"),
        weekday = o.optInt("weekday"),
        now = o.optString("now"),
        refreshSeconds = o.optInt("refreshSeconds", 300),
        quickActions = o.list("quickActions").mapJson {
            QuickAction(it.getString("id"), it.optString("variant") == "primary", target(it, "target"))
        },
        decisions = decisions?.list("items")?.mapJson { d ->
            Decision(
                id = d.getString("id"),
                count = d.optInt("count"),
                overdue = d.optString("tone") == "overdue",
                primary = d.optBoolean("primary"),
                action = target(d, "action"),
                first = d.obj("first")?.let(::parseSessionRef),
                oldest = d.obj("oldest")?.let { RegisterRef(parseSessionRef(it), it.optString("sessionId"), it.optString("date")) },
                remindSessionId = d.str("remindSessionId"),
                names = d.list("names").strings(),
                unverifiedGuardians = d.optInt("unverifiedGuardians"),
            )
        },
        calm = decisions?.optBoolean("calm") ?: false,
        info = o.list("info").mapJson { i ->
            InfoLine(
                id = i.getString("id"),
                action = target(i, "action"),
                noticeId = i.str("noticeId"),
                families = i.optInt("families"),
                opened = i.optInt("opened"),
                unread = i.optInt("unread"),
                firstName = i.str("firstName"),
                firstEndsOn = i.str("firstEndsOn"),
                total = i.optInt("total"),
            )
        },
        attendance = o.obj("attendance")?.let { a ->
            AttendanceToday(
                a.optInt("present"), a.optInt("late"), a.optInt("absent"), a.optInt("excused"),
                a.optInt("marked"), a.optInt("expected"), target(a, "detailsTarget"), target(a, "absentTarget"),
            )
        },
        timeline = o.obj("timeline")?.let { t ->
            Timeline(
                now = t.optString("now"),
                done = t.optInt("done"),
                doneGroups = t.list("doneGroups").strings(),
                upcoming = t.list("upcoming").mapJson {
                    UpcomingSession(it.optString("start"), it.optString("end"), it.optString("groupName"), it.str("room"), it.str("teacherName"))
                },
                upcomingTotal = t.optInt("upcomingTotal"),
                target = target(t, "target"),
            )
        },
        groups = o.obj("groups")?.let { g ->
            GroupTiles(
                total = g.optInt("total"),
                tiles = g.list("tiles").mapJson {
                    GroupTile(it.getString("id"), it.optString("label"), it.str("teacherName"), it.optInt("enrolled"), it.int("capacity"), it.optBoolean("full"), target(it, "target"))
                },
                seatsTaken = g.optInt("seatsTaken"),
                seatsTotal = g.optInt("seatsTotal"),
                groupsFull = g.optInt("groupsFull"),
                target = target(g, "target"),
            )
        },
        lastNotice = o.obj("lastNotice")?.let { LastNotice(it.getString("noticeId"), it.optString("quote"), it.optString("publishedAt"), target(it, "target")) },
        fees = o.obj("fees")?.let { f ->
            Fees(
                outstanding = f.optLong("outstanding"),
                overdue = f.optLong("overdue"),
                collectedThisMonth = f.optLong("collectedThisMonth"),
                overdueCharges = f.optInt("overdueCharges"),
                overduePayers = f.optInt("overduePayers"),
                recentPayments = f.list("recentPayments").mapJson {
                    RecentPayment(it.getString("payerId"), it.optString("payerName"), it.optString("kind"), it.optLong("amount"), it.optString("receivedOn"), target(it, "target"))
                },
                target = target(f, "target"),
                overdueTarget = target(f, "overdueTarget"),
                todayByMethod = f.optJSONArray("todayByMethod")?.mapJson { MethodTotal(it.getString("method"), it.optLong("amount")) },
                canRecord = f.obj("recordTarget") != null,
            )
        },
        uncoveredNone = o.optBoolean("uncoveredNone"),
        absentToContact = o.optInt("absentToContact").takeIf { it > 0 },
        setup = o.list("setup").mapJson {
            SetupStep(
                it.getString("id"), it.optString("label"), it.optBoolean("done"), it.optBoolean("optional"), it.optBoolean("webOnly"),
                it.obj("target")?.let(::parseTarget),
            )
        },
        notificationUnreadBadge = o.optInt("notificationUnreadBadge", -1).takeIf { it >= 0 },
        announcedAbsences = o.obj("announcedAbsences")?.let { AnnouncedAbsences(it.getInt("count"), target(it, "target")) },
        attention = o.obj("attention")?.list("cards")?.mapJson { c ->
            val action = c.getJSONObject("action")
            AttentionCard(
                id = c.getString("id"),
                kind = c.optString("kind"),
                word = c.optString("word"),
                title = c.optString("title"),
                status = c.optString("status"),
                action = AttentionAction(action.optString("label"), action.optString("route"), action.str("id"), action.optString("presentation") == "sheet"),
                urgent = c.optBoolean("urgent"),
                escalated = c.optBoolean("escalated"),
                since = c.optString("since"),
            )
        }.orEmpty(),
    )
}

internal fun parseSpotlight(o: JSONObject) = SpotlightAnswer(
    rows = o.list("rows").mapJson {
        SpotlightRow(
            it.getString("id"), it.getString("type"), it.getString("title"), it.str("subtitle"), it.optString("icon"),
            it.optBoolean("best"), it.str("record"), it.str("needs"), it.str("task"), it.obj("target")?.let(::parseTarget),
            it.str("subject"), it.str("membershipId"), it.str("roleLabel"),
        )
    },
    total = o.optInt("total"),
    suggestion = o.str("suggestion"),
    parts = o.list("parts").mapJson { p ->
        SpotlightPart(
            p.getString("kind"), p.getString("label"), p.str("problem"), p.getString("without"),
            p.list("choices").mapJson { SpotlightChoice(it.getString("label"), it.getString("q")) },
        )
    },
    validUntil = o.str("validUntil"),
)
