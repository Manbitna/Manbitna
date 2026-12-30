package com.manbitna.app.imports

import com.manbitna.app.obs.Obs
import com.manbitna.app.obs.action
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.setValue
import com.manbitna.api.students.ApiResult
import com.manbitna.api.students.ImportBatch
import com.manbitna.api.students.ImportBatchCreate
import com.manbitna.api.students.ImportDateFormat
import com.manbitna.api.students.ImportDecision
import com.manbitna.api.students.ImportRow
import com.manbitna.api.students.StudentsApi

enum class ImportStep {
    PickFile,
    Mapping,
    Uploading,
    Preview,
    Applying,
    Completed,
    Cancelled,
}

data class ImportWizardUiState(
    val step: ImportStep = ImportStep.PickFile,
    val fileName: String = "",
    val parsed: ParsedSpreadsheet? = null,
    val mapping: Map<Int, String> = emptyMap(),
    val dateFormat: ImportDateFormat = ImportDateFormat.Auto,
    val withPhone: Boolean = true,
    val chunksUploaded: Int = 0,
    val totalChunks: Int = 0,
    val batch: ImportBatch? = null,
    val rows: List<ImportRow> = emptyList(),
    val rowFilter: String = "all",
    val nextRowsCursor: String? = null,
    val busy: Boolean = false,
    val errorCode: String? = null,
    val errorMessage: String? = null,
)

/**
 * State holder for the Android spreadsheet import wizard (002 T074, T086; FR-013..FR-015):
 * document read, header mapping suggestions, 50-row chunk upload, analyse, row decisions,
 * confirm, resumable chunked apply, and resume from an existing open batch.
 */
