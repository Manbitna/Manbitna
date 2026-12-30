package com.manbitna.app.admin.settings

import com.manbitna.app.followup.LocalRows
import com.manbitna.app.followup.QueueSource
import com.manbitna.app.ui.components.MbDataViewState
import com.manbitna.app.ui.components.MbDataRow
import com.manbitna.app.ui.components.MbDataChip
import com.manbitna.app.ui.components.MbDataAction
import com.manbitna.app.ui.components.MbDataPhase
import com.manbitna.app.ui.components.MbStatusKind
import com.manbitna.app.ui.components.MbBanner
import com.manbitna.app.ui.components.MbBannerKind
import com.manbitna.app.ui.components.MbButtonVariant
import com.manbitna.app.ui.components.MbButton
import com.manbitna.app.home.LoadEffect
import android.net.Uri
import androidx.activity.compose.rememberLauncherForActivityResult
import androidx.activity.result.PickVisualMediaRequest
import androidx.activity.result.contract.ActivityResultContracts
import androidx.compose.foundation.background
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.ExperimentalLayoutApi
import androidx.compose.foundation.layout.FlowRow
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.PaddingValues
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.material3.Button
import androidx.compose.material3.Card
import androidx.compose.material3.CircularProgressIndicator
import androidx.compose.material3.FilterChip
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.OutlinedTextField
import androidx.compose.material3.Text
import androidx.compose.material3.TextButton
import androidx.compose.runtime.Composable
import androidx.compose.runtime.CompositionLocalProvider
import androidx.compose.runtime.collectAsState
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.saveable.rememberSaveable
import androidx.compose.runtime.setValue
import androidx.compose.ui.input.pointer.PointerEventPass
import androidx.compose.ui.input.pointer.PointerInputScope
import androidx.compose.ui.input.pointer.pointerInput
import androidx.compose.ui.platform.LocalFocusManager
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.platform.LocalLayoutDirection
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.unit.LayoutDirection
import androidx.compose.ui.unit.dp
import com.manbitna.api.SettingsUpdate
import com.manbitna.app.R
import com.manbitna.app.ui.LocalMbDigits
import com.manbitna.app.ui.components.MbDialog
import com.manbitna.app.ui.components.MbSelect
import com.manbitna.app.ui.failureRes
import com.manbitna.app.ui.theme.MbTokens
import com.manbitna.app.ui.uiLanguage

/**
 * School settings and branding screen (feature 001 T058; US2, FR-003, FR-004, FR-025).
 * Offers only catalog palettes (the typeface is no longer a choice, 012 research R13); uses Android Photo Picker for logo upload (no storage permission).
 */
