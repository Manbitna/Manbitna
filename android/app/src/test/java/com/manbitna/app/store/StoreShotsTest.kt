package com.manbitna.app.store

import androidx.compose.foundation.background
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.runtime.Composable
import androidx.compose.ui.Modifier
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.unit.LayoutDirection
import androidx.compose.ui.unit.dp
import app.cash.paparazzi.DeviceConfig
import app.cash.paparazzi.Paparazzi
import com.android.resources.Density as ResourceDensity
import com.manbitna.api.ChildSummary
import com.manbitna.api.DisplaySettings
import com.manbitna.api.MembershipContext
import com.manbitna.api.PaletteColours
import com.manbitna.api.PaletteDto
import com.manbitna.api.SchoolIdentity
import com.manbitna.app.R
import com.manbitna.app.api.AttendanceSessionRef
import com.manbitna.app.api.FamilyEntryDto
import com.manbitna.app.api.GroupRef
import com.manbitna.app.api.MarkLabelsDto
import com.manbitna.app.api.NamedRef
import com.manbitna.app.api.OutstandingItemDto
import com.manbitna.app.api.PayerAccount
import com.manbitna.app.api.RecentScanDto
import com.manbitna.app.api.RegisterCanDto
import com.manbitna.app.api.RegisterViewDto
import com.manbitna.app.api.RoomRef
import com.manbitna.app.api.RosterEntryDto
import com.manbitna.app.api.ScanTargetDto
import com.manbitna.app.api.SessionView
import com.manbitna.app.api.StaffRef
import com.manbitna.app.api.TeacherOfRecordDto
import com.manbitna.app.api.TuitionCharge
import com.manbitna.app.api.TuitionPayment
import com.manbitna.app.api.parseHomeSummary
import com.manbitna.app.attendance.RegisterContent
import com.manbitna.app.attendance.registerOrder
import com.manbitna.app.checkin.CheckInState
import com.manbitna.app.checkin.ScanContent
import com.manbitna.app.home.AccountView
import com.manbitna.app.home.OfficeHomeContent
import com.manbitna.app.home.RegisterCount
import com.manbitna.app.home.SchoolAccess
import com.manbitna.app.home.SchoolPage
import com.manbitna.app.home.SchoolHubScreen
import com.manbitna.app.home.schoolList
import com.manbitna.app.home.family.FamilyHomeContent
import com.manbitna.app.home.family.FamilyHomeData
import com.manbitna.app.home.family.FamilyNotice
import com.manbitna.app.home.family.schoolWeek
import com.manbitna.app.home.lateRegisters
import com.manbitna.app.home.officeTabs
import com.manbitna.app.ui.components.MbBottomBar
import com.manbitna.app.ui.components.MbMark
import com.manbitna.app.ui.components.MbMarkKind
import com.manbitna.app.ui.components.MbNavItem
import com.manbitna.app.ui.components.MbTopBar
import com.manbitna.app.ui.theme.LocalMbColors
import com.manbitna.app.ui.theme.MbAppearance
import com.manbitna.app.ui.theme.MbStyle
import com.manbitna.app.ui.theme.MbTheme
import org.json.JSONObject
import org.junit.Assert.assertFalse
import org.junit.Rule
import org.junit.Test
import java.time.LocalDate
import java.time.LocalTime

/**
 * 034 US2: the Google Play phone screenshots, 1080 × 1920, one per screen and listing language.
 * `useDeviceResolution` keeps the golden at full size (Paparazzi otherwise caps it at 1000 px),
 * so the golden is the store image; `syncStoreListing` copies it into the listing (research R6).
 * Fictional data only (StoreData).
 */
class StoreShotsTest {
    @get:Rule
    val paparazzi = Paparazzi(
        deviceConfig = DeviceConfig.PIXEL_5.copy(
            screenWidth = 1080, screenHeight = 1920, density = ResourceDensity.create(420), xdpi = 420, ydpi = 420, softButtons = false,
        ),
        useDeviceResolution = true,
        maxPercentDifference = 1.5,
    )

