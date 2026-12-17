package com.manbitna.app.home

import com.manbitna.api.DisplaySettings
import com.manbitna.api.MembershipContext
import com.manbitna.api.PaletteColours
import com.manbitna.api.PaletteDto
import com.manbitna.api.SchoolIdentity
import com.manbitna.app.api.AttendanceSessionRef
import com.manbitna.app.api.OutstandingItemDto
import com.manbitna.app.api.StaffRef
import com.manbitna.app.api.OfficeToday
import com.manbitna.app.api.TodayCounts
import com.manbitna.app.api.TodayGroup
import com.manbitna.app.api.GroupRef
import com.manbitna.app.api.NamedRef
import com.manbitna.app.api.SessionView
import com.manbitna.app.api.parseHomeSummary
import org.json.JSONObject

/** The reference day of 028 screens.md: Tuesday 15 December 2026 at 18:05. Fictional. */
object OfficeFixtures {
    private val colours = PaletteColours("#0b5", "#c93", "#fff", "#eee", "#000", "#333")

    val context = MembershipContext(
        membershipId = "m1",
        role = "director",
        personName = "خالد",
        school = SchoolIdentity("s1", "manar", "مدرسة المنار", palette = PaletteDto("sidr", "السدر", "Sidr", "active", colours, colours), typeface = "readex_pro"),
        settings = DisplaySettings("Africa/Algiers", "DZD", "latn", "maghreb", "gregorian", listOf(5, 6), "ar"),
        permissions = listOf("manage_roles", "tuition", "contact_visibility"),
        officeWebUrl = "https://manar.example.test/director/",
    )

    private const val TARGET = """{"screen":"groups","webPath":"/s/x/director/office/groups","query":{}}"""

    val summary = parseHomeSummary(
        JSONObject(
            """
            {"role":"director","date":"2026-12-15","weekday":2,"now":"18:05","refreshSeconds":300,
             "quickActions":[{"id":"enrol_student","variant":"secondary","target":$TARGET},{"id":"new_notice","variant":"primary","target":$TARGET}],
             "decisions":{"calm":false,"items":[
               {"id":"registers","count":4,"tone":"overdue","primary":true,
                "oldest":{"sessionId":"s1","groupName":"سنابل الخير","date":"2026-12-15","start":"14:00","end":"16:00"},"action":$TARGET}]},
             "info":[],
             "groups":{"total":6,"seatsTaken":42,"seatsTotal":60,"groupsFull":0,"target":$TARGET,"tiles":[]}}
            """.trimIndent(),
        ),
    )

    private fun session(id: String, group: String, start: String, end: String, teacher: String, room: Int) = SessionView(
        id, GroupRef("g$id", group), "2026-12-15", start, end, "scheduled", teacher = NamedRef("t$id", teacher), room = NamedRef("r$room", "القاعة $room"),
    )

    val sessions = listOf(
        session("1", "سنابل الخير", "14:00", "16:00", "أمينة شريف", 1),
        session("2", "أهل الذكر", "14:00", "16:00", "عمر سالم", 2),
        session("3", "نور الهدى", "14:00", "16:00", "ليلى مراد", 3),
        session("4", "الرياحين", "14:00", "16:00", "منى عيسى", 4),
        session("5", "الفجر", "18:00", "19:30", "خليل عادل", 1),
        session("6", "الإتقان", "18:00", "19:30", "سلمى ناصر", 2),
    )

    /** The four past classes are late; the two running ones are not sent yet. */
    val outstanding = sessions.map { s ->
        val late = s.startTime == "14:00"
        OutstandingItemDto(
            AttendanceSessionRef(s.id, s.group, s.sessionDate, s.startTime, s.endTime),
            scope = "session", status = "untouched", dueAt = "2026-12-15T15:30:00Z", overdue = late, cover = false,
            teacher = StaffRef(s.teacher!!.id, s.teacher!!.name), lastRemindedAt = "2026-12-15T16:10:00Z".takeIf { s.id == "2" },
        )
    }

    val today = OfficeToday("2026-12-15", true, null, sessions.map { TodayGroup(it.group, listOf(it)) }, emptyList(), TodayCounts(6))
}
