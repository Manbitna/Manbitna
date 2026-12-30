package com.manbitna.app.redesign

import java.time.LocalDateTime
import java.time.LocalDate
import com.manbitna.app.schedule.WeekAgendaData
import com.manbitna.app.schedule.WeekAgendaContent
import com.manbitna.app.schedule.PlanningWarning
import com.manbitna.app.home.lateRegisters
import com.manbitna.app.followup.CoverDeskList
import com.manbitna.app.followup.LateRegistersScreen
import com.manbitna.app.attendance.UpcomingLessonContent
import com.manbitna.app.attendance.UpcomingLesson
import com.manbitna.app.api.RosterEntry
import com.manbitna.app.api.AttentionAction
import com.manbitna.app.api.AttentionCard
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.runtime.Composable
import androidx.compose.runtime.CompositionLocalProvider
import androidx.compose.ui.Modifier
import androidx.compose.ui.platform.LocalDensity
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.unit.Density
import androidx.compose.ui.unit.dp
import app.cash.paparazzi.DeviceConfig
import app.cash.paparazzi.Paparazzi
import com.android.resources.Density as ResourceDensity
import com.manbitna.app.R
import com.manbitna.app.home.SchoolHubScreen
import com.manbitna.app.home.OfficeFixtures
import com.manbitna.app.home.OfficeHomeContent
import com.manbitna.app.home.RegisterCount
import com.manbitna.app.home.SchoolAccess
import com.manbitna.app.home.SchoolPage
import com.manbitna.app.home.schoolList
import com.manbitna.app.home.officeTabs
import com.manbitna.app.ui.components.MbBottomBar
import com.manbitna.app.ui.components.MbMark
import com.manbitna.app.ui.components.MbMarkKind
import com.manbitna.app.ui.components.MbNavItem
import com.manbitna.app.ui.components.MbTopBar
import com.manbitna.app.ui.theme.MbAppearance
import com.manbitna.app.ui.theme.MbStyle
import com.manbitna.app.ui.theme.MbTheme
import org.junit.Rule
import org.junit.Test

/** 028 office Home and المزيد with the bottom bar at 390 dp, Arabic, light, dark and at 200% text. Fictional data. */
class OfficeHomeScreensTest {
    @get:Rule
    val paparazzi = Paparazzi(
        deviceConfig = DeviceConfig.PIXEL_5.copy(locale = "ar", softButtons = false),
        maxPercentDifference = 1.5,
    )

    private val phone = DeviceConfig.PIXEL_5.copy(
        locale = "ar", softButtons = false, screenWidth = 1170, screenHeight = 2532,
        density = ResourceDensity.XXHIGH, xdpi = 480, ydpi = 480,
    )

    private val access = SchoolAccess("director", listOf("manage_roles", "tuition", "contact_visibility"), suggestionBox = true)

    private fun snap(name: String, tab: SchoolPage, appearance: MbAppearance, fontScale: Float = 1f, height: Int = 2532, barAccess: SchoolAccess = access, content: @Composable () -> Unit) {
        paparazzi.unsafeUpdateConfig(phone.copy(screenHeight = height))
        paparazzi.snapshot(name = name) {
            val base = LocalDensity.current
            CompositionLocalProvider(LocalDensity provides Density(base.density, fontScale)) {
                MbTheme(paletteId = "sidr", style = MbStyle.Waha, appearance = appearance, reducedMotion = true) {
                    Column(Modifier.fillMaxSize()) {
                        Box(Modifier.weight(1f)) { content() }
                        MbBottomBar(officeTabs(barAccess).map { MbNavItem(it.page.name, stringResource(it.label), it.icon) }, tab.name, {})
                    }
                }
            }
        }
    }

    private val scanAccess = SchoolAccess("director", listOf("manage_roles", "tuition", "contact_visibility"), suggestionBox = true, scanEntrance = true, scanSession = true)

    @Composable
    private fun Home(scan: Boolean = false, attention: List<AttentionCard> = emptyList()) = OfficeHomeContent(
        context = OfficeFixtures.context,
        summary = OfficeFixtures.summary.copy(attention = attention),
        sessions = if (scan) OfficeFixtures.sessions.map { it.copy(marked = 7, total = 12) } else OfficeFixtures.sessions,
        registers = RegisterCount(0, 6),
        late = lateRegisters(OfficeFixtures.outstanding, java.time.LocalDateTime.parse("2026-12-15T17:00")),
        failure = null,
        logo = { MbMark(MbMarkKind.School, size = 36.dp) },
        allows = (if (scan) scanAccess else access)::allows,
        onRetry = {}, onAccount = {}, onAbsentees = {}, onOpen = {}, onTarget = {},
    )