    private fun shot(n: Int, id: String, lang: String, caption: Int, screen: @Composable (StoreData) -> Unit) {
        paparazzi.unsafeUpdateConfig(deviceConfig = paparazzi.deviceConfigFor(lang))
        var overflow = false
        val data = StoreData.of(lang)
        paparazzi.snapshot(name = "store_${n}_${id}_$lang") {
            MbTheme(
                paletteId = "sidr", style = MbStyle.Waha, appearance = MbAppearance.Light, reducedMotion = true,
                layoutDirection = if (lang == "ar") LayoutDirection.Rtl else LayoutDirection.Ltr,
            ) {
                StoreFrame(caption, { overflow = overflow || it }) { screen(data) }
            }
        }
        assertFalse("Caption of $id in $lang needs more than two lines", overflow)
    }

    private fun Paparazzi.deviceConfigFor(lang: String) = DeviceConfig.PIXEL_5.copy(
        screenWidth = 1080, screenHeight = 1920, density = ResourceDensity.create(420), xdpi = 420, ydpi = 420, softButtons = false, locale = lang,
    )

    @Test fun guardianHome_ar() = shot(1, "guardian-home", "ar", R.string.store_shot_guardian_home) { GuardianHome(it) }
    @Test fun guardianHome_fr() = shot(1, "guardian-home", "fr", R.string.store_shot_guardian_home) { GuardianHome(it) }
    @Test fun guardianHome_en() = shot(1, "guardian-home", "en", R.string.store_shot_guardian_home) { GuardianHome(it) }
    @Test fun register_ar() = shot(2, "register", "ar", R.string.store_shot_register) { Register(it) }
    @Test fun register_fr() = shot(2, "register", "fr", R.string.store_shot_register) { Register(it) }
    @Test fun register_en() = shot(2, "register", "en", R.string.store_shot_register) { Register(it) }
    @Test fun scan_ar() = shot(3, "scan", "ar", R.string.store_shot_scan) { Scan(it) }
    @Test fun scan_fr() = shot(3, "scan", "fr", R.string.store_shot_scan) { Scan(it) }
    @Test fun scan_en() = shot(3, "scan", "en", R.string.store_shot_scan) { Scan(it) }
    @Test fun school_ar() = shot(4, "school", "ar", R.string.store_shot_school) { School() }
    @Test fun school_fr() = shot(4, "school", "fr", R.string.store_shot_school) { School() }
    @Test fun school_en() = shot(4, "school", "en", R.string.store_shot_school) { School() }
    @Test fun officeHome_ar() = shot(5, "office-home", "ar", R.string.store_shot_office_home) { OfficeHome(it) }
    @Test fun officeHome_fr() = shot(5, "office-home", "fr", R.string.store_shot_office_home) { OfficeHome(it) }
    @Test fun officeHome_en() = shot(5, "office-home", "en", R.string.store_shot_office_home) { OfficeHome(it) }
    @Test fun tuition_ar() = shot(6, "tuition", "ar", R.string.store_shot_tuition) { Tuition(it) }
    @Test fun tuition_fr() = shot(6, "tuition", "fr", R.string.store_shot_tuition) { Tuition(it) }
    @Test fun tuition_en() = shot(6, "tuition", "en", R.string.store_shot_tuition) { Tuition(it) }

    @Composable
    private fun GuardianHome(d: StoreData) {
        val today = LocalDate.parse("2026-12-03")
        val week = schoolWeek(today, listOf(5, 6))
        val marks = listOf("present", "late", "present", "present", "present")
        val entries = week.zip(marks).map { (day, mark) ->
            FamilyEntryDto(registerDate = day.toString(), scope = "session", groupLabel = d.firstClass, startTime = "08:00", endTime = "09:00", mark = mark, corrected = false)
        }
        FamilyHomeContent(
            data = FamilyHomeData(
                schoolName = d.familySchool,
                personName = d.guardian,
                formOfAddress = "f",
                role = "guardian",
                children = listOf(ChildSummary("c1", d.childA), ChildSummary("c2", d.childB)),
                selectedChildId = "c1",
                childName = d.childA,
                today = today,
                now = LocalTime.of(16, 20),
                weekDays = week,
                entries = entries,
                notice = FamilyNotice("n1", d.notice, LocalDate.parse("2026-11-29"), unread = true),
                nextSessions = listOf(
                    SessionView("x1", GroupRef("g1", d.subjects[0]), "2026-12-06", "08:00", "09:00", "scheduled", teacher = NamedRef("t1", d.teacher)),
                    SessionView("x2", GroupRef("g2", d.subjects[1]), "2026-12-06", "09:15", "10:15", "scheduled"),
                    SessionView("x3", GroupRef("g3", d.subjects[2]), "2026-12-06", "10:30", "11:30", "scheduled"),
                ),
                schoolPhone = null,
                language = d.lang,
                monthNames = "maghreb",
            ),
            onSelectChild = {},
            onOpenAttendance = {},
            onOpenMessages = {},
            onOpenAccount = {},
            onMessageSchool = {},
            onCall = null,
        )
    }