@OptIn(ExperimentalLayoutApi::class)
@Composable
fun SchoolSettingsScreen(
    viewModel: SettingsViewModel,
    modifier: Modifier = Modifier,
) {
    val state by viewModel.state.collectAsState()
    val context = LocalContext.current

    LoadEffect("settings", viewModel) { viewModel.load() }

    val settings = state.settings
    // Drafts survive a rotation (015 FR-034); a saved or reloaded school starts them afresh, a new logo does not (FR-042).
    val saved = settings?.copy(logoUrl = null)
    var nameAr by rememberSaveable(saved) { mutableStateOf(settings?.nameAr.orEmpty()) }
    var nameLatin by rememberSaveable(saved) { mutableStateOf(settings?.nameLatin.orEmpty()) }
    var paletteId by rememberSaveable(saved) { mutableStateOf(settings?.palette?.id.orEmpty()) }
    var timezone by rememberSaveable(saved) { mutableStateOf(settings?.timezone.orEmpty()) }
    var currency by rememberSaveable(saved) { mutableStateOf(settings?.currency.orEmpty()) }
    var digitSystem by rememberSaveable(saved) { mutableStateOf(settings?.digitSystem ?: "latn") }
    var monthNames by rememberSaveable(saved) { mutableStateOf(settings?.monthNames ?: "maghreb") }
    var calendarDisplay by rememberSaveable(saved) { mutableStateOf(settings?.calendarDisplay ?: "gregorian") }
    var attendanceMode by rememberSaveable(saved) { mutableStateOf(settings?.attendanceMode ?: "daily") }
    var defaultLanguage by rememberSaveable(saved) { mutableStateOf(settings?.defaultLanguage ?: "ar") }
    var enabledLanguages by rememberSaveable(saved) { mutableStateOf(settings?.enabledLanguages?.toSet() ?: setOf("ar")) }
    var weekendDays by rememberSaveable(saved) { mutableStateOf(settings?.weekendDays?.toSet() ?: setOf(5, 6)) }
    var phoneRegion by rememberSaveable(saved) { mutableStateOf(settings?.phoneRegion ?: "DZ") }
    var contactPhone by rememberSaveable(saved) { mutableStateOf(settings?.contactPhone.orEmpty()) }
    var contactEmail by rememberSaveable(saved) { mutableStateOf(settings?.contactEmail.orEmpty()) }
    var contactAddress by rememberSaveable(saved) { mutableStateOf(settings?.contactAddress.orEmpty()) }
    // Which action the outcome on screen belongs to, so it is shown beside that action (015 FR-041).
    var lastAction by rememberSaveable { mutableStateOf("save") }
    val language = uiLanguage()
    val digits = LocalMbDigits.current
    // The school's own choices, always including the value it has now (it is never taken away).
    val zoneChoices = remember(settings?.timezone, language, digits) { timeZoneOptions(settings?.timezone.orEmpty(), language, digits) }
    val currencyChoices = remember(settings?.currency, language) { currencyOptions(settings?.currency.orEmpty(), language) }
    val regionChoices = remember(settings?.phoneRegion, language) { regionOptions(settings?.phoneRegion.orEmpty(), language) }

    val photoPicker = rememberLauncherForActivityResult(ActivityResultContracts.PickVisualMedia()) { uri: Uri? ->
        if (uri != null) {
            val mime = context.contentResolver.getType(uri) ?: "image/png"
            val bytes = context.contentResolver.openInputStream(uri)?.use { it.readBytes() }
            if (bytes != null) {
                lastAction = "logo"
                viewModel.uploadLogo(bytes, mime)
            }
        }
    }

    val focus = LocalFocusManager.current
    LazyColumn(
        modifier = modifier
            .fillMaxSize()
            // The saved answer fills the form again: nothing is typed while it is on its way (015 FR-042).
            .then(if (state.loading && lastAction == "save") Modifier.pointerInput(Unit) { awaitTouchesAndDropThem() } else Modifier),
        contentPadding = PaddingValues(MbTokens.Space.s4),
        verticalArrangement = Arrangement.spacedBy(MbTokens.Space.s3),
    ) {
        if (settings == null) {
            // Not loaded yet: a spinner. Not loaded at all: why, and a retry, never an empty form.
            item(key = "loading") {
                val why = state.errorTitle ?: state.failure?.let { stringResource(failureRes(it)) }
                if (!state.loading && why != null) {
                    Column(verticalArrangement = Arrangement.spacedBy(MbTokens.Space.s2)) {
                        Text(why, color = MaterialTheme.colorScheme.error)
                        MbButton(stringResource(R.string.sync_retry), onClick = { viewModel.load() }, variant = MbButtonVariant.Secondary)
                    }
                } else {
                    CircularProgressIndicator()
                }
            }
            return@LazyColumn
        }

        // Identity
        item(key = "identity") {
            Card(modifier = Modifier.fillMaxWidth()) {
                Column(modifier = Modifier.padding(MbTokens.Space.s4), verticalArrangement = Arrangement.spacedBy(MbTokens.Space.s2)) {
                    Text(stringResource(R.string.settings_section_identity), style = MaterialTheme.typography.titleMedium)
                    OutlinedTextField(
                        value = nameAr,
                        onValueChange = { nameAr = it },
                        label = { Text(stringResource(R.string.setting_name_ar)) },
                        singleLine = true,
                        isError = state.fieldErrors["name_ar"] != null,
                        supportingText = state.fieldErrors["name_ar"]?.let { err -> { Text(err) } },
                        modifier = Modifier.fillMaxWidth(),
                    )
                    CompositionLocalProvider(LocalLayoutDirection provides LayoutDirection.Ltr) {
                        OutlinedTextField(
                            value = nameLatin,
                            onValueChange = { nameLatin = it },
                            label = { Text(stringResource(R.string.setting_name_latin)) },
                            singleLine = true,
                            isError = state.fieldErrors["name_latin"] != null,
                            supportingText = state.fieldErrors["name_latin"]?.let { err -> { Text(err) } },
                            modifier = Modifier.fillMaxWidth(),
                        )
                    }
                }
            }
        }

        // Branding (catalog only) & Logo (Photo Picker)
        item(key = "branding") {
            Card(modifier = Modifier.fillMaxWidth()) {
                Column(modifier = Modifier.padding(MbTokens.Space.s4), verticalArrangement = Arrangement.spacedBy(MbTokens.Space.s3)) {
                    Text(stringResource(R.string.settings_section_branding), style = MaterialTheme.typography.titleMedium)
                    Text(stringResource(R.string.setting_palette_hint), style = MaterialTheme.typography.bodyMedium, color = MaterialTheme.colorScheme.onSurfaceVariant)
                    FlowRow(horizontalArrangement = Arrangement.spacedBy(MbTokens.Space.s2)) {
                        state.selectablePalettes.forEach { p ->
                            val swatch = runCatching { Color(android.graphics.Color.parseColor(p.light.main)) }
                                .getOrDefault(MaterialTheme.colorScheme.primary)
                            FilterChip(
                                selected = paletteId == p.id,
                                onClick = { paletteId = p.id },
                                leadingIcon = {
                                    Box(modifier = Modifier.size(14.dp).clip(CircleShape).background(swatch))
                                },
                                label = { Text(p.nameAr) },
                            )
                        }
                    }

                    Text(stringResource(R.string.setting_logo), style = MaterialTheme.typography.labelLarge)
                    Text(stringResource(R.string.setting_logo_hint), style = MaterialTheme.typography.bodyMedium, color = MaterialTheme.colorScheme.onSurfaceVariant)
                    Row(horizontalArrangement = Arrangement.spacedBy(MbTokens.Space.s2)) {
                        MbButton(
                            stringResource(R.string.logo_choose),
                            onClick = {
                                photoPicker.launch(PickVisualMediaRequest(ActivityResultContracts.PickVisualMedia.ImageOnly))
                            },
                            variant = MbButtonVariant.Secondary,
                        )
                        if (settings?.logoUrl != null) {
                            TextButton(onClick = {
                                lastAction = "logo"
                                viewModel.removeLogo()
                            }) {
                                Text(stringResource(R.string.logo_remove))
                            }
                        }
                    }
                    // The outcome of a logo change is shown with the logo controls.
                    if (lastAction == "logo") SettingsOutcome(state, ignoreFields = emptySet())
                }
            }
        }

        // Calendar & digits
        item(key = "calendar") {
            Card(modifier = Modifier.fillMaxWidth()) {
                Column(modifier = Modifier.padding(MbTokens.Space.s4), verticalArrangement = Arrangement.spacedBy(MbTokens.Space.s2)) {
                    Text(stringResource(R.string.settings_section_calendar), style = MaterialTheme.typography.titleMedium)
                    // Chosen from lists, not typed: the time zones the school supports, every ISO currency and every ISO region.
                    MbSelect(
                        options = zoneChoices,
                        selectedId = timezone.ifBlank { null },
                        onSelect = { timezone = it },
                        label = stringResource(R.string.setting_timezone),
                        error = state.fieldErrors["timezone"],
                    )
                    MbSelect(
                        options = currencyChoices,
                        selectedId = currency.ifBlank { null },
                        onSelect = { currency = it },
                        label = stringResource(R.string.setting_currency),
                        error = state.fieldErrors["currency"],
                    )
                    MbSelect(
                        options = regionChoices,
                        selectedId = phoneRegion.ifBlank { null },
                        onSelect = { phoneRegion = it },
                        label = stringResource(R.string.setting_phone_region),
                        error = state.fieldErrors["phone_region"],
                    )

                    Text(stringResource(R.string.setting_weekend_days), style = MaterialTheme.typography.labelLarge)
                    FlowRow(horizontalArrangement = Arrangement.spacedBy(MbTokens.Space.s1)) {
                        listOf(
                            1 to R.string.weekday_1,
                            2 to R.string.weekday_2,
                            3 to R.string.weekday_3,
                            4 to R.string.weekday_4,
                            5 to R.string.weekday_5,
                            6 to R.string.weekday_6,
                            7 to R.string.weekday_7,
                        ).forEach { (day, labelRes) ->
                            FilterChip(
                                selected = day in weekendDays,
                                onClick = {
                                    weekendDays = if (day in weekendDays) weekendDays - day else weekendDays + day
                                },
                                label = { Text(stringResource(labelRes)) },
                            )
                        }
                    }
                    state.fieldErrors["weekend_days"]?.let { Text(it, color = MaterialTheme.colorScheme.error, style = MaterialTheme.typography.bodyMedium) }

                    Text(stringResource(R.string.setting_digit_system), style = MaterialTheme.typography.labelLarge)
                    FlowRow(horizontalArrangement = Arrangement.spacedBy(MbTokens.Space.s2)) {
                        FilterChip(selected = digitSystem == "latn", onClick = { digitSystem = "latn" }, label = { Text(stringResource(R.string.digit_latn)) })
                        FilterChip(selected = digitSystem == "arab", onClick = { digitSystem = "arab" }, label = { Text(stringResource(R.string.digit_arab)) })
                    }

                    Text(stringResource(R.string.setting_month_names), style = MaterialTheme.typography.labelLarge)
                    FlowRow(horizontalArrangement = Arrangement.spacedBy(MbTokens.Space.s2)) {
                        FilterChip(selected = monthNames == "maghreb", onClick = { monthNames = "maghreb" }, label = { Text(stringResource(R.string.month_names_maghreb)) })
                        FilterChip(selected = monthNames == "mashreq", onClick = { monthNames = "mashreq" }, label = { Text(stringResource(R.string.month_names_mashreq)) })
                        FilterChip(selected = monthNames == "egyptian", onClick = { monthNames = "egyptian" }, label = { Text(stringResource(R.string.month_names_egyptian)) })
                    }

                    Text(stringResource(R.string.setting_calendar_display), style = MaterialTheme.typography.labelLarge)
                    FlowRow(horizontalArrangement = Arrangement.spacedBy(MbTokens.Space.s2)) {
                        FilterChip(selected = calendarDisplay == "gregorian", onClick = { calendarDisplay = "gregorian" }, label = { Text(stringResource(R.string.calendar_gregorian)) })
                        FilterChip(selected = calendarDisplay == "hijri", onClick = { calendarDisplay = "hijri" }, label = { Text(stringResource(R.string.calendar_hijri)) })
                        FilterChip(selected = calendarDisplay == "both", onClick = { calendarDisplay = "both" }, label = { Text(stringResource(R.string.calendar_both)) })
                    }
                }
            }
        }

        // Languages, attendance & contacts
        item(key = "lang-attendance") {
            Card(modifier = Modifier.fillMaxWidth()) {
                Column(modifier = Modifier.padding(MbTokens.Space.s4), verticalArrangement = Arrangement.spacedBy(MbTokens.Space.s2)) {
                    Text(stringResource(R.string.settings_section_languages), style = MaterialTheme.typography.titleMedium)
                    FlowRow(horizontalArrangement = Arrangement.spacedBy(MbTokens.Space.s2)) {
                        listOf("ar" to R.string.language_ar, "fr" to R.string.language_fr, "en" to R.string.language_en).forEach { (lang, res) ->
                            FilterChip(
                                selected = lang in enabledLanguages,
                                onClick = {
                                    enabledLanguages = if (lang in enabledLanguages) enabledLanguages - lang else enabledLanguages + lang
                                },
                                label = { Text(stringResource(res)) },
                            )
                        }
                    }
                    Text(stringResource(R.string.setting_default_language), style = MaterialTheme.typography.labelLarge)
                    FlowRow(horizontalArrangement = Arrangement.spacedBy(MbTokens.Space.s2)) {
                        listOf("ar" to R.string.language_ar, "fr" to R.string.language_fr, "en" to R.string.language_en).forEach { (lang, res) ->
                            FilterChip(
                                selected = defaultLanguage == lang,
                                onClick = { defaultLanguage = lang },
                                label = { Text(stringResource(res)) },
                            )
                        }
                    }

                    Text(stringResource(R.string.settings_section_attendance), style = MaterialTheme.typography.titleMedium)
                    FlowRow(horizontalArrangement = Arrangement.spacedBy(MbTokens.Space.s2)) {
                        FilterChip(selected = attendanceMode == "daily", onClick = { attendanceMode = "daily" }, label = { Text(stringResource(R.string.attendance_daily)) })
                        FilterChip(selected = attendanceMode == "per_session", onClick = { attendanceMode = "per_session" }, label = { Text(stringResource(R.string.attendance_per_session)) })
                    }

                    Text(stringResource(R.string.settings_section_contacts), style = MaterialTheme.typography.titleMedium)
                    CompositionLocalProvider(LocalLayoutDirection provides LayoutDirection.Ltr) {
                        OutlinedTextField(
                            value = contactPhone, onValueChange = { contactPhone = it },
                            label = { Text(stringResource(R.string.setting_contact_phone)) }, singleLine = true,
                            isError = state.fieldErrors["contact_phone"] != null,
                            supportingText = state.fieldErrors["contact_phone"]?.let { err -> { Text(err) } },
                            modifier = Modifier.fillMaxWidth(),
                        )
                        OutlinedTextField(
                            value = contactEmail, onValueChange = { contactEmail = it },
                            label = { Text(stringResource(R.string.setting_contact_email)) }, singleLine = true,
                            isError = state.fieldErrors["contact_email"] != null,
                            supportingText = state.fieldErrors["contact_email"]?.let { err -> { Text(err) } },
                            modifier = Modifier.fillMaxWidth(),
                        )
                    }
                    OutlinedTextField(
                        value = contactAddress, onValueChange = { contactAddress = it },
                        label = { Text(stringResource(R.string.setting_contact_address)) },
                        isError = state.fieldErrors["contact_address"] != null,
                        supportingText = state.fieldErrors["contact_address"]?.let { err -> { Text(err) } },
                        modifier = Modifier.fillMaxWidth(),
                    )
                }
            }
        }

        item(key = "save") {
            Column(verticalArrangement = Arrangement.spacedBy(MbTokens.Space.s2)) {
                // The outcome of the save sits right above the button that caused it (015 FR-041).
                // Refusals of a field are shown by that field; the rest is shown here.
                if (lastAction == "save") SettingsOutcome(state, ignoreFields = SETTINGS_FIELDS_SHOWN_IN_PLACE)
                Button(
                    onClick = {
                        focus.clearFocus()
                        lastAction = "save"
                        viewModel.saveSettings(
                            SettingsUpdate(
                                nameAr = nameAr.trim(),
                                nameLatin = nameLatin.trim().ifBlank { null },
                                paletteId = paletteId.ifBlank { null },
                                timezone = timezone.trim(),
                                currency = currency.trim(),
                                weekendDays = weekendDays.sorted(),
                                digitSystem = digitSystem,
                                monthNames = monthNames,
                                calendarDisplay = calendarDisplay,
                                attendanceMode = attendanceMode,
                                phoneRegion = phoneRegion.trim(),
                                defaultLanguage = defaultLanguage,
                                enabledLanguages = enabledLanguages.toList(),
                                contactPhone = contactPhone.trim().ifBlank { null },
                                contactEmail = contactEmail.trim().ifBlank { null },
                                contactAddress = contactAddress.trim().ifBlank { null },
                            ),
                        )
                    },
                    enabled = !state.loading,
                    modifier = Modifier.fillMaxWidth(),
                ) {
                    Text(stringResource(R.string.action_save))
                }
            }
        }
    }
}

