package com.manbitna.app.extrasessions

import androidx.compose.foundation.background
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.padding
import androidx.compose.runtime.Composable
import androidx.compose.ui.Modifier
import androidx.compose.ui.unit.dp
import app.cash.paparazzi.DeviceConfig
import app.cash.paparazzi.Paparazzi
import com.android.resources.Density as ResourceDensity
import com.manbitna.app.api.CheckFinding
import com.manbitna.app.api.CheckResult
import com.manbitna.app.api.ExtraSession
import com.manbitna.app.api.ExtraSessionDetail
import com.manbitna.app.api.ExtraSessionEvent
import com.manbitna.app.api.ExtraSessionInfo
import com.manbitna.app.api.GroupRef
import com.manbitna.app.api.NamedRef
import com.manbitna.app.api.SessionType
import com.manbitna.app.api.SessionView
import com.manbitna.app.attendance.UpcomingLesson
import com.manbitna.app.attendance.UpcomingLessonContent
import com.manbitna.app.schedule.SessionWeekTable
import com.manbitna.app.schedule.WeekAgendaContent
import com.manbitna.app.schedule.WeekAgendaData
import com.manbitna.app.ui.MbDigits
import com.manbitna.app.ui.theme.LocalMbColors
import com.manbitna.app.ui.theme.MbAppearance
import com.manbitna.app.ui.theme.MbStyle
import com.manbitna.app.ui.theme.MbTheme
import java.time.LocalDate
import java.time.LocalDateTime
import org.junit.Rule
import org.junit.Test

/** 039 FR-017/018: the extra mark in the week, the agenda and the dated page; the check and the direction's sheet. Fictional data. */
class ExtraSessionScreensTest {
    @get:Rule
    val paparazzi = Paparazzi(
        deviceConfig = DeviceConfig.PIXEL_5.copy(
            locale = "ar", softButtons = false, screenWidth = 1170, screenHeight = 2532,
            density = ResourceDensity.XXHIGH, xdpi = 480, ydpi = 480,
        ),
        maxPercentDifference = 1.5,
    )

    private fun session(id: String, group: String, start: String, end: String, room: String?, extra: ExtraSessionInfo? = null, status: String = "scheduled") =
        SessionView(
            id = id, group = GroupRef("g-$id", group), sessionDate = "2026-12-16", startTime = start, endTime = end, status = status,
            room = room?.let { NamedRef("r-$id", it) }, teacher = NamedRef("t1", "أمينة بوزيد"), extra = extra != null, extraSession = extra,
        )

    private val week = listOf(
        session("a", "الأولى أ", "08:00", "09:00", "غرفة 1"),
        session("b", "الثانية أ", "09:15", "10:15", "غرفة 3"),
        session("c", "الأولى أ", "13:30", "14:30", "غرفة 3", ExtraSessionInfo("حصة تعويضية", "أحضروا كرّاسة الإملاء.")),
        session("d", "الثالثة أ", "15:00", "16:00", null, ExtraSessionInfo("مراجعة إضافية", null), status = "cancelled"),
    )

    private fun snap(name: String, appearance: MbAppearance = MbAppearance.Light, content: @Composable () -> Unit) =
        paparazzi.snapshot(name = name) {
            MbTheme(paletteId = "sidr", style = MbStyle.Waha, appearance = appearance, reducedMotion = true) {
                Column(Modifier.fillMaxSize().background(LocalMbColors.current.bg)) { content() }
            }
        }

    @Test fun teacherWeekLight() = snap("extra_week_390_light") {
        SessionWeekTable(
            sessions = week, days = (13..19).map { LocalDate.of(2026, 12, it) }, today = LocalDate.of(2026, 12, 16),
            weekendDays = listOf(5, 6), monthNames = "maghreb", digits = MbDigits(), modifier = Modifier.padding(16.dp),
        )
    }

    @Test fun teacherWeekDark() = snap("extra_week_390_dark", MbAppearance.Dark) {
        SessionWeekTable(
            sessions = week, days = (13..19).map { LocalDate.of(2026, 12, it) }, today = LocalDate.of(2026, 12, 16),
            weekendDays = listOf(5, 6), monthNames = "maghreb", digits = MbDigits(), modifier = Modifier.padding(16.dp),
        )
    }

    @Test fun directorAgenda() = snap("extra_agenda_390_light") {
        val now = LocalDateTime.of(2026, 12, 16, 10, 41)
        WeekAgendaContent(
            data = WeekAgendaData(week, timetableId = "t1"),
            days = (13..19).map { LocalDate.of(2026, 12, it) },
            selected = now.toLocalDate(), now = now, monthNames = "maghreb", failure = null,
            onRetry = {}, onSelect = {}, onToday = {}, onOpenSession = {}, onOpenTimetable = {}, onAddExtra = {},
        )
    }

    @Test fun datedPage() = snap("extra_upcoming_390_light") {
        UpcomingLessonContent(UpcomingLesson(week[2], null), "ar", "maghreb", {}, extraActions = { CheckAndChips() })
    }

    @Test fun directionSheetContent() = snap("extra_sheet_390_light") {
        Column(Modifier.padding(16.dp)) {
            ExtraSessionFacts(
                ExtraSessionDetail(
                    ExtraSession(
                        "c", GroupRef("g1", "الأولى أ"), "2026-12-16", "13:30", "14:30", NamedRef("r3", "غرفة 3"), NamedRef("t1", "أمينة بوزيد"),
                        SessionType("ty1", "حصة تعويضية", "makeup", true), "أحضروا كرّاسة الإملاء.", "scheduled", "teacher", "أمينة بوزيد",
                        seen = false, editable = true,
                    ),
                    reason = null,
                    check = CheckResult(listOf(CheckFinding("pupil_overlap", "warn", "ياسين عثماني وملاك سعدي في «حلقة القرآن» في هذا الوقت.")), emptyList()),
                    history = listOf(ExtraSessionEvent("added", "أمينة بوزيد", "android", "2026-12-15T09:42:00Z", null)),
                ),
                "Africa/Algiers", "maghreb",
            )
        }
    }

    @Composable
    private fun CheckAndChips() = Column(verticalArrangement = Arrangement.spacedBy(8.dp)) {
        ExtraChipRow {
            ExtraChoiceChip("غرفة 3", true, {})
            ExtraChoiceChip("غرفة 4", false, {})
        }
        ExtraCheckBlock(
            CheckResult(
                listOf(
                    CheckFinding("room_taken", "block", "غرفة 5 محجوزة في هذا الوقت. اختر غرفة أخرى أو «بلا غرفة».", "room"),
                    CheckFinding("pupil_overlap", "warn", "لدى بعض طلابك حصة أخرى في هذا الوقت: ياسين عثماني. يمكنك المتابعة."),
                ),
                emptyList(),
            ),
            roomChosen = true,
        )
    }
}
