package com.manbitna.app.admin.attendance

import androidx.annotation.StringRes
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.verticalScroll
import androidx.compose.material3.CircularProgressIndicator
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberCoroutineScope
import androidx.compose.runtime.saveable.rememberSaveable
import androidx.compose.runtime.setValue
import androidx.compose.ui.Modifier
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.unit.dp
import com.manbitna.app.R
import com.manbitna.app.api.ApiProblem
import com.manbitna.app.api.AttendanceApi
import com.manbitna.app.api.AttendanceSettingsDto
import com.manbitna.app.api.AttendanceSettingsUpdate
import com.manbitna.app.api.ProblemException
import com.manbitna.app.ui.LocalMbDigits
import com.manbitna.app.ui.components.MbBanner
import com.manbitna.app.ui.components.MbBannerKind
import com.manbitna.app.ui.components.MbButton
import com.manbitna.app.ui.components.MbFieldKind
import com.manbitna.app.ui.components.MbOption
import com.manbitna.app.ui.components.MbSelect
import com.manbitna.app.ui.components.MbSwitch
import com.manbitna.app.ui.components.MbTextField
import com.manbitna.app.ui.components.MbTimePicker
import com.manbitna.app.ui.problemText
import kotlinx.coroutines.launch

/** State holder for AttendanceSettingsScreen (feature 004 US1 T061, US7 T150). */
class AttendanceSettingsViewModel(private val api: AttendanceApi) {
    var settings by mutableStateOf<AttendanceSettingsDto?>(null)
        private set
    var problem by mutableStateOf<ApiProblem?>(null)
        private set
    var saved by mutableStateOf(false)
        private set

    suspend fun load(): Boolean = runCatchingProblem {
        settings = api.getAttendanceSettings()
    }

    suspend fun save(update: AttendanceSettingsUpdate): Boolean = runCatchingProblem {
        settings = api.updateAttendanceSettings(update)
        saved = true
    }

    fun clearOutcome() {
        problem = null
        saved = false
    }

    private suspend fun runCatchingProblem(block: suspend () -> Unit): Boolean {
        problem = null
        saved = false
        return try {
            block()
            true
        } catch (e: ProblemException) {
            problem = e.problem
            false
        }
    }
}

