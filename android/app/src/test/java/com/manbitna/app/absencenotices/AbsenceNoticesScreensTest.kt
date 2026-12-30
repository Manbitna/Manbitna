package com.manbitna.app.absencenotices

import androidx.compose.foundation.background
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.runtime.Composable
import androidx.compose.runtime.CompositionLocalProvider
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.platform.LocalDensity
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.unit.Density
import app.cash.paparazzi.DeviceConfig
import app.cash.paparazzi.Paparazzi
import com.android.resources.Density as ResourceDensity
import com.manbitna.app.R
import com.manbitna.app.api.AbsenceVersion
import com.manbitna.app.api.AnnouncedAbsences
import com.manbitna.app.api.FakeAttendanceApi
import com.manbitna.app.api.RosterEntryDto
import com.manbitna.app.api.Target
import com.manbitna.app.attendance.RegisterContent
import com.manbitna.app.attendance.registerView
import com.manbitna.app.followup.AbsentPupilsList
import com.manbitna.app.home.AnnouncedAbsencesLine
import com.manbitna.app.ui.components.MbBottomSheetSurface
import com.manbitna.app.ui.components.MbTopBar
import com.manbitna.app.ui.theme.LocalMbColors
import com.manbitna.app.ui.theme.MbAppearance
import com.manbitna.app.ui.theme.MbStyle
import com.manbitna.app.ui.theme.MbTheme
import kotlinx.coroutines.runBlocking
import org.junit.Rule
import org.junit.Test

/** The screens of 059 in Arabic at 390 dp, and the sheet at 320 dp with 200% text. Fictional data. */
class AbsenceNoticesScreensTest {
    @get:Rule
    val paparazzi = Paparazzi(deviceConfig = DeviceConfig.PIXEL_5.copy(locale = "ar", softButtons = false), maxPercentDifference = 1.5)

    private fun snap(name: String, widthDp: Int = 390, fontScale: Float = 1f, appearance: MbAppearance = MbAppearance.Light, content: @Composable () -> Unit) {
        paparazzi.unsafeUpdateConfig(
            DeviceConfig.PIXEL_5.copy(
                locale = "ar", softButtons = false, screenWidth = widthDp * 3, screenHeight = 2600,
                density = ResourceDensity.XXHIGH, xdpi = 480, ydpi = 480,
            ),
        )
        paparazzi.snapshot(name = name) {
            val base = LocalDensity.current
            CompositionLocalProvider(LocalDensity provides Density(base.density, fontScale)) {
                MbTheme(paletteId = "sidr", style = MbStyle.Waha, appearance = appearance, reducedMotion = true) {
                    Box(Modifier.fillMaxSize().background(LocalMbColors.current.bg), Alignment.TopCenter) { content() }
                }
            }
        }
    }

    private fun model(office: Boolean = false, api: FakeAbsenceNoticesApi = FakeAbsenceNoticesApi()) =
        AbsenceNoticesModel(api, "p-1", office) { "c" }.also { runBlocking { it.load() } }

    @Composable
    private fun Sheet(model: AbsenceNoticesModel, childName: String? = null) =
        MbBottomSheetSurface(stringResource(R.string.absence_notice_action)) { AbsenceSheetContent(model, model.draft!!, childName) }

    @Test fun report() = model().let { it.report(); snap("report_390") { Sheet(it, "سلمى بن عيسى") } }

    @Test fun otherDaysRefusedLarge() = model().let {
        it.report()
        it.draft!!.apply { day = "other"; first = "2027-01-05"; last = "2027-01-04" }
        runBlocking { it.send() }
        snap("other_days_320_200pct", 320, 2f) { Sheet(it) }
    }

    @Test fun overlap() {
        val api = FakeAbsenceNoticesApi()
        val m = model(api = api)
        api.items = listOf(absence("theirs", TODAY, "2026-12-31"))
        m.report()
        m.draft!!.category = "illness"
        runBlocking { m.send() }
        snap("overlap_390_dark", appearance = MbAppearance.Dark) { Sheet(m) }
    }