    @Composable
    private fun School() = Column(Modifier.fillMaxSize()) {
        MbTopBar(title = stringResource(R.string.nav_school))
        SchoolHubScreen(schoolList(access), {}, {})
    }

    @Test fun homeLight() = snap("office_home_390_light", SchoolPage.Home, MbAppearance.Light) { Home() }
    /** The whole page, to see the actions below the fold. */
    /** The entrance action in the band, the scan tab in the bar, and progress tags on the running classes. */
    @Test fun homeWithScan() = snap("office_home_scan_390_light", SchoolPage.Home, MbAppearance.Light, barAccess = scanAccess) { Home(scan = true) }
    @Test fun homeFull() = snap("office_home_390_full", SchoolPage.Home, MbAppearance.Light, height = 3200) { Home() }
    /** 033 FR-020: «يحتاج انتباهك» first with an urgent card on top, then the registers row and the classes running now. */
    @Test fun homeWithAttention() = snap("office_home_attention_390_light", SchoolPage.Home, MbAppearance.Light, height = 3200) {
        val card = { id: String, title: String, urgent: Boolean ->
            AttentionCard(id, "future_kind", "تنبيه", title, "بانتظار ردّ الأسرة", AttentionAction("افتح", "none", null, false), urgent, false, "2026-12-15T17:00:00Z")
        }
        Home(attention = listOf(card("a", "طلب حضور عاجل", true), card("b", "حصة إضافية جديدة", false)))
    }
    @Test fun homeDark() = snap("office_home_390_dark", SchoolPage.Home, MbAppearance.Dark) { Home() }
    @Test fun homeAt200Percent() = snap("office_home_390_light_200", SchoolPage.Home, MbAppearance.Light, 2f) { Home() }
    @Test fun schoolLight() = snap("office_school_390_light", SchoolPage.School, MbAppearance.Light, height = 3600) { School() }

    private val now = LocalDateTime.of(2026, 12, 15, 18, 5)

    @Test fun todayLight() = snap("office_today_390_light", SchoolPage.School, MbAppearance.Light) {
        Column(Modifier.fillMaxSize()) {
            MbTopBar(title = stringResource(R.string.today_title))
            com.manbitna.app.schedule.OfficeTodayList(
                com.manbitna.app.api.FakeAttendanceApi(), {}, {}, {},
                preview = org.json.JSONObject(
                    """{"items":[{"session":{"id":"s1"},"title":"الأولى أ","second":"08:00–09:00 · أمينة بوزيد · غرفة 1","register_kind":"absent","register_label":"متأخر","cancellable":true},
                    {"session":{"id":"s2"},"title":"الثانية ب","second":"10:30–11:30 · بلا معلّم · غرفة 4","change_kind":"neutral","change_label":"ملغاة"}],
                    "views":[{"key":"all","count":2},{"key":"late","count":1},{"key":"noteacher","count":0},{"key":"cancelled","count":1}],"total":2,"next_cursor":null}""",
                ),
            )
        }
    }

    @Test fun weekLight() = snap("office_week_390_light", SchoolPage.Week, MbAppearance.Light, height = 3200) {
        WeekAgendaContent(
            data = WeekAgendaData(
                OfficeFixtures.sessions, OfficeFixtures.outstanding, yearLabel = "2026/2027",
                publishedOn = LocalDate.of(2026, 12, 14), timetableId = "t1",
                warnings = listOf(PlanningWarning("طلاب في مجموعتين تلتقيان في الوقت نفسه: 1", listOf("الفجر · الأربعاء · 18:00"))),
            ),
            days = (14..20).map { LocalDate.of(2026, 12, it) },
            selected = now.toLocalDate(), now = now, monthNames = "maghreb", failure = null,
            onRetry = {}, onSelect = {}, onToday = {}, onOpenSession = {}, onOpenTimetable = {},
        )
    }

    @Test fun outstandingLight() = snap("office_outstanding_390_light", SchoolPage.School, MbAppearance.Light) {
        Column(Modifier.fillMaxSize()) {
            MbTopBar(title = stringResource(R.string.outstanding_title))
            LateRegistersScreen(
                com.manbitna.app.api.FakeAttendanceApi(), { _, _, _ -> }, today = "2026-12-18",
                preview = org.json.JSONObject(
                    """{"items":[{"session":{"id":"s1","group":{"id":"g1","label":"الأولى أ"},"session_date":"2026-12-18","start_time":"08:00","end_time":"09:00"},"teacher":{"name":"أمينة بوزيد"},"last_reminded_at":null},
                    {"session":{"id":"s2","group":{"id":"g2","label":"حلقة القرآن"},"session_date":"2026-12-18","start_time":"13:30","end_time":"14:30"},"teacher":{"name":"رشيد زيتوني"},"last_reminded_at":"2026-12-18T15:00:00Z"}],
                    "views":[{"key":"today","count":2},{"key":"week","count":6},{"key":"unreminded","count":5}],"total":2,"next_cursor":null}""",
                ),
            )
        }
    }