/** Office attendance settings and cover coordinator screen (feature 004 T061, T150). */
@Composable
fun AttendanceSettingsScreen(
    vm: AttendanceSettingsViewModel,
    modifier: Modifier = Modifier,
) {
    val scope = rememberCoroutineScope()
    LaunchedEffect(Unit) { vm.load() }
    var saving by remember { mutableStateOf(false) }
    Column(
        modifier = modifier.fillMaxWidth().verticalScroll(rememberScrollState()).padding(16.dp),
        verticalArrangement = Arrangement.spacedBy(12.dp),
    ) {
        val s = vm.settings
        if (s == null) {
            vm.problem?.let { MbBanner(MbBannerKind.Error, problemText(it), actionLabel = stringResource(R.string.sync_retry), onAction = { scope.launch { vm.load() } }) }
                ?: CircularProgressIndicator()
            return@Column
        }
        var windowDays by rememberSaveable { mutableStateOf(s.correctionWindowTeachingDays.toString()) }
        var cutoff by rememberSaveable { mutableStateOf(s.dailyCutoffTime) }
        var grace by rememberSaveable { mutableStateOf(s.sessionGraceMinutes.toString()) }
        var releasePolicy by rememberSaveable { mutableStateOf(s.releasePolicy) }
        var selfCheckIn by rememberSaveable { mutableStateOf(s.selfCheckIn) }
        var arrivalNotifications by rememberSaveable { mutableStateOf(s.arrivalNotifications) }
        var lead by rememberSaveable { mutableStateOf(s.checkInLeadMinutes.toString()) }
        // Set by a save with a number out of range: each such field then says its range until it is right.
        var refused by rememberSaveable { mutableStateOf(false) }
        Text(
            stringResource(
                if (s.attendanceMode == "daily") R.string.attendance_settings_mode_daily
                else R.string.attendance_settings_mode_per_session
            )
        )
        Text(stringResource(R.string.attendance_settings_mode_note))
        s.coverCoordinator?.let { c -> Text(stringResource(R.string.attendance_settings_coordinator_current, c.personName)) }
            ?: Text(stringResource(R.string.attendance_settings_coordinator_none))
        MbSelect(
            options = listOf(
                MbOption("on_submission", stringResource(R.string.attendance_settings_release_on_submission)),
                MbOption("office_review", stringResource(R.string.attendance_settings_release_office_review)),
            ),
            selectedId = releasePolicy,
            onSelect = { releasePolicy = it },
            label = stringResource(R.string.attendance_settings_release_label),
        )
        BoundedField(windowDays, { windowDays = it }, R.string.attendance_settings_window_label, WINDOW_DAYS, R.string.attendance_settings_error_window, refused)
        MbTimePicker(stringResource(R.string.attendance_settings_cutoff_label), cutoff, { cutoff = it }, error = vm.problem?.errors?.get("daily_cutoff_time"))
        BoundedField(grace, { grace = it }, R.string.attendance_settings_grace_label, GRACE_MINUTES, R.string.attendance_settings_error_grace, refused)
        Text(stringResource(R.string.attendance_settings_check_in_title))
        MbSwitch(selfCheckIn, { selfCheckIn = it }, stringResource(R.string.attendance_settings_self_check_in))
        MbSwitch(arrivalNotifications, { arrivalNotifications = it }, stringResource(R.string.attendance_settings_arrival_notifications))
        BoundedField(lead, { lead = it }, R.string.attendance_settings_check_in_lead, LEAD_MINUTES, R.string.attendance_settings_error_check_in_lead, refused)
        // Right above the button that caused it (015 FR-042).
        vm.problem?.let { MbBanner(MbBannerKind.Error, problemText(it)) }
        if (vm.saved) MbBanner(MbBannerKind.Success, stringResource(R.string.attendance_settings_saved))
        MbButton(
            stringResource(R.string.attendance_settings_save),
            {
                val days = windowDays.number(WINDOW_DAYS)
                val graceMinutes = grace.number(GRACE_MINUTES)
                val leadMinutes = lead.number(LEAD_MINUTES)
                refused = days == null || graceMinutes == null || leadMinutes == null
                if (refused) vm.clearOutcome() else scope.launch {
                    saving = true
                    try {
                        vm.save(
                            AttendanceSettingsUpdate(
                                releasePolicy = releasePolicy,
                                correctionWindowTeachingDays = days,
                                dailyCutoffTime = cutoff,
                                sessionGraceMinutes = graceMinutes,
                                selfCheckIn = selfCheckIn,
                                arrivalNotifications = arrivalNotifications,
                                checkInLeadMinutes = leadMinutes,
                            )
                        )
                    } finally {
                        saving = false
                    }
                }
            },
            Modifier.fillMaxWidth(), loading = saving, enabled = !saving,
        )
    }
}

/** The limits of the school's settings (004), checked again by the server. */
private val WINDOW_DAYS = 0..5
private val GRACE_MINUTES = 0..240
private val LEAD_MINUTES = 0..60

/** The number typed, in any digits, when it is within [range]. */
private fun String.number(range: IntRange): Int? = trim().toIntOrNull()?.takeIf { it in range }

@Composable
private fun BoundedField(value: String, onChange: (String) -> Unit, @StringRes label: Int, range: IntRange, @StringRes error: Int, refused: Boolean) {
    val digits = LocalMbDigits.current
    MbTextField(
        value, onChange, stringResource(label), kind = MbFieldKind.Number,
        error = if (refused && value.number(range) == null) stringResource(error, digits.format(range.first), digits.format(range.last)) else null,
    )
}