    @Test fun officeCancel() = model(office = true, FakeAbsenceNoticesApi(listOf(absence("n", "2026-12-27", "2026-12-31")))).let {
        it.cancel(it.list!!.items.single())
        snap("office_cancel_390") { MbBottomSheetSurface(stringResource(R.string.absence_notice_cancel)) { AbsenceSheetContent(it, it.draft!!, null) } }
    }

    @Test fun officePage() {
        val office = AbsenceVersion("reported", "2026-12-28", "2026-12-28", "2026-12-28T07:10:00Z", "office", "كريمة حداد", "phone")
        val changed = AbsenceVersion("changed", "2026-12-28", "2026-12-30", "2026-12-29T08:00:00Z", "office", "كريمة حداد", "phone", "مدّدت الأسرة الغياب")
        val items = listOf(
            absence("a", "2026-12-28", "2026-12-30", history = listOf(changed, office)),
            absence("b", "2026-12-01", category = null, state = "over"),
            absence("c", "2026-11-10", "2026-11-12", "travel", "cancelled"),
        )
        snap("office_page_390") {
            Column {
                MbTopBar(title = stringResource(R.string.absence_notice_title), onBack = {})
                AbsenceNoticesContent(model(office = true, FakeAbsenceNoticesApi(items)), "سلمى بن عيسى")
            }
        }
    }

    @Test fun announcedView() {
        fun row(i: Int, name: String, more: String) =
            """{"id":"n$i","version":1,"student":{"id":"p$i","name":"$name"},"group":{"id":"g1","label":"الأولى أ"},"session":{"id":"s1"},"first_day":"2026-12-29","last_day":"${if (i == 1) "2026-12-29" else "2026-12-31"}",$more}"""
        val none = """"contact":{"attempts":0,"last_attempt_at":null,"last_outcome":null,"concluded":false}"""
        val items = listOf(
            row(1, "سلمى بن عيسى", none), row(2, "عبد الرحمن بن عبد القادر بوزيد", """"mark":"absent","mark_id":"m2",$none"""), row(3, "ياسين حمدي", """"mark":"present","mark_id":"m3",$none"""),
        )
        snap("absent_announced_390") {
            Column {
                AnnouncedAbsencesLine(AnnouncedAbsences(3, Target("absent_today", null, mapOf("view" to "announced"), "")), {})
                MbTopBar(title = stringResource(R.string.contact_absent_title))
                AbsentPupilsList(
                    FakeAttendanceApi(), { _, _ -> }, {}, { _, _ -> }, initialView = "announced",
                    preview = org.json.JSONObject("""{"items":[${items.joinToString(",")}],"views":[{"key":"tocall","count":1},{"key":"called","count":0},{"key":"all","count":2},{"key":"announced","count":3}],"total":3,"next_cursor":null}"""),
                )
            }
        }
    }

    /** FR-007: on the teacher's row beside «في نشاط», with no reason; the rest are marked and only the choice is left. */
    @Test fun registerRows() {
        val roster = listOf(
            RosterEntryDto("p1", "سلمى بن عيسى", announced = true), RosterEntryDto("p2", "ياسين حمدي", announced = true, activity = true), RosterEntryDto("p3", "أمين بوزيد"),
        )
        val reg = registerView("s-1", roster)
        snap("register_390") {
            RegisterContent(
                reg, mapOf("p3" to "present"), roster.map { it.studentId }, unmarkedAtOpen = 3, dateLabel = "الثلاثاء 29 ديسمبر", syncLabel = null, problem = null,
                canUndo = true, onBack = {}, onMark = { _, _ -> }, onMarkRest = {}, onUndo = {}, onSubmit = {}, onCorrect = { _, _ -> },
            )
        }
    }
}