    @Composable
    private fun Register(d: StoreData) {
        val pupilMarks = listOf(null, null, null, "absent", "late", "present", "present", "present", "present", "present")
        val roster = d.pupils.mapIndexed { i, name -> RosterEntryDto(studentId = "p$i", name = name) }
        val marks = roster.mapIndexed { i, r -> r.studentId to pupilMarks[i] }.toMap()
        val reg = RegisterViewDto(
            session = AttendanceSessionRef(
                id = "s1",
                group = GroupRef("g1", d.registerGroup),
                sessionDate = "2026-12-03",
                startTime = "13:30",
                endTime = "14:30",
                room = RoomRef("r1", d.registerRoom),
            ),
            scope = "session",
            status = "in_progress",
            revision = 1,
            dueAt = "2026-12-03T14:45:00Z",
            overdue = false,
            teacherOfRecord = TeacherOfRecordDto("t1", d.teacher, "timetable"),
            labels = MarkLabelsDto(present = d.marks[0], absent = d.marks[1], late = d.marks[2], excused = d.marks[3]),
            roster = roster,
            correctionWindowEndsAt = "2026-12-06T23:59:00Z",
            can = RegisterCanDto(write = true, submit = true, correct = false, release = false, submitLate = false),
            serverTime = "2026-12-03T13:41:00Z",
        )
        RegisterContent(
            reg = reg,
            marks = marks,
            order = registerOrder(roster, marks).map { it.studentId },
            unmarkedAtOpen = 3,
            dateLabel = d.registerDate,
            syncLabel = null,
            problem = null,
            canUndo = false,
            onBack = {},
            onMark = { _, _ -> },
            onMarkRest = {},
            onUndo = {},
            onSubmit = {},
            onCorrect = { _, _ -> },
        )
    }

    @Composable
    private fun Scan(d: StoreData) {
        val recent = listOf(
            RecentScanDto(d.scanPupils[0], d.scanGroup, d.scanTeacher, "2026-12-15T16:02:00+01:00", null),
            RecentScanDto(d.scanPupils[1], d.scanGroup, d.scanTeacher, "2026-12-15T15:58:00+01:00", null),
        )
        ScanContent(
            true, null, CheckInState.Answered("accepted", d.scanPupils[0], ScanTargetDto("s1", d.scanGroup, d.scanRoom, "a", "b")),
            recent, 12, null, twoCameras = true, onBack = {}, onSwitchCamera = {}, onRetryCamera = {}, onOpenSettings = {}, onManual = {},
            onChoose = {}, onDismiss = {}, onReconcile = {}, camera = { StudentCard(d.scanPupils[0], d.scanGroup) },
        )
    }

    /** 033 School tab: every service of the director, grouped; labels only, no school data. */
    @Composable
    private fun School() {
        val access = SchoolAccess("director", listOf("manage_roles", "tuition", "contact_visibility"), suggestionBox = true)
        Column(Modifier.fillMaxSize().background(LocalMbColors.current.bg)) {
            MbTopBar(title = stringResource(R.string.nav_school))
            Box(Modifier.weight(1f)) { SchoolHubScreen(schoolList(access), {}, {}) }
            MbBottomBar(officeTabs(access).map { MbNavItem(it.page.name, stringResource(it.label), it.icon) }, SchoolPage.School.name, {})
        }
    }

