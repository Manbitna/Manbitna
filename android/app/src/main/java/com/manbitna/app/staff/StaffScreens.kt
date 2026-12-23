package com.manbitna.app.staff

import com.manbitna.app.home.NoPull
import com.manbitna.app.home.LoadEffect
import com.manbitna.app.ui.components.MbProfilePhotoPicker
import com.manbitna.app.ui.components.MbProfilePortrait
import com.manbitna.app.ui.components.MbProfilePhotoEditor
import com.manbitna.app.ui.components.ProfilePhotoDraft
import androidx.compose.foundation.background
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.verticalScroll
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
import com.manbitna.app.R
import com.manbitna.app.api.AvailabilityWindow
import com.manbitna.app.api.StaffCreationOptions
import com.manbitna.app.api.StaffPersonCandidate
import com.manbitna.app.ui.components.MbCheckbox
import com.manbitna.app.ui.components.MbSelect
import kotlinx.coroutines.CancellationException
import kotlinx.coroutines.delay
import com.manbitna.app.home.rememberScreenDraft
import com.manbitna.app.ui.components.BidiTimeText
import com.manbitna.app.ui.components.MbAvatar
import com.manbitna.app.ui.components.MbBanner
import com.manbitna.app.ui.components.MbBannerKind
import com.manbitna.app.ui.components.MbBottomSheet
import com.manbitna.app.ui.components.MbButton
import com.manbitna.app.ui.components.MbButtonVariant
import com.manbitna.app.ui.components.MbDetailRow
import com.manbitna.app.ui.components.MbDetails
import com.manbitna.app.ui.components.MbDatePicker
import com.manbitna.app.ui.components.MbEmptyState
import com.manbitna.app.ui.components.MbFieldKind
import com.manbitna.app.ui.components.MbListRow
import com.manbitna.app.ui.components.MbOption
import com.manbitna.app.ui.components.MbSearchField
import com.manbitna.app.ui.components.MbSectionHeader
import com.manbitna.app.ui.components.MbSegmented
import com.manbitna.app.ui.components.MbSelect
import com.manbitna.app.ui.components.MbStatusChip
import com.manbitna.app.ui.components.MbStatusKind
import com.manbitna.app.ui.components.MbTextField
import com.manbitna.app.ui.components.MbTextArea
import com.manbitna.app.ui.components.MbTopBar
import com.manbitna.app.ui.components.weekdayStringRes
import com.manbitna.app.ui.theme.LocalMbColors
import com.manbitna.app.ui.theme.LocalMbSpacing
import com.manbitna.app.api.StaffDirectory
import kotlinx.coroutines.launch
import java.time.LocalDate