class ImportWizardViewModel(
    private val api: StudentsApi,
    private val membershipId: String,
    withPhone: Boolean = true,
) {
    var uiState by mutableStateOf(ImportWizardUiState(withPhone = withPhone))
        private set

    fun onFilePicked(fileName: String, bytes: ByteArray) {
        val parsed = try {
            CsvReader.readAuto(bytes)
        } catch (_: Exception) {
            uiState = uiState.copy(errorCode = "import_unreadable", errorMessage = "import_unreadable")
            return
        }
        if (parsed.rows.isEmpty()) {
            uiState = uiState.copy(errorCode = "import_unreadable", errorMessage = "import_unreadable")
            return
        }
        if (parsed.rows.size > CsvReader.MAX_ROWS) {
            uiState = uiState.copy(errorCode = "import_too_large", errorMessage = "import_too_large")
            return
        }
        val suggested = ImportMapper.suggest(parsed.header)
        uiState = uiState.copy(
            step = ImportStep.Mapping,
            fileName = fileName.take(200),
            parsed = parsed,
            mapping = suggested,
            errorCode = null,
            errorMessage = null,
        )
    }

    fun setColumnMapping(columnIndex: Int, targetField: String?) {
        val next = uiState.mapping.toMutableMap()
        if (targetField.isNullOrEmpty()) {
            next.remove(columnIndex)
        } else {
            // Each target field is claimed by at most one column.
            next.entries.removeAll { it.value == targetField }
            next[columnIndex] = targetField
        }
        uiState = uiState.copy(mapping = next)
    }

    fun setDateFormat(format: ImportDateFormat) {
        uiState = uiState.copy(dateFormat = format)
    }

    fun uploadAndAnalyse() {
        val parsed = uiState.parsed ?: return
        val canonical = ImportMapper.toCanonicalRows(parsed.rows, uiState.mapping)
        val chunks = canonical.chunked(CsvReader.CHUNK_SIZE)
        uiState = uiState.copy(
            step = ImportStep.Uploading,
            busy = true,
            chunksUploaded = 0,
            totalChunks = chunks.size,
            errorCode = null,
            errorMessage = null,
        )

        val created = when (
            val r = api.createImport(
                membershipId,
                ImportBatchCreate(
                    fileName = uiState.fileName,
                    sourceFormat = parsed.format,
                    dateFormat = uiState.dateFormat,
                    rowsExpected = canonical.size,
                ),
            )
        ) {
            is ApiResult.Ok -> r.value
            is ApiResult.Err -> {
                uiState = uiState.copy(step = ImportStep.Mapping, busy = false, errorCode = r.problem.code, errorMessage = r.problem.title)
                return
            }
        }

        var latest = created
        for ((index, chunk) in chunks.withIndex()) {
            when (val r = api.uploadImportChunk(membershipId, latest.batchId, index, chunk)) {
                is ApiResult.Ok -> {
                    latest = r.value
                    uiState = uiState.copy(batch = latest, chunksUploaded = index + 1)
                }
                is ApiResult.Err -> {
                    uiState = uiState.copy(step = ImportStep.Mapping, busy = false, batch = latest, errorCode = r.problem.code, errorMessage = r.problem.title)
                    return
                }
            }
        }

        when (val r = api.analyseImport(membershipId, latest.batchId)) {
            is ApiResult.Ok -> {
                uiState = uiState.copy(batch = r.value, step = ImportStep.Preview, busy = false)
                loadRows(filter = "all")
            }
            is ApiResult.Err -> {
                uiState = uiState.copy(step = ImportStep.Mapping, busy = false, errorCode = r.problem.code, errorMessage = r.problem.title)
            }
        }
    }

    fun resumeBatch(batchId: String) {
        uiState = uiState.copy(busy = true, errorCode = null, errorMessage = null)
        when (val r = api.getImport(membershipId, batchId)) {
            is ApiResult.Ok -> {
                val b = r.value
                val step = when (b.status) {
                    "analysed" -> ImportStep.Preview
                    "applying" -> ImportStep.Applying
                    "completed" -> ImportStep.Completed
                    "cancelled" -> ImportStep.Cancelled
                    else -> ImportStep.Uploading
                }
                uiState = uiState.copy(batch = b, fileName = b.fileName, step = step, busy = false)
                if (step == ImportStep.Preview || step == ImportStep.Completed) {
                    loadRows(uiState.rowFilter)
                }
            }
            is ApiResult.Err -> {
                uiState = uiState.copy(busy = false, errorCode = r.problem.code, errorMessage = r.problem.title)
            }
        }
    }

    fun loadRows(filter: String = uiState.rowFilter, cursor: String? = null) {
        val batchId = uiState.batch?.batchId ?: return
        uiState = uiState.copy(rowFilter = filter, busy = true)
        when (val r = api.listImportRows(membershipId, batchId, filter = filter, cursor = cursor, limit = 50)) {
            is ApiResult.Ok -> {
                val nextItems = if (cursor == null) r.value.items else uiState.rows + r.value.items
                uiState = uiState.copy(rows = nextItems, nextRowsCursor = r.value.nextCursor, busy = false)
            }
            is ApiResult.Err -> {
                uiState = uiState.copy(busy = false, errorCode = r.problem.code, errorMessage = r.problem.title)
            }
        }
    }

    /** The rows that will not be created, as CSV; null when refused, which the page says. */
    fun leftOut(): String? {
        val batchId = uiState.batch?.batchId ?: return null
        return when (val r = api.importLeftOut(membershipId, batchId)) {
            is ApiResult.Ok -> r.value
            is ApiResult.Err -> {
                uiState = uiState.copy(errorCode = r.problem.code, errorMessage = r.problem.title)
                null
            }
        }
    }

    fun decide(rowNo: Int, decision: String) {
        val batchId = uiState.batch?.batchId ?: return
        when (val r = api.decideImportRows(membershipId, batchId, listOf(ImportDecision(rowNo, decision)))) {
            is ApiResult.Ok -> {
                val updatedRows = uiState.rows.map { if (it.rowNo == rowNo) it.copy(decision = decision) else it }
                uiState = uiState.copy(batch = r.value, rows = updatedRows, errorCode = null, errorMessage = null)
            }
            is ApiResult.Err -> {
                uiState = uiState.copy(errorCode = r.problem.code, errorMessage = r.problem.title)
            }
        }
    }

    fun confirmAndApply(skipErrors: Boolean) {
        Obs.telemetry.action("import_apply")
        val batchId = uiState.batch?.batchId ?: return
        uiState = uiState.copy(busy = true, errorCode = null, errorMessage = null)
        when (val r = api.confirmImport(membershipId, batchId, skipErrors)) {
            is ApiResult.Ok -> {
                uiState = uiState.copy(batch = r.value, step = ImportStep.Applying)
                applyRemainingChunks()
            }
            is ApiResult.Err -> {
                uiState = uiState.copy(busy = false, errorCode = r.problem.code, errorMessage = r.problem.title)
            }
        }
    }

    fun applyRemainingChunks() {
        val batchId = uiState.batch?.batchId ?: return
        uiState = uiState.copy(busy = true, step = ImportStep.Applying, errorCode = null, errorMessage = null)
        var guard = 0
        while (guard < 100) {
            guard++
            when (val r = api.applyImportChunk(membershipId, batchId)) {
                is ApiResult.Ok -> {
                    val b = r.value
                    uiState = uiState.copy(batch = b)
                    if (b.status != "applying") {
                        uiState = uiState.copy(
                            step = if (b.status == "completed") ImportStep.Completed else ImportStep.Preview,
                            busy = false,
                        )
                        // The created rows now carry the pupil's own name and page (FR-031).
                        if (b.status == "completed") loadRows(filter = "all")
                        return
                    }
                }
                is ApiResult.Err -> {
                    uiState = uiState.copy(busy = false, errorCode = r.problem.code, errorMessage = r.problem.title)
                    return
                }
            }
        }
        uiState = uiState.copy(busy = false)
    }

    fun cancel() {
        val batchId = uiState.batch?.batchId ?: return
        uiState = uiState.copy(busy = true, errorCode = null, errorMessage = null)
        when (val r = api.cancelImport(membershipId, batchId)) {
            is ApiResult.Ok -> uiState = uiState.copy(batch = r.value, step = ImportStep.Cancelled, busy = false)
            is ApiResult.Err -> uiState = uiState.copy(busy = false, errorCode = r.problem.code, errorMessage = r.problem.title)
        }
    }
}
