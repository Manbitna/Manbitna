package com.manbitna.app.schedule

import androidx.compose.foundation.background
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.verticalScroll
import androidx.compose.runtime.Composable
import androidx.compose.ui.Modifier
import androidx.compose.ui.res.stringResource
import com.manbitna.app.R
import com.manbitna.app.api.SessionView
import com.manbitna.app.home.LoadEffect
import com.manbitna.app.ui.MbDigits
import com.manbitna.app.ui.components.MbEmptyState
import com.manbitna.app.ui.components.MbSkeleton
import com.manbitna.app.ui.components.MbTopBar
import com.manbitna.app.ui.theme.LocalMbColors
import com.manbitna.app.ui.theme.LocalMbSpacing
import java.time.LocalDate

/** «جدولي › الأسبوع» (051): the teacher's school week as the home's table draws it. */
@Composable
internal fun TeacherWeekScreen(
    vm: ScheduleViewModel,
    today: LocalDate,
    weekendDays: List<Int>,
    monthNames: String?,
    arabicIndic: Boolean,
    onOpenSession: (SessionView) -> Unit,
    modifier: Modifier = Modifier,
    /** 064 FR-033: the day a notification names; its week shows, that day selected. */
    date: LocalDate? = null,
) {
    val space = LocalMbSpacing.current
    val days = schoolWeekDays(date ?: today, weekendDays)
    LoadEffect("teacher-week", vm, days, failed = { vm.teacherWeekAnswer == Answer.Unavailable }) {
        vm.loadTeacherWeek(days.first().toString(), days.last().plusDays(1).toString())
    }
    Column(modifier.fillMaxSize().background(LocalMbColors.current.bg)) {
        MbTopBar(title = stringResource(R.string.schedule_teacher_title))
        Column(Modifier.verticalScroll(rememberScrollState()).padding(space.s4)) {
            when {
                vm.teacherWeek.isNotEmpty() -> SessionWeekTable(
                    sessions = vm.teacherWeek, days = days, today = today, weekendDays = weekendDays,
                    monthNames = monthNames, digits = MbDigits(arabicIndic = arabicIndic), onOpenSession = onOpenSession, selectedDay = date,
                )
                vm.teacherWeekAnswer == Answer.Received -> MbEmptyState(text = stringResource(R.string.schedule_teacher_empty))
                vm.teacherWeekAnswer == Answer.Unavailable -> MbEmptyState(text = stringResource(R.string.android_schedule_unavailable))
                else -> MbSkeleton(rows = 3)
            }
        }
    }
}
