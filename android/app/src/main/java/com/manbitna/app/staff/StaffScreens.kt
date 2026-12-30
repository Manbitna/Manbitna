package com.manbitna.app.staff

import androidx.compose.ui.unit.dp
import com.manbitna.app.ui.components.BidiTimeText
import com.manbitna.app.ui.components.mbCard
import androidx.compose.ui.text.style.TextAlign
import androidx.compose.ui.semantics.semantics
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.fillMaxHeight
import androidx.compose.foundation.layout.IntrinsicSize
import androidx.compose.foundation.layout.Box
import com.manbitna.app.home.NoPull
import com.manbitna.app.home.LoadEffect
import com.manbitna.app.ui.components.MbIconButton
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
import com.manbitna.app.ui.components.MbAvatar
import com.manbitna.app.ui.components.MbBanner
import com.manbitna.app.ui.components.MbBannerKind
import com.manbitna.app.ui.components.MbBottomSheet
import com.manbitna.app.ui.components.MbButton
import com.manbitna.app.ui.components.MbButtonVariant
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
import com.manbitna.app.ui.components.MbRecordPage
import com.manbitna.app.ui.components.MbBandButton
import com.manbitna.app.ui.components.MbBandMeta
import com.manbitna.app.ui.components.MbRecordName
import com.manbitna.app.ui.LocalMbDigits
import com.manbitna.app.ui.theme.LocalMbType
import androidx.compose.foundation.text.BasicText
import androidx.compose.ui.Alignment
import com.manbitna.app.api.StaffDetail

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
        // The teacher picker is a step of a page the shell already titles: one bar, one way back.
        if (!selectionOnly) MbTopBar(
            title = if (showAdd) addTitle else title,
            onBack = if (showAdd) closeAdd else onBack,
            backLabel = stringResource(R.string.action_back),
            actions = if (!showAdd && vm.canCreate) ({
                MbIconButton(R.drawable.ic_plus, addTitle, { showAdd = true })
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
                .verticalScroll(rememberScrollState())
                // Without its own bar the picker's search would sit against the shell's.
                .padding(top = if (selectionOnly) space.s3 else 0.dp),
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

/**
 * A teacher's record (048): the header band with the facts, timetable and edit on it, then the week of free
 * times. The phone shows only when the API returned it.
 */
@Composable
fun StaffDetailScreen(
    vm: StaffViewModel,
    staffId: String? = null,
    selfView: Boolean = false,
    onBack: (() -> Unit)? = null,
    modifier: Modifier = Modifier,
    today: LocalDate = LocalDate.now(),
    onOpenWeek: (() -> Unit)? = null,
    /** 059: how a teacher works, for the office. */
    paper: com.manbitna.app.api.PaperApi? = null,
) {
    val colors = LocalMbColors.current
    val space = LocalMbSpacing.current
    val scope = rememberCoroutineScope()
    var onPaper by remember(staffId) { mutableStateOf<Boolean?>(null) }
    LaunchedEffect(paper, staffId) {
        onPaper = runCatching { paper?.list()?.teachers?.firstOrNull { it.staffId == staffId }?.onPaper }.getOrNull()
    }
    var editOpen by rememberSaveable { mutableStateOf(false) }
    var endDialogOpen by rememberSaveable { mutableStateOf(false) }
    var endDate by rememberSaveable { mutableStateOf<String?>(null) }
    var endReason by rememberScreenDraft("staff-end-reason") { mutableStateOf("") }
    val parsedEndDate = endDate?.let(LocalDate::parse)

    val mark = com.manbitna.app.home.rememberInsuranceMark("staff") { staffId?.let { vm.loadDetail(it) } }

    LoadEffect("staff-detail", vm, staffId, selfView) {
        val ok = if (selfView) vm.loadMyRecord() else if (staffId != null) vm.loadDetail(staffId) else true
        if (!ok) markFailed()
    }

    val inviter = com.manbitna.app.ui.LocalInviter.current
    LaunchedEffect(inviter?.revision) { if ((inviter?.revision ?: 0) > 0) staffId?.let { vm.loadDetail(it) } }
    val detail = vm.detail
    val unsaved = detail != null && mergeBlocks(weekBlocks(vm.draftAvailability)) != mergeBlocks(weekBlocks(detail.availability))
    // An unsaved week is unsent input: a pull would replace it with the school's (028 FR-037).
    if (unsaved) NoPull()

    val title = detail?.name ?: stringResource(if (selfView) R.string.staff_me_title else R.string.staff_title)
    val weekLabel = stringResource(R.string.subject_timetable_action)
    val editLabel = stringResource(R.string.staff_change)
    val write = com.manbitna.app.conversations.rememberWrite(listOfNotNull(detail?.id?.takeIf { !selfView }), "staff")
    MbRecordPage(
        title = title,
        onBack = onBack,
        modifier = modifier,
        actions = {
            onOpenWeek?.let { MbBandButton(R.drawable.ic_calendar, weekLabel, it) }
            if (!selfView && detail != null) MbBandButton(R.drawable.ic_pencil, editLabel, { editOpen = true })
        },
        portrait = detail?.let { person ->
            {
                if (selfView) {
                    MbProfilePortrait(person.name, person.photo)
                } else {
                    androidx.compose.runtime.key(person.id) {
                        MbProfilePhotoEditor(person.name, person.photo) { photo -> vm.updatePhoto(person.id, photo) }
                    }
                }
            }
        },
        header = {
            Column(Modifier.fillMaxWidth().padding(top = space.s2), horizontalAlignment = Alignment.CenterHorizontally, verticalArrangement = Arrangement.spacedBy(space.s1)) {
                MbRecordName(title)
                if (detail != null) {
                    detail.title?.let { MbBandMeta(it) }
                }
            }
        },
    ) {
        vm.problem?.takeIf { !editOpen && !endDialogOpen }?.let { p ->
            MbBanner(
                kind = MbBannerKind.Error,
                text = p.title,
                onClose = vm::clearProblem,
                closeLabel = stringResource(R.string.action_close),
                modifier = Modifier.padding(horizontal = space.s4, vertical = space.s2),
            )
        }
        if (detail != null) {
            Column(Modifier.padding(start = space.s4, top = space.s4, end = space.s4, bottom = space.s6), verticalArrangement = Arrangement.spacedBy(space.s3)) {
                // Type and phone side by side in one card and, once the work has ended, its dates under them (048 FR-002).
                val kind = stringResource(staffKindRes(detail.kind))
                val kindLabel = stringResource(R.string.staff_detail_kind)
                val phoneLabel = stringResource(R.string.staff_contact_field)
                val datesLabel = stringResource(R.string.staff_detail_dates)
                val dates = detail.endsOn?.let { stringResource(R.string.staff_dates_range, detail.startsOn, it) }
                val digits = LocalMbDigits.current
                Column(Modifier.fillMaxWidth().mbCard()) {
                    Row(Modifier.fillMaxWidth().height(IntrinsicSize.Min)) {
                        StaffFact(kindLabel, kind, Modifier.weight(1f))
                        // Present ONLY when the API returned `contact` (003 FR-005).
                        detail.contact?.let {
                            Box(Modifier.width(space.hair).fillMaxHeight().background(colors.line))
                            StaffFact(phoneLabel, digits.format(it.phoneDisplay), Modifier.weight(1f), number = true)
                        }
                    }
                    dates?.let {
                        Box(Modifier.fillMaxWidth().height(space.hair).background(colors.line))
                        StaffFact(datesLabel, it, Modifier.fillMaxWidth())
                    }
                }
                write[detail.id]?.let { com.manbitna.app.conversations.WriteButton(it, Modifier.fillMaxWidth()) }
                if (!selfView && detail.endedReason == null) {
                    com.manbitna.app.ui.InviteRecordAction(detail.personId, detail.name, detail.invite, null, Modifier.fillMaxWidth())
                }
                detail.insured?.takeIf { !selfView }?.let { insured ->
                    com.manbitna.app.home.InsuranceRow(insured, { mark(com.manbitna.app.home.oneForInsurance(detail.id), it) })
                }
                onPaper?.let { on ->
                    com.manbitna.app.ui.components.MbSwitch(
                        on,
                        { next ->
                            scope.launch {
                                runCatching { paper!!.setWork(detail.id, next) }.onSuccess { onPaper = next }
                            }
                        },
                        stringResource(R.string.paper_on_paper),
                    )
                }
                MbSectionHeader(text = stringResource(R.string.staff_availability))
                MbWeekAvailability(vm.draftAvailability, editable = !selfView, onChange = vm::setAvailability)
                if (unsaved) {
                    BasicText(stringResource(R.string.staff_availability_unsaved), style = LocalMbType.current.small.copy(color = colors.fg2))
                    Row(horizontalArrangement = Arrangement.spacedBy(space.s2)) {
                        MbButton(stringResource(R.string.staff_availability_discard), vm::discardAvailability, variant = MbButtonVariant.Secondary)
                        MbButton(stringResource(R.string.staff_availability_save), { scope.launch { vm.saveAvailability() } }, Modifier.weight(1f), loading = vm.loading)
                    }
                }
            }
        }
    }

    if (editOpen && detail != null && !selfView) {
        StaffEditSheet(
            vm = vm,
            detail = detail,
            today = today,
            onDismiss = { editOpen = false; vm.clearProblem() },
            onEnd = { editOpen = false; endDialogOpen = true },
        )
    }

    if (endDialogOpen && detail != null && !selfView) {
        MbBottomSheet(
            title = stringResource(R.string.staff_end_title),
            onDismiss = { endDialogOpen = false },
        ) {
            Column(
                Modifier.padding(space.s4),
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

/** One fact of the record's card: its label over its value, centred. */
@Composable
private fun StaffFact(label: String, value: String, modifier: Modifier, number: Boolean = false) {
    val colors = LocalMbColors.current
    val space = LocalMbSpacing.current
    val type = LocalMbType.current
    Column(
        modifier.semantics(mergeDescendants = true) {}.padding(space.s3),
        horizontalAlignment = Alignment.CenterHorizontally,
        verticalArrangement = Arrangement.spacedBy(space.s1),
    ) {
        BasicText(label, style = type.small.copy(color = colors.fg2, textAlign = TextAlign.Center))
        if (number) BidiTimeText(value, color = colors.fg)
        else BasicText(value, style = type.bodyStrong.copy(color = colors.fg, textAlign = TextAlign.Center))
    }
}

/** Type, title, start date while ahead, phone with its reason, and the way to end the work (048 FR-006–FR-008). */
@Composable
private fun StaffEditSheet(vm: StaffViewModel, detail: StaffDetail, today: LocalDate, onDismiss: () -> Unit, onEnd: () -> Unit) {
    val space = LocalMbSpacing.current
    val scope = rememberCoroutineScope()
    val number = detail.contact?.phoneDisplay.orEmpty()
    var kind by rememberSaveable { mutableStateOf(detail.kind) }
    var title by rememberSaveable { mutableStateOf(detail.title.orEmpty()) }
    var startsOn by rememberSaveable { mutableStateOf(detail.startsOn) }
    var phone by rememberSaveable { mutableStateOf(number) }
    var reason by rememberSaveable { mutableStateOf("") }
    val replaced = detail.contact != null && phone.trim() != number && phone.isNotBlank()
    val ahead = LocalDate.parse(detail.startsOn).isAfter(today)
    MbBottomSheet(title = stringResource(R.string.staff_change), onDismiss = onDismiss) {
        Column(
            Modifier.padding(space.s4),
            verticalArrangement = Arrangement.spacedBy(space.s3),
        ) {
            MbSegmented(
                options = listOf("regular", "occasional", "external").map { MbOption(it, stringResource(staffKindRes(it))) },
                selectedId = kind,
                onSelect = { kind = it },
            )
            MbTextField(value = title, onValueChange = { title = it }, label = stringResource(R.string.staff_detail_title))
            if (detail.contact != null) {
                MbTextField(value = phone, onValueChange = { phone = it }, label = stringResource(R.string.staff_contact_field), kind = MbFieldKind.Ltr, help = stringResource(R.string.staff_contact_help))
                if (replaced && number.isNotEmpty()) {
                    MbTextField(value = reason, onValueChange = { reason = it }, label = stringResource(R.string.staff_contact_reason))
                }
            }
            if (ahead) {
                MbDatePicker(label = stringResource(R.string.staff_starts_label), value = LocalDate.parse(startsOn), onChange = { startsOn = it.toString() }, today = today)
            } else {
                MbListRow(primary = stringResource(R.string.staff_starts_label), secondary = detail.startsOn, icon = R.drawable.ic_lock, showDivider = false)
            }
            vm.problem?.let { MbBanner(kind = MbBannerKind.Error, text = it.title.ifBlank { stringResource(R.string.server_error_title) }) }
            MbButton(
                text = stringResource(R.string.action_save),
                loading = vm.loading,
                // A number is replaced, never cleared.
                enabled = (number.isEmpty() || phone.isNotBlank()) && (!replaced || number.isEmpty() || reason.trim().length >= 3),
                onClick = {
                    scope.launch {
                        val saved = vm.updateRecord(kind, title.trim(), startsOn.takeIf { it != detail.startsOn }, phone.trim().takeIf { replaced }, reason.trim())
                        if (saved) onDismiss()
                    }
                },
            )
            MbButton(stringResource(R.string.staff_end), onEnd, variant = MbButtonVariant.Danger)
        }
    }
}

internal fun staffKindRes(kind: String): Int = when (kind) {
    "occasional" -> R.string.staff_kind_occasional
    "external" -> R.string.staff_kind_external
    else -> R.string.staff_kind_regular
}
