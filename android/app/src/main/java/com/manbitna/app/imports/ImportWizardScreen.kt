package com.manbitna.app.imports

import com.manbitna.app.ui.components.MbFieldMessage
import com.manbitna.app.ui.components.MbButtonRow
import android.net.Uri
import android.provider.OpenableColumns
import androidx.activity.compose.rememberLauncherForActivityResult
import androidx.activity.result.contract.ActivityResultContracts
import androidx.compose.foundation.background
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.text.BasicText
import androidx.compose.foundation.verticalScroll
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberCoroutineScope
import androidx.compose.runtime.setValue
import androidx.compose.ui.Modifier
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.res.stringResource
import com.manbitna.api.students.ImportDateFormat
import com.manbitna.app.R
import com.manbitna.app.home.studentRequest
import com.manbitna.app.students.StudentLabels
import com.manbitna.app.ui.components.MbBanner
import com.manbitna.app.ui.components.MbBannerKind
import com.manbitna.app.ui.components.MbButton
import com.manbitna.app.ui.components.MbButtonSize
import com.manbitna.app.ui.components.MbButtonVariant
import com.manbitna.app.ui.components.MbDataFooter
import com.manbitna.app.ui.components.MbViewTab
import com.manbitna.app.ui.components.MbViewTabs
import com.manbitna.app.ui.components.MbDetailRow
import com.manbitna.app.ui.components.MbDetails
import com.manbitna.app.ui.components.MbDialog
import com.manbitna.app.ui.components.MbFilePicker
import com.manbitna.app.ui.components.MbListRow
import com.manbitna.app.ui.components.MbOption
import com.manbitna.app.ui.components.MbPickedFile
import androidx.compose.ui.unit.dp
import com.manbitna.app.ui.components.MbSectionHeader
import com.manbitna.app.ui.components.MbSelect
import com.manbitna.app.ui.components.MbStatusChip
import com.manbitna.app.ui.components.MbStatusKind
import com.manbitna.app.ui.components.MbTopBar
import com.manbitna.app.ui.theme.LocalMbColors
import com.manbitna.app.ui.theme.LocalMbSpacing
import com.manbitna.app.ui.theme.LocalMbType
import kotlinx.coroutines.launch

/**
 * Spreadsheet import wizard (002 T086; US3, FR-013..FR-015):
 * system document picker -> client-side CSV/XLSX parsing -> column mapping -> 50-row chunk upload ->
 * preview with decisions -> confirm -> chunked resumable apply.
 */
