package com.manbitna.app.admin.attendance

import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.verticalScroll
import androidx.compose.material3.Button
import androidx.compose.material3.CircularProgressIndicator
import androidx.compose.material3.OutlinedTextField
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
import com.manbitna.app.ui.components.MbOption
import com.manbitna.app.ui.components.MbSelect
import com.manbitna.app.ui.components.MbSwitch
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
        Text(stringResource(R.string.attendance_settings_title))
        vm.problem?.let { Text(it.title.ifBlank { stringResource(R.string.android_school_work_unavailable) }) }
        if (vm.saved) Text(stringResource(R.string.attendance_settings_saved))
        val s = vm.settings
        if (s == null) {
            if (vm.problem == null) CircularProgressIndicator()
            else Button(onClick = { scope.launch { vm.load() } }) { Text(stringResource(R.string.sync_retry)) }
            return@Column
        }
        var windowDays by rememberSaveable { mutableStateOf(s.correctionWindowTeachingDays.toString()) }
        var cutoff by rememberSaveable { mutableStateOf(s.dailyCutoffTime) }
        var grace by rememberSaveable { mutableStateOf(s.sessionGraceMinutes.toString()) }
        var releasePolicy by rememberSaveable { mutableStateOf(s.releasePolicy) }
        var selfCheckIn by rememberSaveable { mutableStateOf(s.selfCheckIn) }
        var arrivalNotifications by rememberSaveable { mutableStateOf(s.arrivalNotifications) }
        var lead by rememberSaveable { mutableStateOf(s.checkInLeadMinutes.toString()) }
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
        OutlinedTextField(value = windowDays, onValueChange = { windowDays = it }, label = { Text(stringResource(R.string.attendance_settings_window_label)) }, modifier = Modifier.fillMaxWidth())
        OutlinedTextField(value = cutoff, onValueChange = { cutoff = it }, label = { Text(stringResource(R.string.attendance_settings_cutoff_label)) }, modifier = Modifier.fillMaxWidth())
        OutlinedTextField(value = grace, onValueChange = { grace = it }, label = { Text(stringResource(R.string.attendance_settings_grace_label)) }, modifier = Modifier.fillMaxWidth())
        Text(stringResource(R.string.attendance_settings_check_in_title))
        MbSwitch(selfCheckIn, { selfCheckIn = it }, stringResource(R.string.attendance_settings_self_check_in))
        MbSwitch(arrivalNotifications, { arrivalNotifications = it }, stringResource(R.string.attendance_settings_arrival_notifications))
        OutlinedTextField(value = lead, onValueChange = { lead = it }, label = { Text(stringResource(R.string.attendance_settings_check_in_lead)) }, modifier = Modifier.fillMaxWidth())
        Button(enabled = !saving && windowDays.toIntOrNull() != null && grace.toIntOrNull() != null && lead.toIntOrNull() != null, onClick = {
            saving = true
            scope.launch {
                try {
                    vm.save(
                        AttendanceSettingsUpdate(
                            releasePolicy = releasePolicy,
                            correctionWindowTeachingDays = windowDays.toIntOrNull(),
                            dailyCutoffTime = cutoff,
                            sessionGraceMinutes = grace.toIntOrNull(),
                            selfCheckIn = selfCheckIn,
                            arrivalNotifications = arrivalNotifications,
                            checkInLeadMinutes = lead.toIntOrNull(),
                        )
                    )
                } finally {
                    saving = false
                }
            }
        }) { Text(stringResource(R.string.attendance_settings_save)) }
    }
}