private suspend fun PointerInputScope.awaitTouchesAndDropThem() = awaitPointerEventScope {
    while (true) awaitPointerEvent(PointerEventPass.Initial).changes.forEach { it.consume() }
}

/** The fields that show their own refusal beside the control, so the outcome above Save does not repeat them. */
private val SETTINGS_FIELDS_SHOWN_IN_PLACE = setOf(
    "name_ar", "name_latin", "timezone", "currency", "phone_region", "weekend_days",
    "contact_phone", "contact_email", "contact_address",
)

/**
 * What the last action came to, in the school's language: "saved", the school's refusal, or a
 * translated line when the school did not answer. Never exception text (015 FR-039, FR-041).
 */
@Composable
private fun SettingsOutcome(state: SettingsUiState, ignoreFields: Set<String>) {
    val failureText = state.errorTitle ?: state.failure?.let { stringResource(failureRes(it)) }
    when {
        failureText != null -> Column {
            Text(failureText, color = MaterialTheme.colorScheme.error)
            state.fieldErrors.filterKeys { it !in ignoreFields }.values.forEach { err ->
                Text(err, color = MaterialTheme.colorScheme.error, style = MaterialTheme.typography.bodyMedium)
            }
        }
        state.noticeCode != null -> {
            val res = when (state.noticeCode) {
                "logo_saved" -> R.string.logo_saved
                "logo_removed" -> R.string.logo_removed
                else -> R.string.settings_saved
            }
            Text(stringResource(res), color = MaterialTheme.colorScheme.primary)
        }
    }
}