@Composable
fun ImportWizardScreen(
    viewModel: ImportWizardViewModel,
    onOpenHistory: () -> Unit,
    onBack: () -> Unit,
    modifier: Modifier = Modifier,
    /** FR-031: the list of the pupils an import created, one of them, and the guardians still to verify. */
    onOpenCreated: (batchId: String) -> Unit = {},
    onOpenStudent: (String) -> Unit = {},
    onVerifyGuardians: () -> Unit = {},
) {
    val context = LocalContext.current
    val colors = LocalMbColors.current
    val type = LocalMbType.current
    val space = LocalMbSpacing.current
    val state = viewModel.uiState
    val scope = rememberCoroutineScope()
    fun runImport(block: () -> Unit) { scope.launch { studentRequest(block) } }
    var showConfirmDialog by remember { mutableStateOf(false) }
    var showCancelDialog by remember { mutableStateOf(false) }

    val openDoc = rememberLauncherForActivityResult(ActivityResultContracts.OpenDocument()) { uri: Uri? ->
        if (uri == null) return@rememberLauncherForActivityResult
        runImport {
            val name = context.contentResolver.query(uri, arrayOf(OpenableColumns.DISPLAY_NAME), null, null, null)?.use { c ->
                if (c.moveToFirst()) c.getString(0) else null
            } ?: "roster.csv"
            val bytes = context.contentResolver.openInputStream(uri)?.use { it.readBytes() }
            if (bytes != null) viewModel.onFilePicked(name, bytes)
        }
    }

    val saveLeftOut = rememberLauncherForActivityResult(ActivityResultContracts.CreateDocument("text/csv")) { uri: Uri? ->
        if (uri == null) return@rememberLauncherForActivityResult
        runImport {
            viewModel.leftOut()?.let { csv -> context.contentResolver.openOutputStream(uri)?.use { it.write(csv.toByteArray(Charsets.UTF_8)) } }
        }
    }

    Column(modifier = modifier.fillMaxSize().background(colors.bg)) {
        MbTopBar(
            title = stringResource(R.string.import_title),
            onBack = onBack,
            backLabel = stringResource(R.string.action_back),
            actions = {
                MbButton(
                    text = stringResource(R.string.import_history_title),
                    variant = MbButtonVariant.Quiet,
                    onClick = onOpenHistory,
                )
            },
        )

        Column(
            modifier = Modifier
                .weight(1f)
                .verticalScroll(rememberScrollState())
                .padding(space.s4),
            verticalArrangement = Arrangement.spacedBy(space.s4),
        ) {
            if (!state.withPhone) {
                MbBanner(kind = MbBannerKind.Info, text = stringResource(R.string.import_phone_ignored))
            }
            if (state.errorMessage != null) {
                MbBanner(kind = MbBannerKind.Error, text = state.errorMessage)
            }

            when (state.step) {
                ImportStep.PickFile -> {
                    BasicText(text = stringResource(R.string.import_intro), style = type.body.copy(color = colors.fg))
                    MbFilePicker(
                        label = stringResource(R.string.import_file_label),
                        buttonLabel = stringResource(R.string.import_file_choose),
                        help = stringResource(R.string.import_file_help, CsvReader.MAX_ROWS.toString()),
                        onPick = {
                            openDoc.launch(
                                arrayOf(
                                    "text/csv",
                                    "text/comma-separated-values",
                                    "application/vnd.openxmlformats-officedocument.spreadsheetml.sheet",
                                    "*/*",
                                ),
                            )
                        },
                    )
                }

                ImportStep.Mapping -> {
                    val parsed = state.parsed
                    if (parsed != null) {
                        MbFilePicker(
                            label = stringResource(R.string.import_file_label),
                            buttonLabel = stringResource(R.string.import_file_choose),
                            pickedFile = MbPickedFile(state.fileName, stringResource(R.string.import_mapping_read, parsed.rows.size.toString())),
                            onPick = { openDoc.launch(arrayOf("*/*")) },
                        )
                        MbSectionHeader(text = stringResource(R.string.import_mapping_title), horizontalPadding = 0.dp)
                        MbSelect(
                            options = ImportDateFormat.entries.map { MbOption(it.wire, stringResource(StudentLabels.dateFormat(it))) },
                            selectedId = state.dateFormat.wire,
                            onSelect = { viewModel.setDateFormat(ImportDateFormat.fromWire(it)) },
                            label = stringResource(R.string.import_date_format_label),
                        )
                        val columnOptions = listOf(MbOption("", stringResource(R.string.import_mapping_none))) +
                            parsed.header.mapIndexed { idx, h -> MbOption(idx.toString(), h.ifBlank { (idx + 1).toString() }) }
                        val targets = listOf(
                            "s.name_ar" to R.string.import_field_student_name_ar,
                            "s.name_latin" to R.string.import_field_student_name_latin,
                            "s.date_of_birth" to R.string.import_field_student_date_of_birth,
                            "s.sex" to R.string.import_field_student_sex,
                            "s.school_number" to R.string.import_field_student_school_number,
                            "s.group" to R.string.import_field_student_group,
                            "g1.name_ar" to R.string.import_field_guardian_name_ar,
                            "g1.relationship" to R.string.import_field_guardian_relationship,
                            "g1.phone" to R.string.import_field_guardian_phone,
                        )
                        targets.forEach { (target, labelRes) ->
                            val currentCol = state.mapping.entries.firstOrNull { it.value == target }?.key?.toString().orEmpty()
                            MbSelect(
                                options = columnOptions,
                                selectedId = currentCol,
                                onSelect = { colStr ->
                                    val col = colStr.toIntOrNull()
                                    if (col != null) viewModel.setColumnMapping(col, target)
                                    else state.mapping.entries.firstOrNull { it.value == target }?.key?.let {
                                        viewModel.setColumnMapping(it, null)
                                    }
                                },
                                label = stringResource(labelRes),
                            )
                        }
                        MbButton(
                            text = stringResource(R.string.import_start),
                            size = MbButtonSize.Wide,
                            loading = state.busy,
                            onClick = { runImport(viewModel::uploadAndAnalyse) },
                        )
                    }
                }

                ImportStep.Uploading -> {
                    val done = (state.chunksUploaded * CsvReader.CHUNK_SIZE).coerceAtMost(state.parsed?.rows?.size ?: 0)
                    val total = state.parsed?.rows?.size ?: 0
                    MbBanner(
                        kind = MbBannerKind.Info,
                        text = stringResource(R.string.import_progress_upload, done.toString(), total.toString()),
                    )
                }

                ImportStep.Preview -> {
                    val b = state.batch
                    if (b != null) {
                        MbBanner(
                            kind = MbBannerKind.Info,
                            text = stringResource(
                                R.string.import_summary,
                                b.rowsReady.toString(),
                                b.rowsNeedsReview.toString(),
                                b.rowsError.toString(),
                            ),
                        )
                        val views = listOf(
                            MbViewTab("needs_review", stringResource(R.string.import_filter_review), b.rowsNeedsReview),
                            MbViewTab("error", stringResource(R.string.import_filter_error), b.rowsError),
                            MbViewTab("ready", stringResource(R.string.import_filter_ready), b.rowsReady),
                            MbViewTab("all", stringResource(R.string.import_filter_all), b.rowsReceived),
                        )
                        MbViewTabs(views, state.rowFilter) { filter -> runImport { viewModel.loadRows(filter = filter) } }
                        state.rows.forEach { row ->
                            val notes = row.issues.joinToString(" · ") { it.message }
                            MbListRow(
                                primary = "#${row.rowNo} ${row.studentName.orEmpty()}",
                                secondary = notes.ifEmpty { null },
                                trailing = {
                                    MbStatusChip(kind = MbStatusKind.Neutral, label = stringResource(rowStatusLabel(row.status)))
                                },
                            )
                            if (row.status == "needs_review") {
                                Row(horizontalArrangement = Arrangement.spacedBy(space.s2)) {
                                    MbButton(
                                        text = stringResource(R.string.import_decision_create),
                                        variant = if (row.decision == "create") MbButtonVariant.Primary else MbButtonVariant.Secondary,
                                        onClick = { runImport { viewModel.decide(row.rowNo, "create") } },
                                    )
                                    MbButton(
                                        text = stringResource(R.string.import_decision_skip),
                                        variant = if (row.decision == "skip") MbButtonVariant.Primary else MbButtonVariant.Secondary,
                                        onClick = { runImport { viewModel.decide(row.rowNo, "skip") } },
                                    )
                                }
                            }
                        }
                        MbDataFooter(
                            shown = state.rows.size,
                            total = views.firstOrNull { it.key == state.rowFilter }?.count ?: state.rows.size,
                            loadingMore = state.busy,
                            onLoadMore = { runImport { viewModel.loadRows(cursor = state.nextRowsCursor) } },
                            modifier = Modifier,
                        )
                        if (b.rowsError > 0 || b.rowsNeedsReview > 0) {
                            MbButton(
                                stringResource(R.string.import_left_out_download), { saveLeftOut.launch("import-left-out.csv") },
                                Modifier.fillMaxWidth(), MbButtonVariant.Secondary, icon = R.drawable.ic_download,
                            )
                            MbFieldMessage(stringResource(R.string.import_left_out_note))
                        }
                        MbButtonRow { button ->
                            MbButton(stringResource(R.string.import_cancel_open), { showCancelDialog = true }, button, MbButtonVariant.Danger)
                            MbButton(stringResource(R.string.import_confirm_open), { showConfirmDialog = true }, button)
                        }
                    }
                }

                ImportStep.Applying -> {
                    val b = state.batch
                    MbBanner(kind = MbBannerKind.Info, text = stringResource(R.string.import_applying_note))
                    if (b != null) {
                        BasicText(
                            text = stringResource(R.string.import_progress_apply, b.rowsApplied.toString(), b.rowsExpected.toString()),
                            style = type.body.copy(color = colors.fg),
                        )
                    }
                    MbButton(
                        text = stringResource(R.string.import_resume),
                        size = MbButtonSize.Wide,
                        loading = state.busy,
                        onClick = { runImport(viewModel::applyRemainingChunks) },
                    )
                }

                ImportStep.Completed -> {
                    val b = state.batch
                    MbBanner(kind = MbBannerKind.Success, text = stringResource(R.string.import_done_title))
                    if (b != null) {
                        MbDetails(
                            rows = listOf(
                                MbDetailRow(stringResource(R.string.import_count_students), b.studentsCreated.toString(), ltrValue = true),
                                MbDetailRow(stringResource(R.string.import_count_guardians), b.guardiansCreated.toString(), ltrValue = true),
                                MbDetailRow(stringResource(R.string.import_count_linked), b.guardiansLinked.toString(), ltrValue = true),
                                MbDetailRow(stringResource(R.string.import_count_links), b.linksCreated.toString(), ltrValue = true),
                                MbDetailRow(stringResource(R.string.import_count_skipped), b.rowsSkipped.toString(), ltrValue = true),
                                MbDetailRow(stringResource(R.string.import_count_failed), b.rowsFailed.toString(), ltrValue = true),
                            ),
                        )
                        if (b.studentsCreated > 0) MbButton(
                            stringResource(R.string.import_view_created), { onOpenCreated(b.batchId) }, Modifier.fillMaxWidth(), icon = R.drawable.ic_users,
                        )
                        if (b.guardiansCreated > 0) MbBanner(
                            MbBannerKind.Info, stringResource(R.string.import_guardians_note),
                            actionLabel = stringResource(R.string.import_guardians_verify), onAction = onVerifyGuardians,
                        )
                        state.rows.forEach { row ->
                            val notes = row.issues.joinToString(" · ") { it.message }
                            val pupil = row.studentId
                            MbListRow(
                                primary = "#${row.rowNo} ${row.studentName.orEmpty()}",
                                secondary = notes.ifEmpty { null },
                                chevron = pupil != null,
                                onClick = pupil?.let { id -> { onOpenStudent(id) } },
                            )
                        }
                        MbDataFooter(
                            shown = state.rows.size,
                            total = b.rowsReceived,
                            loadingMore = state.busy,
                            onLoadMore = { runImport { viewModel.loadRows(cursor = state.nextRowsCursor) } },
                            modifier = Modifier,
                        )
                    }
                }

                ImportStep.Cancelled -> {
                    MbBanner(kind = MbBannerKind.Info, text = stringResource(R.string.import_cancelled_note))
                }
            }
        }
    }

    val b = state.batch
    if (showConfirmDialog && b != null) {
        MbDialog(
            title = stringResource(R.string.import_confirm_title),
            body = stringResource(R.string.import_confirm_body, b.rowsReady.toString(), b.rowsError.toString()),
            confirmLabel = stringResource(R.string.import_confirm_yes),
            cancelLabel = stringResource(R.string.action_back),
            onConfirm = {
                showConfirmDialog = false
                runImport { viewModel.confirmAndApply(skipErrors = true) }
            },
            onDismiss = { showConfirmDialog = false },
        )
    }
    if (showCancelDialog) {
        MbDialog(
            title = stringResource(R.string.import_cancel_title),
            body = stringResource(R.string.import_cancel_body),
            confirmLabel = stringResource(R.string.import_cancel_yes),
            cancelLabel = stringResource(R.string.action_back),
            destructive = true,
            onConfirm = {
                showCancelDialog = false
                runImport(viewModel::cancel)
            },
            onDismiss = { showCancelDialog = false },
        )
    }
}

/** The words of a preview row's state (`import-row-status-*`). */
private fun rowStatusLabel(status: String) = when (status) {
    "ready" -> R.string.import_row_status_ready
    "needs_review" -> R.string.import_row_status_needs_review
    "error" -> R.string.import_row_status_error
    else -> R.string.import_row_status_pending
}