    @Composable
    private fun OfficeHome(d: StoreData) {
        val access = SchoolAccess("director", listOf("manage_roles", "tuition", "contact_visibility"), suggestionBox = true)
        val colours = PaletteColours("#0b5", "#c93", "#fff", "#eee", "#000", "#333")
        val context = MembershipContext(
            membershipId = "m1",
            role = "director",
            personName = d.director,
            school = SchoolIdentity("s1", "manar", d.school, palette = PaletteDto("sidr", "السدر", "Sidr", "active", colours, colours), typeface = "readex_pro"),
            settings = DisplaySettings("Africa/Algiers", "DZD", "latn", "maghreb", "gregorian", listOf(5, 6), d.lang),
            permissions = listOf("manage_roles", "tuition", "contact_visibility"),
            officeWebUrl = "https://manar.example.test/director/",
        )
        val target = """{"screen":"groups","webPath":"/s/x/director/office/groups","query":{}}"""
        val summary = parseHomeSummary(
            JSONObject(
                """
                {"role":"director","date":"2026-12-15","weekday":2,"now":"18:05","refreshSeconds":300,
                 "quickActions":[{"id":"enrol_student","variant":"secondary","target":$target},{"id":"new_notice","variant":"primary","target":$target}],
                 "decisions":{"calm":false,"items":[
                   {"id":"registers","count":4,"tone":"overdue","primary":true,
                    "oldest":{"sessionId":"s1","groupName":${JSONObject.quote(d.officeGroups[0])},"date":"2026-12-15","start":"14:00","end":"16:00"},"action":$target}]},
                 "info":[],
                 "groups":{"total":6,"seatsTaken":42,"seatsTotal":60,"groupsFull":0,"target":$target,"tiles":[]}}
                """.trimIndent(),
            ),
        )
        val sessions = d.officeGroups.indices.map { i ->
            val evening = i >= 4
            SessionView(
                "${i + 1}", GroupRef("g$i", d.officeGroups[i]), "2026-12-15", if (evening) "18:00" else "14:00", if (evening) "19:30" else "16:00",
                "scheduled", teacher = NamedRef("t$i", d.officeTeachers[i]), room = NamedRef("r$i", "${d.room} ${i % 4 + 1}"),
            )
        }
        val outstanding = sessions.map { s ->
            OutstandingItemDto(
                AttendanceSessionRef(s.id, s.group, s.sessionDate, s.startTime, s.endTime),
                scope = "session", status = "untouched", dueAt = "2026-12-15T15:30:00Z", overdue = s.startTime == "14:00", cover = false,
                teacher = StaffRef(s.teacher!!.id, s.teacher!!.name), lastRemindedAt = null,
            )
        }
        Column(Modifier.fillMaxSize()) {
            Box(Modifier.weight(1f)) {
                OfficeHomeContent(
                    context = context,
                    summary = summary,
                    sessions = sessions,
                    registers = RegisterCount(0, 6),
                    late = lateRegisters(outstanding, java.time.LocalDateTime.parse("2026-12-15T17:00")),
                    failure = null,
                    logo = { MbMark(MbMarkKind.School, size = 36.dp) },
                    allows = access::allows,
                    onRetry = {}, onAccount = {}, onAbsentees = {}, onOpen = {}, onTarget = {},
                )
            }
            MbBottomBar(officeTabs(access).map { MbNavItem(it.page.name, stringResource(it.label), it.icon) }, SchoolPage.Home.name, {})
        }
    }

    @Composable
    private fun Tuition(d: StoreData) {
        fun charge(id: String, name: String, month: String, adjusted: Long, paid: Long, status: String, overdue: Long = 0) = TuitionCharge(
            id, name, "A1", "p1", d.guardian, "${d.feeLabel} $month", month, adjusted, paid, adjusted - paid, overdue, "2026-12-05", status,
        )
        val account = PayerAccount(
            "p1", d.guardian, 4_800_000, 3_200_000, 1_600_000, 800_000, 0,
            charges = listOf(
                charge("c1", d.childA, "2026-10", 800_000, 800_000, "paid"),
                charge("c2", d.childB, "2026-11", 800_000, 0, "overdue", overdue = 800_000),
                charge("c3", d.childA, "2026-12", 800_000, 0, "open"),
            ),
            payments = listOf(TuitionPayment("m1", "payment", "2026-11-03", "cash", null, 1_600_000, 0, false)),
        )
        Column(Modifier.fillMaxSize().background(LocalMbColors.current.bg)) {
            MbTopBar(title = stringResource(R.string.tuition_payer_title), onBack = {})
            AccountView(account, "DZD", {}, {}, {})
        }
    }
}
