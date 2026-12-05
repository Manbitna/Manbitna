package com.manbitna.app.admin.settings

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
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.lazy.items
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.material3.Button
import androidx.compose.material3.Card
import androidx.compose.material3.CircularProgressIndicator
import androidx.compose.material3.FilterChip
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.OutlinedButton
import androidx.compose.material3.OutlinedTextField
import androidx.compose.material3.Text
import androidx.compose.material3.TextButton
import androidx.compose.runtime.Composable
import androidx.compose.runtime.CompositionLocalProvider
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.collectAsState
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.saveable.rememberSaveable
import androidx.compose.runtime.setValue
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
import com.manbitna.app.ui.components.MbDialog
import com.manbitna.app.ui.theme.MbTokens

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

    LaunchedEffect(viewModel) { viewModel.load() }

    val settings = state.settings
    var nameAr by remember(settings) { mutableStateOf(settings?.nameAr.orEmpty()) }
    var nameLatin by remember(settings) { mutableStateOf(settings?.nameLatin.orEmpty()) }
    var paletteId by remember(settings) { mutableStateOf(settings?.palette?.id.orEmpty()) }
    var timezone by remember(settings) { mutableStateOf(settings?.timezone.orEmpty()) }
    var currency by remember(settings) { mutableStateOf(settings?.currency.orEmpty()) }
    var digitSystem by remember(settings) { mutableStateOf(settings?.digitSystem ?: "latn") }
    var monthNames by remember(settings) { mutableStateOf(settings?.monthNames ?: "maghreb") }
    var calendarDisplay by remember(settings) { mutableStateOf(settings?.calendarDisplay ?: "gregorian") }
    var attendanceMode by remember(settings) { mutableStateOf(settings?.attendanceMode ?: "daily") }
    var defaultLanguage by remember(settings) { mutableStateOf(settings?.defaultLanguage ?: "ar") }
    var enabledLanguages by remember(settings) { mutableStateOf(settings?.enabledLanguages?.toSet() ?: setOf("ar")) }
    var weekendDays by remember(settings) { mutableStateOf(settings?.weekendDays?.toSet() ?: setOf(5, 6)) }
    var phoneRegion by remember(settings) { mutableStateOf(settings?.phoneRegion ?: "DZ") }
    var contactPhone by remember(settings) { mutableStateOf(settings?.contactPhone.orEmpty()) }
    var contactEmail by remember(settings) { mutableStateOf(settings?.contactEmail.orEmpty()) }
    var contactAddress by remember(settings) { mutableStateOf(settings?.contactAddress.orEmpty()) }

    val photoPicker = rememberLauncherForActivityResult(ActivityResultContracts.PickVisualMedia()) { uri: Uri? ->
        if (uri != null) {
            val mime = context.contentResolver.getType(uri) ?: "image/png"
            val bytes = context.contentResolver.openInputStream(uri)?.use { it.readBytes() }
            if (bytes != null) {
                viewModel.uploadLogo(bytes, mime)
            }
        }
    }

    LazyColumn(
        modifier = modifier
            .fillMaxSize()
            .padding(MbTokens.Space.s4),
        verticalArrangement = Arrangement.spacedBy(MbTokens.Space.s3),
    ) {
        if (state.loading && settings == null) {
            item(key = "loading") { CircularProgressIndicator() }
            return@LazyColumn
        }

        state.noticeCode?.let { code ->
            item(key = "notice") {
                val res = when (code) {
                    "logo_saved" -> R.string.logo_saved
                    "logo_removed" -> R.string.logo_removed
                    else -> R.string.settings_saved
                }
                Text(stringResource(res), color = MaterialTheme.colorScheme.primary)
            }
        }

        state.errorTitle?.let { msg ->
            item(key = "error") {
                Column {
                    Text(msg, color = MaterialTheme.colorScheme.error)
                    state.fieldErrors.values.forEach { err ->
                        Text(err, color = MaterialTheme.colorScheme.error, style = MaterialTheme.typography.bodyMedium)
                    }
                }
            }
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
                        modifier = Modifier.fillMaxWidth(),
                    )
                    CompositionLocalProvider(LocalLayoutDirection provides LayoutDirection.Ltr) {
                        OutlinedTextField(
                            value = nameLatin,
                            onValueChange = { nameLatin = it },
                            label = { Text(stringResource(R.string.setting_name_latin)) },
                            singleLine = true,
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
                        OutlinedButton(
                            onClick = {
                                photoPicker.launch(PickVisualMediaRequest(ActivityResultContracts.PickVisualMedia.ImageOnly))
                            },
                        ) {
                            Text(stringResource(R.string.logo_choose))
                        }
                        if (settings?.logoUrl != null) {
                            TextButton(onClick = viewModel::removeLogo) {
                                Text(stringResource(R.string.logo_remove))
                            }
                        }
                    }
                }
            }
        }

        // Calendar & digits
        item(key = "calendar") {
            Card(modifier = Modifier.fillMaxWidth()) {
                Column(modifier = Modifier.padding(MbTokens.Space.s4), verticalArrangement = Arrangement.spacedBy(MbTokens.Space.s2)) {
                    Text(stringResource(R.string.settings_section_calendar), style = MaterialTheme.typography.titleMedium)
                    CompositionLocalProvider(LocalLayoutDirection provides LayoutDirection.Ltr) {
                        OutlinedTextField(
                            value = timezone,
                            onValueChange = { timezone = it },
                            label = { Text(stringResource(R.string.setting_timezone)) },
                            singleLine = true,
                            modifier = Modifier.fillMaxWidth(),
                        )
                        OutlinedTextField(
                            value = currency,
                            onValueChange = { currency = it.uppercase() },
                            label = { Text(stringResource(R.string.setting_currency)) },
                            singleLine = true,
                            modifier = Modifier.fillMaxWidth(),
                        )
                        OutlinedTextField(
                            value = phoneRegion,
                            onValueChange = { phoneRegion = it.uppercase() },
                            label = { Text(stringResource(R.string.setting_phone_region)) },
                            singleLine = true,
                            modifier = Modifier.fillMaxWidth(),
                        )
                    }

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

                    Text(stringResource(R.string.setting_digit_system), style = MaterialTheme.typography.labelLarge)
                    Row(horizontalArrangement = Arrangement.spacedBy(MbTokens.Space.s2)) {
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
                        OutlinedTextField(value = contactPhone, onValueChange = { contactPhone = it }, label = { Text(stringResource(R.string.setting_contact_phone)) }, singleLine = true, modifier = Modifier.fillMaxWidth())
                        OutlinedTextField(value = contactEmail, onValueChange = { contactEmail = it }, label = { Text(stringResource(R.string.setting_contact_email)) }, singleLine = true, modifier = Modifier.fillMaxWidth())
                    }
                    OutlinedTextField(value = contactAddress, onValueChange = { contactAddress = it }, label = { Text(stringResource(R.string.setting_contact_address)) }, modifier = Modifier.fillMaxWidth())
                }
            }
        }

        item(key = "save") {
            Button(
                onClick = {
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

/** Campuses management screen (feature 001 T058; FR-002). */
@Composable
fun CampusesScreen(
    viewModel: SettingsViewModel,
    modifier: Modifier = Modifier,
) {
    val state by viewModel.state.collectAsState()
    var newName by rememberSaveable { mutableStateOf("") }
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

    LaunchedEffect(viewModel) { viewModel.load() }

    LazyColumn(
        modifier = modifier
            .fillMaxSize()
            .padding(MbTokens.Space.s4),
        verticalArrangement = Arrangement.spacedBy(MbTokens.Space.s3),
    ) {
        item(key = "add-campus") {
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
                        viewModel.addCampus(newName)
                        newName = ""
                    },
                    enabled = newName.isNotBlank() && !state.loading,
                ) {
                    Text(stringResource(R.string.action_add))
                }
            }
        }
        state.errorTitle?.let { msg ->
            item(key = "error") { Text(msg, color = MaterialTheme.colorScheme.error) }
        }
        if (state.campuses.isEmpty() && !state.loading) {
            item(key = "empty") { Text(stringResource(R.string.campuses_empty)) }
        }
        items(state.campuses, key = { it.campusId }) { campus ->
            Card(modifier = Modifier.fillMaxWidth()) {
                Row(
                    modifier = Modifier.fillMaxWidth().padding(MbTokens.Space.s4),
                    horizontalArrangement = Arrangement.SpaceBetween,
                ) {
                    Column(modifier = Modifier.weight(1f)) {
                        Text(campus.name, style = MaterialTheme.typography.titleMedium)
                        if (campus.archivedAt != null) {
                            Text(
                                stringResource(R.string.campus_archived_badge),
                                style = MaterialTheme.typography.labelSmall,
                                color = MaterialTheme.colorScheme.onSurfaceVariant,
                            )
                        }
                    }
                    if (campus.archivedAt == null) {
                        TextButton(onClick = { archiveId = campus.campusId }) {
                            Text(stringResource(R.string.action_archive))
                        }
                    }
                }
            }
        }
    }
}