    @Test fun coverDeskLight() = snap("office_cover_desk_390_light", SchoolPage.School, MbAppearance.Light) {
        Column(Modifier.fillMaxSize()) {
            MbTopBar(title = stringResource(R.string.cover_desk_title))
            CoverDeskList(
                com.manbitna.app.api.FakeAttendanceApi(), null, {}, {},
                preview = org.json.JSONObject(
                    """{"items":[{"session":{"id":"s1","group":{"id":"g1","label":"الأولى أ"},"session_date":"2026-12-18","start_time":"08:00","end_time":"09:00"},"absence_id":"a1","absence_status":"confirmed","absent_teacher":{"id":"t1","name":"أمينة بوزيد"},"state":"pending","decision":null},
                    {"session":{"id":"s2","group":{"id":"g2","label":"حلقة القرآن"},"session_date":"2026-12-18","start_time":"13:30","end_time":"14:30"},"absence_id":"a2","absence_status":"reported","absent_teacher":{"id":"t2","name":"رشيد زيتوني"},"state":"pending_confirmation"}],
                    "views":[{"key":"todecide","count":2},{"key":"decided","count":1}],"total":2,"next_cursor":null}""",
                ),
            )
        }
    }

    @Test fun draftsLight() = snap("office_drafts_390_light", SchoolPage.School, MbAppearance.Light) {
        com.manbitna.app.inbox.DraftsList(
            com.manbitna.api.KtorManbitnaApi("https://example.test/api/v1", io.ktor.client.engine.mock.MockEngine { throw IllegalStateException("unused") }, { null })
                .inbox.forMembership("m"),
            com.manbitna.app.api.FakeAttendanceApi(), {},
            preview = org.json.JSONObject(
                """{"items":[{"id":"d1","label":"اجتماع الأولياء يوم السبت على الساعة العاشرة","audience":"الأولى أ"},
                {"id":"d2","label":"رحلة المكتبة","audience":"كل الأولياء"}],"views":[],"total":2,"next_cursor":null}""",
            ),
        )
    }

    @Test fun followUpLight() = snap("office_fee_follow_up_390_light", SchoolPage.School, MbAppearance.Light) {
        com.manbitna.app.followup.FeeFollowUpList(
            com.manbitna.app.api.FakeAttendanceApi(), "DZD", {}, {}, {},
            preview = org.json.JSONObject(
                """{"items":[{"id":"c1","studentName":"آدم منصور","payerId":"p1","payerName":"لينا منصور","outstanding":250000,"nextDueOn":"2026-12-01","status":"overdue"},
                {"id":"c2","studentName":"مريم أمين","payerId":"p2","payerName":"زكرياء أمين","outstanding":0,"paidAmount":800000,"nextDueOn":null,"status":"paid"}],
                "views":[{"key":"overdue","count":1},{"key":"month","count":0},{"key":"paid","count":1},{"key":"all","count":2}],"total":2,"next_cursor":null,
                "totals":[{"label":"المتبقي","amount":250000,"text":"2 500,00 دج"},{"label":"المتأخر","amount":250000,"text":"2 500,00 دج"}]}""",
            ),
        )
    }

    @Test fun followUpFamilyLight() = snap("office_fee_follow_up_family_390_light", SchoolPage.School, MbAppearance.Light) {
        com.manbitna.app.followup.FeeFollowUpList(
            com.manbitna.app.api.FakeAttendanceApi(), "DZD", {}, {}, {},
            preview = org.json.JSONObject(
                """{"items":[{"id":"p1","studentName":"آدم، سارة","payerId":"p1","payerName":"خديجة عبد الرحمن بوزيد","payerPhone":"+213550000101",
                "outstanding":1600000,"overdueAmount":1600000,"months":["2026-11-01","2026-12-01"],"nextDueOn":"2026-11-05","status":"overdue"}],
                "views":[{"key":"overdue","count":1}],"total":1,"next_cursor":null}""",
            ),
        )
    }