/** US2 Staff directory screen with Arabic search, kind filter and add-staff form. */
@Composable
fun StaffDirectoryScreen(
    vm: StaffViewModel,
    onOpenStaff: (String) -> Unit,
    onBack: (() -> Unit)? = null,
    modifier: Modifier = Modifier,
    selectionOnly: Boolean = false,
    print: suspend (path: String, body: org.json.JSONObject) -> ByteArray = { _, _ -> ByteArray(0) },
    onOpenWeek: ((String) -> Unit)? = null,
) {
    val colors = LocalMbColors.current
    val space = LocalMbSpacing.current
    var showAdd by rememberSaveable { mutableStateOf(false) }
    var searchText by rememberSaveable(vm) { mutableStateOf(vm.query) }

    val title = stringResource(when (vm.directoryFilter) {
        StaffDirectory.Teachers -> R.string.teachers_directory_title
        StaffDirectory.Employees -> R.string.employees_directory_title
        null -> if (selectionOnly) R.string.absence_field_teacher else R.string.staff_title
    })

    LoadEffect("staff", vm, searchText) {
        if (!selectionOnly) return@LoadEffect
        if (searchText.isNotEmpty()) kotlinx.coroutines.delay(300)
        if (!vm.search(q = searchText)) markFailed()
    }

    val addTitle = stringResource(if (vm.directoryFilter == StaffDirectory.Teachers) R.string.teachers_directory_add else R.string.staff_add)
    val closeAdd: () -> Unit = {
        showAdd = false
        vm.clearProblem()
    }
    androidx.activity.compose.BackHandler(enabled = showAdd, onBack = closeAdd)

    Column(modifier = modifier.fillMaxSize().background(colors.bg)) {
        MbTopBar(
            title = if (showAdd) addTitle else title,
            onBack = if (showAdd) closeAdd else onBack,
            backLabel = stringResource(R.string.action_back),
            actions = if (!showAdd && !selectionOnly && vm.canCreate) ({
                MbButton(
                    text = addTitle,
                    onClick = { showAdd = true },
                    variant = MbButtonVariant.Quiet,
                )
            }) else null,
        )

        vm.problem?.let { p ->
            MbBanner(
                kind = MbBannerKind.Error,
                text = p.title,
                onClose = vm::clearProblem,
                closeLabel = stringResource(R.string.action_close),
                modifier = Modifier.padding(horizontal = space.s4, vertical = space.s2),
            )
        }

        if (!showAdd && !selectionOnly) {
            StaffDirectoryList(vm, print, onOpenStaff, onOpenWeek, Modifier.weight(1f))
            return@Column
        }
        Column(
            modifier = Modifier
                .weight(1f)
                .verticalScroll(rememberScrollState()),
            verticalArrangement = Arrangement.spacedBy(space.s2),
        ) {
            if (showAdd) {
                NoPull()
                AddStaffForm(
                    vm = vm,
                    onCreated = {
                        showAdd = false
                        onOpenStaff(it)
                    },
                )
            }

            if (!showAdd) {
                MbSearchField(
                    query = searchText,
                    onQueryChange = { searchText = it },
                    label = stringResource(R.string.staff_search_label),
                    loading = vm.loading,
                    modifier = Modifier.padding(horizontal = space.s4),
                )

                if (searchText != vm.query || vm.loading) {
                    // The visible results must belong to the current query.
                } else if (vm.directory.isEmpty()) {
                    MbEmptyState(text = title)
                } else {
                    vm.directory.forEach { member ->
                        val kindLabel = stringResource(staffKindRes(member.kind))
                        MbListRow(
                            primary = member.name,
                            secondary = listOfNotNull(kindLabel, member.title).joinToString(" · "),
                            leading = { MbAvatar(name = member.name) },
                            trailing = if (member.endsOn != null) {
                                { MbStatusChip(MbStatusKind.Neutral, stringResource(R.string.staff_leaving_chip)) }
                            } else null,
                            onClick = { onOpenStaff(member.id) },
                        )
                    }
                }
            }
        }
    }
}

