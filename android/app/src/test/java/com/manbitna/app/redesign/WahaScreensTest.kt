package com.manbitna.app.redesign

import androidx.compose.runtime.Composable
import app.cash.paparazzi.DeviceConfig
import app.cash.paparazzi.Paparazzi
import com.android.ide.common.rendering.api.SessionParams
import com.manbitna.api.ChildSummary
import com.manbitna.app.api.AttendanceSessionRef
import com.manbitna.app.api.FamilyEntryDto
import com.manbitna.app.api.GroupRef
import com.manbitna.app.api.MarkLabelsDto
import com.manbitna.app.api.NamedRef
import com.manbitna.app.api.RegisterCanDto
import com.manbitna.app.api.RegisterViewDto
import com.manbitna.app.api.RoomRef
import com.manbitna.app.api.RosterEntryDto
import com.manbitna.app.api.SessionView
import com.manbitna.app.api.TeacherOfRecordDto
import com.manbitna.app.attendance.RegisterContent
import com.manbitna.app.attendance.registerOrder
import com.manbitna.app.home.family.FamilyHomeContent
import com.manbitna.app.home.family.FamilyHomeData
import com.manbitna.app.home.family.FamilyNotice
import com.manbitna.app.home.family.schoolWeek
import com.manbitna.app.ui.theme.MbAppearance
import com.manbitna.app.ui.theme.MbStyle
import com.manbitna.app.ui.theme.MbTheme
import org.junit.Rule
import org.junit.Test
import java.time.LocalDate
import java.time.LocalTime

/**
 * 012 reference screens on Android in Waha with the السدر palette (US2, US3, US6; SC-005): the
 * teacher register and the guardian home, light and dark, on a phone frame and at full length.
 * Fictional data only, from the approved mockup.
 */
class WahaScreensTest {

    @get:Rule
    val paparazzi = Paparazzi(
        deviceConfig = DeviceConfig.PIXEL_5.copy(locale = "ar", softButtons = false),
        renderingMode = SessionParams.RenderingMode.NORMAL,
        maxPercentDifference = 1.5,
    )

    private fun snap(name: String, appearance: MbAppearance, content: @Composable () -> Unit) {
        paparazzi.snapshot(name = name) {
            MbTheme(paletteId = "sidr", style = MbStyle.Waha, appearance = appearance, reducedMotion = true) { content() }
        }
    }

    @Test fun registerLight() = snap("register_sidr_waha_light", MbAppearance.Light) { Register() }
    @Test fun registerDark() = snap("register_sidr_waha_dark", MbAppearance.Dark) { Register() }
    @Test fun guardianHomeLight() = snap("guardian_home_sidr_waha_light", MbAppearance.Light) { GuardianHome() }
    @Test fun guardianHomeDark() = snap("guardian_home_sidr_waha_dark", MbAppearance.Dark) { GuardianHome() }

    @Test
    fun registerFullLength() {
        paparazzi.unsafeUpdateConfig(deviceConfig = DeviceConfig.PIXEL_5.copy(locale = "ar", softButtons = false, screenHeight = 4800))
        snap("register_sidr_waha_light_full", MbAppearance.Light) { Register() }
    }

    @Test
    fun guardianHomeFullLength() {
        paparazzi.unsafeUpdateConfig(deviceConfig = DeviceConfig.PIXEL_5.copy(locale = "ar", softButtons = false, screenHeight = 4800))
        snap("guardian_home_sidr_waha_light_full", MbAppearance.Light) { GuardianHome() }
    }

    @Composable
    private fun Register() {
        val pupils = listOf(
            "ليلى بن سالم" to null, "محمد بلعيد" to null, "ياسين بوعلام" to null,
            "نبيل العربي" to "absent", "رنا بن يحيى" to "late", "أسماء بوزيد" to "present",
            "أميرة بن علي" to "present", "سلمى قادري" to "present", "عمر مرابط" to "present", "لينا حداد" to "present",
        )
        val roster = pupils.mapIndexed { i, (name, _) -> RosterEntryDto(studentId = "p$i", name = name) }
        val marks = pupils.mapIndexed { i, (_, mark) -> "p$i" to mark }.toMap()
        val reg = RegisterViewDto(
            session = AttendanceSessionRef(
                id = "s1",
                group = GroupRef("g1", "العربية للمبتدئين"),
                sessionDate = "2026-12-03",
                startTime = "13:30",
                endTime = "14:30",
                room = RoomRef("r1", "المكتبة"),
            ),
            scope = "session",
            status = "in_progress",
            revision = 1,
            dueAt = "2026-12-03T14:45:00Z",
            overdue = false,
            teacherOfRecord = TeacherOfRecordDto("t1", "أمينة بوزيد", "timetable"),
            labels = MarkLabelsDto(present = "حاضر", absent = "غائب", late = "متأخر", excused = "بعذر"),
            roster = roster,
            correctionWindowEndsAt = "2026-12-06T23:59:00Z",
            can = RegisterCanDto(write = true, submit = true, correct = false, release = false, submitLate = false),
            serverTime = "2026-12-03T13:41:00Z",
        )
        val order = registerOrder(roster, marks).map { it.studentId }
        RegisterContent(
            reg = reg,
            marks = marks,
            order = order,
            unmarkedAtOpen = 3,
            dateLabel = "الخميس 3 ديسمبر",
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
    private fun GuardianHome() {
        val today = LocalDate.parse("2026-12-03")
        val week = schoolWeek(today, listOf(5, 6))
        val marks = listOf("present", "late", "present", "present", "present")
        val entries = week.zip(marks).map { (day, mark) ->
            FamilyEntryDto(registerDate = day.toString(), scope = "session", groupLabel = "الأولى أ", startTime = "08:00", endTime = "09:00", mark = mark, corrected = false)
        }
        FamilyHomeContent(
            data = FamilyHomeData(
                schoolName = "مدرسة النور النموذجية",
                personName = "لينا عمراني",
                formOfAddress = "f",
                role = "guardian",
                children = listOf(ChildSummary("c1", "إلياس عمراني"), ChildSummary("c2", "سعاد عمراني")),
                selectedChildId = "c1",
                childName = "إلياس عمراني",
                today = today,
                now = LocalTime.of(16, 20),
                weekDays = week,
                entries = entries,
                notice = FamilyNotice("n1", "ستبدأ حصص يوم الأربعاء بعد التجمع الصباحي في القاعات.", LocalDate.parse("2026-11-29"), unread = true),
                nextSessions = listOf(
                    SessionView("x1", GroupRef("g1", "العربية"), "2026-12-06", "08:00", "09:00", "scheduled", teacher = NamedRef("t1", "أمينة بوزيد")),
                    SessionView("x2", GroupRef("g2", "الرياضيات"), "2026-12-06", "09:15", "10:15", "scheduled"),
                    SessionView("x3", GroupRef("g3", "القرآن الكريم"), "2026-12-06", "10:30", "11:30", "scheduled"),
                ),
                schoolPhone = null,
                language = "ar",
                monthNames = "maghreb",
            ),
            onMessageSchool = {}, onSelectChild = {},
            onOpenAttendance = {},
            onOpenMessages = {},
            onOpenAccount = {},
            onCall = null,
        )
    }
}