    @Test fun suggestionsLight() = snap("office_suggestions_390_light", SchoolPage.School, MbAppearance.Light) {
        com.manbitna.app.suggestions.SuggestionBox(
            com.manbitna.app.api.FakeAttendanceApi(),
            com.manbitna.app.suggestions.SuggestionIdentity("مدرسة", "director", "نادية", null, "Africa/Algiers", null),
            com.manbitna.app.api.SuggestionAccess(visible = true, canSend = false, canReview = true, staffEnabled = true, guardiansEnabled = false),
            com.manbitna.app.suggestions.SuggestionDraft(object : com.manbitna.app.api.SuggestionsApi {
                override suspend fun access() = error("unused")
                override suspend fun send(id: String, text: String, title: String?) = error("unused")
                override suspend fun detail(id: String) = error("unused")
                override suspend fun act(id: String, version: Int, state: String, explanation: String?, correctionReason: String?) = error("unused")
                override suspend fun participation(staff: Boolean, guardians: Boolean, reason: String) = error("unused")
            }) { "send-1" },
            onSend = {}, onSettings = {},
            preview = org.json.JSONObject(
                """{"items":[{"id":"s1","text":"نقترح فتح المكتبة يوم السبت","sentAt":"2026-12-16T10:00:00Z","state":"received","authorName":"لينا منصور"},
                {"id":"s2","text":"مظلة عند مدخل المدرسة","sentAt":"2026-12-10T09:00:00Z","state":"review","authorName":"زكرياء أمين"}],
                "views":[{"key":"open","count":2},{"key":"answered","count":1},{"key":"all","count":3}],"total":2,"next_cursor":null}""",
            ),
        ) {}
    }

    @Test fun importPreviewLight() = snap("office_import_preview_390_light", SchoolPage.School, MbAppearance.Light) {
        val api = object : com.manbitna.app.students.FakeStudentsApi() {
            override fun getImport(membershipId: String, batchId: String) = com.manbitna.api.students.ApiResult.Ok(
                com.manbitna.api.students.ImportBatch(batchId, "roster.csv", "csv", "auto", "analysed", 60, 60, rowsReady = 57, rowsNeedsReview = 2, rowsError = 1),
            )
            override fun listImportRows(membershipId: String, batchId: String, filter: String?, cursor: String?, limit: Int?) =
                com.manbitna.api.students.ApiResult.Ok(
                    com.manbitna.api.students.ImportRowPage(
                        listOf(
                            com.manbitna.api.students.ImportRow(2, "needs_review", "لينا منصور"),
                            com.manbitna.api.students.ImportRow(3, "ready", "زكرياء أمين"),
                        ),
                        "next",
                    ),
                )
        }
        val vm = com.manbitna.app.imports.ImportWizardViewModel(api, "m-1").apply { resumeBatch("b-1") }
        // The file picker asks for a registry; a preview never opens it.
        val registry = object : androidx.activity.result.ActivityResultRegistryOwner {
            override val activityResultRegistry = object : androidx.activity.result.ActivityResultRegistry() {
                override fun <I, O> onLaunch(requestCode: Int, contract: androidx.activity.result.contract.ActivityResultContract<I, O>, input: I, options: androidx.core.app.ActivityOptionsCompat?) = Unit
            }
        }
        CompositionLocalProvider(androidx.activity.compose.LocalActivityResultRegistryOwner provides registry) {
            com.manbitna.app.imports.ImportWizardScreen(vm, {}, {})
        }
    }

    @Test fun duplicatesLight() = snap("office_duplicates_390_light", SchoolPage.School, MbAppearance.Light) {
        fun pupil(id: String, number: String) = com.manbitna.api.students.StudentSummary(
            id, "p-$id", number, nameAr = "نور الدين", status = com.manbitna.api.students.StudentStatus.Enrolled,
        )
        val api = object : com.manbitna.app.students.FakeStudentsApi() {
            override fun listDuplicates(membershipId: String, cursor: String?, limit: Int?) = com.manbitna.api.students.ApiResult.Ok(
                com.manbitna.api.students.DuplicatePage(
                    listOf(com.manbitna.api.students.DuplicatePair(pupil("a", "S26-01"), pupil("b", "S26-02"), "name_dob")), "next", 4,
                ),
            )
        }
        val vm = com.manbitna.app.students.DuplicatesViewModel(api, "m-1").apply { load() }
        com.manbitna.app.students.DuplicatesScreen(vm, {}, {})
    }

    @Test fun upcomingLight() = snap("office_upcoming_390_light", SchoolPage.Week, MbAppearance.Light) {
        UpcomingLessonContent(
            UpcomingLesson(
                OfficeFixtures.sessions[4].copy(sessionDate = "2026-12-18"),
                listOf("آدم منصور", "مريم أمين", "ياسين سالم", "هاجر ناصر").mapIndexed { i, n -> RosterEntry("p$i", n) },
            ),
            "ar", "maghreb", {}, onOpenStudent = {},
        )
    }
}