@Composable
private fun AddStaffForm(vm: StaffViewModel, onCreated: (String) -> Unit) {
    val photo = androidx.compose.runtime.remember { ProfilePhotoDraft() }
    val space = LocalMbSpacing.current
    val scope = rememberCoroutineScope()
    var nameAr by rememberScreenDraft("staff-add-name") { mutableStateOf("") }
    var kind by rememberSaveable { mutableStateOf("regular") }
    var title by rememberScreenDraft("staff-add-title") { mutableStateOf("") }
    var startsOn by rememberSaveable { mutableStateOf("") }
    var endsOn by rememberSaveable { mutableStateOf("") }
    val teaching = vm.directoryFilter == StaffDirectory.Teachers
    val submissionId = rememberSaveable { java.util.UUID.randomUUID().toString() }
    var personId by rememberSaveable { mutableStateOf<String?>(null) }
    var email by rememberSaveable { mutableStateOf("") }
    var invite by rememberSaveable { mutableStateOf(true) }
    var role by rememberSaveable { mutableStateOf("") }
    var matches by remember { mutableStateOf(emptyList<StaffPersonCandidate>()) }
    var created by remember { mutableStateOf<com.manbitna.app.api.StaffDetail?>(null) }
    val canShowInvitation = vm.canInvite && (personId != null || email.isNotBlank())
    val inviting = canShowInvitation && invite

    LaunchedEffect(nameAr, personId) {
        matches = emptyList()
        if (personId == null && nameAr.trim().length >= 2 && created == null) {
            delay(300)
            matches = try {
                vm.findPeople(nameAr.trim())
            } catch (cancelled: CancellationException) {
                throw cancelled
            } catch (_: Exception) {
                emptyList()
            }
        }
    }
    val errors = vm.problem?.errors.orEmpty()

    Column(
        modifier = Modifier.padding(horizontal = space.s4, vertical = space.s2),
        verticalArrangement = Arrangement.spacedBy(space.s2),
    ) {
        created?.let { record ->
            val notice = when (record.invitationStatus) {
                "submitted" -> R.string.staff_invite_submitted
                "held" -> R.string.staff_invite_held
                "replayed" -> R.string.staff_invite_replayed
                else -> R.string.staff_invite_unconfirmed
            }
            MbBanner(kind = MbBannerKind.Info, text = stringResource(notice))
            MbButton(text = stringResource(R.string.action_continue), onClick = { onCreated(record.id) })
            return@Column
        }
        MbTextField(
            nameAr, {
                if (personId != null) invite = true
                nameAr = it
                personId = null
            },
            label = stringResource(R.string.field_name_ar),
            error = errors["person_id"] ?: errors["name_ar"],
        )
        matches.forEach { person ->
            MbListRow(primary = person.name, onClick = {
                personId = person.id
                nameAr = person.name
                invite = false
            })
        }
        if (personId == null) {
            MbTextField(email, { email = it }, label = stringResource(R.string.field_email), kind = MbFieldKind.Ltr, error = errors["email"])
        }
        if (canShowInvitation) {
            MbCheckbox(
                checked = invite, onCheckedChange = { invite = it },
                label = stringResource(if (teaching) R.string.creation_invite_teacher else R.string.creation_invite_staff),
            )
        }
        if (inviting && !teaching) {
            MbSelect(
                options = listOf(
                    MbOption("administrator", stringResource(R.string.role_administrator)),
                    MbOption("finance_officer", stringResource(R.string.role_finance_officer)),
                    MbOption("director", stringResource(R.string.role_director)),
                ),
                selectedId = role, onSelect = { role = it },
                label = stringResource(R.string.staff_access_role), error = errors["access_role"],
            )
        }
        MbProfilePhotoPicker(photo)
        MbSegmented(
            options = listOf(
                MbOption("regular", stringResource(R.string.staff_kind_regular)),
                MbOption("occasional", stringResource(R.string.staff_kind_occasional)),
                MbOption("external", stringResource(R.string.staff_kind_external)),
            ),
            selectedId = kind,
            onSelect = { kind = it },
        )
        MbTextField(title, { title = it }, label = stringResource(R.string.staff_title_label))
        MbTextField(startsOn, { startsOn = it }, label = stringResource(R.string.staff_starts_label), kind = MbFieldKind.Ltr, error = errors["starts_on"])
        MbTextField(endsOn, { endsOn = it }, label = stringResource(R.string.staff_ends_label), kind = MbFieldKind.Ltr, error = errors["ends_on"])
        MbButton(
            text = stringResource(R.string.action_save),
            onClick = {
                scope.launch {
                    val record = vm.createStaff(
                        nameAr, kind, title.ifBlank { null }, startsOn, endsOn.ifBlank { null }, photo.jpeg,
                        StaffCreationOptions(submissionId, personId, email.ifBlank { null }, inviting, role.ifBlank { null }),
                    )
                    if (record != null) {
                        if (record.invitationStatus == null) onCreated(record.id) else created = record
                    }
                }
            },
            loading = vm.loading,
            enabled = !photo.loading && (!inviting || teaching || role.isNotBlank()),
        )
    }
}

