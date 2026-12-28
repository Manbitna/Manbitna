package com.manbitna.app.students

import android.widget.Toast
import androidx.compose.foundation.background
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberCoroutineScope
import androidx.compose.runtime.setValue
import androidx.compose.ui.Modifier
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.res.stringResource
import com.manbitna.api.students.ApiResult
import com.manbitna.api.students.Attention
import com.manbitna.api.students.GuardianLinkView
import com.manbitna.api.students.StudentStatus
import com.manbitna.api.students.StudentSummary
import com.manbitna.api.students.StudentsApi
import com.manbitna.app.R
import com.manbitna.app.home.DataListView
import com.manbitna.app.home.printBody
import com.manbitna.app.home.studentRequest
import com.manbitna.app.ui.components.MbDataAction
import com.manbitna.app.ui.components.MbDataChip
import com.manbitna.app.ui.components.MbDataFilter
import com.manbitna.app.ui.components.MbDataRow
import com.manbitna.app.ui.components.MbColumn
import com.manbitna.app.ui.components.MbColumnKind
import com.manbitna.app.ui.components.MbIconButton
import com.manbitna.app.ui.components.MbOption
import com.manbitna.app.ui.components.MbStatusKind
import com.manbitna.app.ui.components.MbTopBar
import com.manbitna.app.ui.components.MbViewTab
import com.manbitna.app.ui.components.mbLtr
import com.manbitna.app.ui.failureText
import com.manbitna.app.ui.theme.LocalMbColors
import kotlinx.coroutines.launch

/** The most cards one selection prints on a phone: one batch of the server. */
private const val CARD_BATCH = 30