/** Campuses management screen (feature 001 T058; FR-002). */
@Composable
internal fun CampusesScreen(
    viewModel: SettingsViewModel,
    source: QueueSource,
    modifier: Modifier = Modifier,
) {
    val state by viewModel.state.collectAsState()
    var newName by rememberSaveable { mutableStateOf("") }
    var list by rememberSaveable { mutableStateOf(MbDataViewState()) }
    var archiveId by rememberSaveable { mutableStateOf<String?>(null) }
    var archiveReason by rememberSaveable(archiveId) { mutableStateOf("") }

    state.campuses.find { it.campusId == archiveId && it.archivedAt == null }?.let { campus ->
        MbDialog(
            title = stringResource(R.string.campus_archive_confirm, campus.name),
            body = stringResource(R.string.campus_archive_effect),
            confirmLabel = stringResource(R.string.action_archive),
            cancelLabel = stringResource(R.string.action_cancel),
            reasonLabel = stringResource(R.string.field_reason_required),
            reasonRequired = true,
            destructive = true,
            reason = archiveReason,
            onReasonChange = { archiveReason = it },
            onDismiss = { archiveId = null },
            onConfirm = { viewModel.archiveCampus(campus.campusId, archiveReason); archiveId = null },
        )
    }

    LoadEffect("campuses", viewModel) { viewModel.load() }

    val archive = stringResource(R.string.action_archive)
    LocalRows(
        source, "/admin/campuses/print", stringResource(R.string.campuses_title), stringResource(R.string.campuses_empty),
        rows = state.campuses.map { campus ->
            MbDataRow(
                campus.campusId, campus.name,
                chip = if (campus.archivedAt == null) null else MbDataChip(MbStatusKind.Neutral, stringResource(R.string.campus_archived_badge)),
                menu = if (campus.archivedAt == null) listOf(MbDataAction(archive, R.drawable.ic_inbox, danger = true) { archiveId = campus.campusId }) else emptyList(),
            )
        },
        modifier = modifier,
        phase = if (state.loading && state.campuses.isEmpty()) MbDataPhase.Loading else MbDataPhase.Ready,
        state = list,
        onState = { list = it },
        header = {
            Column(Modifier.padding(vertical = MbTokens.Space.s3), verticalArrangement = Arrangement.spacedBy(MbTokens.Space.s2)) {
                Row(modifier = Modifier.fillMaxWidth(), horizontalArrangement = Arrangement.spacedBy(MbTokens.Space.s2)) {
                    OutlinedTextField(
                        value = newName,
                        onValueChange = { newName = it },
                        label = { Text(stringResource(R.string.campus_name_label)) },
                        singleLine = true,
                        modifier = Modifier.weight(1f),
                    )
                    Button(
                        onClick = {
                            viewModel.addCampus(newName) { newName = "" }
                        },
                        enabled = newName.isNotBlank() && !state.loading,
                    ) {
                        Text(stringResource(R.string.action_add))
                    }
                }
                (state.errorTitle ?: state.failure?.let { stringResource(failureRes(it)) })?.let { MbBanner(MbBannerKind.Error, it) }
            }
        },
    )
}