/** US2 Staff detail screen: phone block ONLY when returned by API; weekly availability editor; end stint dialog. */
@Composable
fun StaffDetailScreen(
    vm: StaffViewModel,
    staffId: String? = null,
    selfView: Boolean = false,
    onBack: (() -> Unit)? = null,
    modifier: Modifier = Modifier,
    today: LocalDate = LocalDate.now(),
    onOpenWeek: (() -> Unit)? = null,
) {
    val colors = LocalMbColors.current
    val space = LocalMbSpacing.current
    val scope = rememberCoroutineScope()
    var endDialogOpen by rememberSaveable { mutableStateOf(false) }
    var endDate by rememberSaveable { mutableStateOf<String?>(null) }
    var endReason by rememberScreenDraft("staff-end-reason") { mutableStateOf("") }
    var newDay by rememberSaveable { mutableStateOf("7") }
    var newStart by rememberSaveable { mutableStateOf("08:00") }
    var newEnd by rememberSaveable { mutableStateOf("12:00") }
    val parsedEndDate = endDate?.let(LocalDate::parse)

    LoadEffect("staff-detail", vm, staffId, selfView) {
        val ok = if (selfView) vm.loadMyRecord() else if (staffId != null) vm.loadDetail(staffId) else true
        if (!ok) markFailed()
    }

    val detail = vm.detail
    // Availability being edited is unsent input: a pull would replace it with the school's (028 FR-037).
    if (detail != null && vm.draftAvailability != detail.availability) NoPull()

    Column(modifier = modifier.fillMaxSize().background(colors.bg)) {
        MbTopBar(
            title = if (selfView) stringResource(R.string.staff_me_title) else (detail?.name ?: stringResource(R.string.staff_title)),
            onBack = onBack,
            backLabel = stringResource(R.string.action_back),
            actions = if (!selfView && detail != null) {
                {
                    MbButton(
                        text = stringResource(R.string.staff_end),
                        onClick = { endDialogOpen = true },
                        variant = MbButtonVariant.Danger,
                    )
                }
            } else null,
        )

        vm.problem?.let { p ->
            MbBanner(
                kind = MbBannerKind.Error,
                text = p.title,
                onClose = vm::clearProblem,
                closeLabel = stringResource(R.string.action_close),
                modifier = Modifier.padding(horizontal = space.s4, vertical = space.s2),
            )
        }

        if (detail != null) {
            Column(
                modifier = Modifier
                    .weight(1f)
                    .verticalScroll(rememberScrollState())
                    .padding(bottom = space.s6),
                verticalArrangement = Arrangement.spacedBy(space.s3),
            ) {
                MbProfilePortrait(detail.name, detail.photo, Modifier.padding(horizontal = space.s4))
                if (!selfView) {
                    Column(Modifier.padding(horizontal = space.s4)) {
                        androidx.compose.runtime.key(detail.id) {
                            MbProfilePhotoEditor(detail.photo != null) { photo -> vm.updatePhoto(detail.id, photo) }
                        }
                    }
                }
                onOpenWeek?.let {
                    MbButton(stringResource(R.string.subject_timetable_action), it, variant = MbButtonVariant.Secondary, modifier = Modifier.padding(horizontal = space.s4))
                }
                val dates = if (detail.endsOn == null) {
                    stringResource(R.string.staff_dates_open, detail.startsOn)
                } else {
                    stringResource(R.string.staff_dates_range, detail.startsOn, detail.endsOn)
                }
                MbDetails(
                    rows = buildList {
                        add(MbDetailRow(stringResource(R.string.staff_detail_kind), stringResource(staffKindRes(detail.kind))))
                        detail.title?.let { add(MbDetailRow(stringResource(R.string.staff_detail_title), it)) }
                        add(MbDetailRow(stringResource(R.string.staff_detail_dates), dates))
                    },
                    modifier = Modifier.padding(horizontal = space.s4),
                )

                // Phone block rendered ONLY when the API returned `contact` (FR-005).
                detail.contact?.let { contact ->
                    MbSectionHeader(text = stringResource(R.string.staff_contact))
                    MbDetails(
                        rows = listOf(
                            MbDetailRow(
                                label = stringResource(R.string.staff_contact_field),
                                value = contact.phoneDisplay,
                                ltrValue = true,
                            ),
                        ),
                        modifier = Modifier.padding(horizontal = space.s4),
                    )
                }

                MbSectionHeader(text = stringResource(R.string.staff_availability))
                if (vm.draftAvailability.isEmpty()) {
                    MbListRow(primary = stringResource(R.string.staff_availability_none), showDivider = false)
                } else {
                    vm.draftAvailability.forEachIndexed { idx, w ->
                        MbListRow(
                            primary = stringResource(weekdayStringRes(w.weekday)),
                            trailing = {
                                Row(horizontalArrangement = Arrangement.spacedBy(space.s2)) {
                                    BidiTimeText("${w.startTime}–${w.endTime}")
                                    if (!selfView) {
                                        MbButton(
                                            text = stringResource(R.string.action_close),
                                            onClick = { vm.removeAvailabilityWindow(idx) },
                                            variant = MbButtonVariant.Quiet,
                                        )
                                    }
                                }
                            },
                        )
                    }
                }

                if (!selfView) {
                    Column(
                        modifier = Modifier.padding(horizontal = space.s4),
                        verticalArrangement = Arrangement.spacedBy(space.s2),
                    ) {
                        MbSelect(
                            options = listOf(7, 1, 2, 3, 4, 5, 6).map { MbOption(it.toString(), stringResource(weekdayStringRes(it))) },
                            selectedId = newDay,
                            onSelect = { newDay = it },
                            label = stringResource(R.string.staff_availability_day),
                        )
                        Row(
                            modifier = Modifier.fillMaxWidth(),
                            horizontalArrangement = Arrangement.spacedBy(space.s2),
                        ) {
                            MbTextField(
                                value = newStart,
                                onValueChange = { newStart = it },
                                label = stringResource(R.string.staff_availability_from),
                                kind = MbFieldKind.Time,
                                modifier = Modifier.weight(1f),
                            )
                            MbTextField(
                                value = newEnd,
                                onValueChange = { newEnd = it },
                                label = stringResource(R.string.staff_availability_to),
                                kind = MbFieldKind.Time,
                                modifier = Modifier.weight(1f),
                            )
                        }
                        Row(horizontalArrangement = Arrangement.spacedBy(space.s2)) {
                            MbButton(
                                text = stringResource(R.string.action_add),
                                onClick = {
                                    val dayInt = newDay.toIntOrNull() ?: 7
                                    vm.addAvailabilityWindow(AvailabilityWindow(dayInt, newStart, newEnd))
                                },
                                variant = MbButtonVariant.Secondary,
                            )
                            MbButton(
                                text = stringResource(R.string.staff_availability_save),
                                onClick = { scope.launch { vm.saveAvailability() } },
                                loading = vm.loading,
                            )
                        }
                    }
                }
            }
        }
    }

    if (endDialogOpen && detail != null && !selfView) {
        MbBottomSheet(
            title = stringResource(R.string.staff_end_title),
            onDismiss = { endDialogOpen = false },
        ) {
            Column(
                Modifier.verticalScroll(rememberScrollState()).padding(space.s4),
                verticalArrangement = Arrangement.spacedBy(space.s3),
            ) {
                MbListRow(primary = detail.name, secondary = stringResource(R.string.staff_end_body))
                MbDatePicker(
                    label = stringResource(R.string.staff_end_date),
                    value = parsedEndDate,
                    onChange = { endDate = it.toString() },
                    today = today,
                )
                MbTextArea(
                    value = endReason,
                    onValueChange = { endReason = it },
                    label = stringResource(R.string.field_reason_required),
                )
                vm.problem?.let { MbBanner(kind = MbBannerKind.Error, text = it.title.ifBlank { stringResource(R.string.server_error_title) }) }
                MbButton(
                    text = stringResource(R.string.staff_end),
                    variant = MbButtonVariant.Danger,
                    enabled = parsedEndDate != null && endReason.trim().length >= 3,
                    loading = vm.loading,
                    onClick = {
                        val selectedEnd = parsedEndDate ?: return@MbButton
                        scope.launch {
                            if (vm.endStint(selectedEnd.toString(), endReason.trim())) {
                                endDialogOpen = false
                                endReason = ""
                                endDate = null
                            }
                        }
                    },
                )
            }
        }
    }
}

internal fun staffKindRes(kind: String): Int = when (kind) {
    "occasional" -> R.string.staff_kind_occasional
    "external" -> R.string.staff_kind_external
    else -> R.string.staff_kind_regular
}