/** Student directory screen (002 T065; US2, FR-009, FR-010), on the one data view (046). */
@Composable
fun StudentDirectoryScreen(
    list: StudentDirectoryList,
    api: StudentsApi,
    membershipId: String,
    isOffice: Boolean,
    hasContactVisibility: Boolean,
    print: suspend (path: String, body: org.json.JSONObject) -> ByteArray,
    onOpenStudent: (String) -> Unit,
    onEnrolStudent: () -> Unit,
    onOpenImport: () -> Unit,
    onOpenDuplicates: () -> Unit,
    onRequestPresence: ((String) -> Unit)? = null,
    onEditStudent: ((String) -> Unit)? = null,
    onBack: (() -> Unit)? = null,
    modifier: Modifier = Modifier,
) {
    val scope = rememberCoroutineScope()
    val context = LocalContext.current
    val data = list.data
    var calling by remember { mutableStateOf<Pair<StudentSummary, GuardianLinkView>?>(null) }
    val noPhone = stringResource(R.string.attention_no_phone)

    fun call(item: StudentSummary) {
        scope.launch {
            val links = studentRequest { api.listStudentGuardians(membershipId, item.studentId) }
            val guardian = (links as? ApiResult.Ok)?.value?.firstOrNull { it.contact?.phoneE164 != null }
            if (guardian != null) calling = item to guardian
            else Toast.makeText(context, (links as? ApiResult.Err)?.problem?.title ?: noPhone, Toast.LENGTH_LONG).show()
        }
    }

    val mark = com.manbitna.app.home.rememberInsuranceMark("students") { data.load() }
    val insuredLabel = com.manbitna.app.home.insuranceLabel(true)
    val uninsuredLabel = com.manbitna.app.home.insuranceLabel(false)
    val markLabel = stringResource(R.string.insurance_mark)
    val unmarkLabel = stringResource(R.string.insurance_unmark)
    val callLabel = stringResource(R.string.students_action_call)
    val presenceLabel = stringResource(R.string.students_action_presence)
    val editLabel = stringResource(R.string.action_edit)
    val rows = data.page.items.map { item ->
        val via = item.viaGuardian?.takeIf { item.matchedVia == "guardian_name" || item.matchedVia == "guardian_phone" }
        val guardian = (via ?: item.primaryGuardian)?.let { g ->
            val template = when {
                via == null -> R.string.students_row_guardian
                item.matchedVia == "guardian_name" -> R.string.students_via_name
                else -> R.string.students_via_phone
            }
            stringResource(template, g.relationship?.let { stringResource(StudentLabels.relationship(it)) }.orEmpty(), g.name).trim()
        }
        val missing = item.attention.map { stringResource(StudentLabels.attention(it)) }.takeIf { data.state.view == "attention" }.orEmpty()
        MbDataRow(
            id = item.studentId,
            title = item.displayName,
            second = (missing + item.groups + listOfNotNull(guardian)).ifEmpty { listOf(mbLtr(item.schoolNumber)) }.joinToString(" · "),
            details = mapOf(
                "group" to item.groups.joinToString("، "),
                "guardian" to guardian.orEmpty(),
                "number" to mbLtr(item.schoolNumber),
                "insurance" to item.insured?.let { if (it) insuredLabel else uninsuredLabel }.orEmpty(),
            ),
            chip = if (data.state.view == "attention") null else MbDataChip(
                if (item.status == StudentStatus.Enrolled) MbStatusKind.Present else MbStatusKind.Neutral,
                stringResource(StudentLabels.status(item.status)),
            ),
            menu = listOfNotNull(
                if (hasContactVisibility) MbDataAction(callLabel, R.drawable.ic_phone) { call(item) } else null,
                onRequestPresence?.let { ask -> MbDataAction(presenceLabel, R.drawable.ic_bell) { ask(item.studentId) } },
                onEditStudent?.let { edit -> MbDataAction(editLabel, R.drawable.ic_pencil) { edit(item.studentId) } },
                item.insured?.let { insured ->
                    MbDataAction(if (insured) unmarkLabel else markLabel, if (insured) R.drawable.ic_circle_minus else R.drawable.ic_shield_check) {
                        mark(com.manbitna.app.home.oneForInsurance(item.studentId), !insured)
                    }
                },
            ),
        )
    }
    // Follow-up always shows what is missing, so there is nothing to choose there (FR-009).
    val fields = if (data.state.view == "attention") emptyList() else listOfNotNull(
        MbColumn("name", stringResource(R.string.ui_col_name), MbColumnKind.Fixed),
        MbColumn("group", stringResource(R.string.students_col_group)),
        MbColumn("guardian", stringResource(R.string.students_col_guardian)),
        MbColumn("number", stringResource(R.string.ui_col_id), MbColumnKind.Additional),
        if (isOffice) MbColumn("insurance", stringResource(R.string.insurance_col), MbColumnKind.Additional) else null,
        MbColumn("status", stringResource(R.string.ui_col_status), MbColumnKind.Fixed),
    )
    val views = data.page.views.map { (key, count) ->
        val label = when (key) {
            "attention" -> R.string.students_stat_attention
            "applicant" -> R.string.students_stat_applicants
            "archived" -> R.string.students_view_archived
            else -> R.string.students_stat_enrolled
        }
        MbViewTab(key, stringResource(label), count)
    }
    val filters = buildList {
        if (list.groups.isNotEmpty()) {
            add(MbDataFilter("group", stringResource(R.string.students_col_group), list.groups.map { MbOption(it.first, it.second) }))
        }
        if (isOffice) {
            add(com.manbitna.app.home.insuranceFilter())
            add(
                MbDataFilter(
                    "guardian", stringResource(R.string.students_col_guardian),
                    listOf(
                        MbOption("none", stringResource(R.string.students_filter_guardian_none)),
                        MbOption("unverified", stringResource(R.string.students_filter_guardian_unverified)),
                    ),
                ),
            )
            add(
                MbDataFilter(
                    "attention", stringResource(R.string.students_filter_attention_label),
                    Attention.entries.map { MbOption(it.wire, stringResource(StudentLabels.attention(it))) },
                ),
            )
        }
    }
    val cards = stringResource(R.string.attendance_cards_print)
    val printLabel = stringResource(R.string.directory_print_action)
    var cardsFailure by remember { mutableStateOf<Throwable?>(null) }
    cardsFailure?.let { error ->
        val text = failureText(error)
        androidx.compose.runtime.LaunchedEffect(error) {
            Toast.makeText(context, text, Toast.LENGTH_LONG).show()
            cardsFailure = null
        }
    }
    val selected = data.state.selectedCount(data.page.total)
    // Always in the bar: a button that came with the first tick would push the rows down under the next tap.
    val bulk = if (isOffice) {
        val body = data.state.printBody()
        com.manbitna.app.home.insuranceBulk(mark) { data.state.printBody() } + listOf(
            MbDataAction(cards, R.drawable.ic_id_card, enabled = selected <= CARD_BATCH) {
                scope.launch {
                    try {
                        com.manbitna.app.home.printPdf(context, printLabel, print("students/print-cards", body))
                    } catch (cancelled: kotlinx.coroutines.CancellationException) {
                        throw cancelled
                    } catch (error: Exception) {
                        cardsFailure = error
                    }
                }
            },
        )
    } else {
        emptyList()
    }

    Column(modifier = modifier.fillMaxSize().background(LocalMbColors.current.bg)) {
        MbTopBar(
            title = stringResource(R.string.students_directory_title),
            onBack = onBack,
            backLabel = stringResource(R.string.action_back),
            actions = if (isOffice) {
                {
                    MbIconButton(R.drawable.ic_plus, stringResource(R.string.students_new_title), onClick = onEnrolStudent)
                    MbIconButton(R.drawable.ic_upload, stringResource(R.string.import_action), onClick = onOpenImport)
                    MbIconButton(R.drawable.ic_list, stringResource(R.string.duplicates_title), onClick = onOpenDuplicates)
                }
            } else {
                null
            },
        )
        DataListView(
            name = "students",
            list = data,
            rows = rows,
            fields = fields,
            printTitle = stringResource(R.string.students_directory_title),
            emptyText = stringResource(
                when {
                    data.state.view != null -> R.string.students_empty_filter
                    isOffice -> R.string.students_empty_office
                    else -> R.string.students_empty_teacher
                },
            ),
            print = { print("students/print", it) },
            modifier = Modifier.weight(1f),
            views = views,
            searchLabel = stringResource(
                if (hasContactVisibility) R.string.students_directory_search_label_contact
                else R.string.students_directory_search_label,
            ),
            filters = filters,
            onOpen = { onOpenStudent(it.id) },
            bulk = bulk,
        )
    }
    calling?.let { (item, guardian) ->
        CallSheet(guardian = guardian, studentSex = null, onDismiss = { calling = null })
    }
}
