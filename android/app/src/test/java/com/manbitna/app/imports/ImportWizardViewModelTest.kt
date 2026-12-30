package com.manbitna.app.imports

import com.manbitna.api.students.ApiResult
import com.manbitna.api.students.ImportBatch
import com.manbitna.api.students.ImportBatchCreate
import com.manbitna.api.students.ImportDecision
import com.manbitna.api.students.ImportRow
import com.manbitna.api.students.ImportRowInput
import com.manbitna.api.students.ImportRowPage
import com.manbitna.app.students.FakeStudentsApi
import org.junit.Assert.assertEquals
import org.junit.Test

/** Unit tests for [ImportWizardViewModel] (002 T074): 50-row chunking, resume, mapping suggestions. */
class ImportWizardViewModelTest {

    private fun batch(
        id: String = "b-1",
        status: String = "uploading",
        expected: Int = 120,
        received: Int = 0,
        applied: Int = 0,
    ) = ImportBatch(
        batchId = id,
        fileName = "roster.csv",
        sourceFormat = "csv",
        dateFormat = "auto",
        status = status,
        rowsExpected = expected,
        rowsReceived = received,
        rowsApplied = applied,
        rowsReady = expected,
    )

    @Test
    fun uploadsInChunksOf50AndSuggestsMapping() {
        val uploadedChunks = mutableListOf<Pair<Int, Int>>()
        var applyCalls = 0
        val api = object : FakeStudentsApi() {
            override fun createImport(membershipId: String, request: ImportBatchCreate): ApiResult<ImportBatch> =
                ApiResult.Ok(batch(status = "uploading", expected = request.rowsExpected))

            override fun uploadImportChunk(
                membershipId: String,
                batchId: String,
                chunkIndex: Int,
                rows: List<ImportRowInput>,
            ): ApiResult<ImportBatch> {
                uploadedChunks.add(chunkIndex to rows.size)
                val received = uploadedChunks.sumOf { it.second }
                return ApiResult.Ok(batch(status = "uploading", expected = 120, received = received))
            }

            override fun analyseImport(membershipId: String, batchId: String): ApiResult<ImportBatch> =
                ApiResult.Ok(batch(status = "analysed", expected = 120, received = 120))

            override fun listImportRows(
                membershipId: String,
                batchId: String,
                filter: String?,
                cursor: String?,
                limit: Int?,
            ): ApiResult<ImportRowPage> = ApiResult.Ok(ImportRowPage(listOf(ImportRow(2, "ready", "طالب 1"))))

            override fun confirmImport(membershipId: String, batchId: String, skipErrors: Boolean): ApiResult<ImportBatch> =
                ApiResult.Ok(batch(status = "applying", expected = 120, received = 120, applied = 0))

            override fun applyImportChunk(membershipId: String, batchId: String): ApiResult<ImportBatch> {
                applyCalls++
                val applied = (applyCalls * 50).coerceAtMost(120)
                val nextStatus = if (applied >= 120) "completed" else "applying"
                return ApiResult.Ok(batch(status = nextStatus, expected = 120, received = 120, applied = applied))
            }
        }

        // Build a 120-row CSV: 3 chunks (50, 50, 20).
        val csv = buildString {
            appendLine("الاسم الكامل,تاريخ الميلاد,الجنس,اسم الولي,هاتف الولي")
            for (i in 1..120) {
                appendLine("طالب $i,2015-01-01,ذكر,ولي $i,0555000${i.toString().padStart(3, '0')}")
            }
        }

        val vm = ImportWizardViewModel(api, "m-1")
        vm.onFilePicked("roster.csv", csv.toByteArray(Charsets.UTF_8))

        assertEquals(ImportStep.Mapping, vm.uiState.step)
        assertEquals("s.name_ar", vm.uiState.mapping[0])
        assertEquals("s.date_of_birth", vm.uiState.mapping[1])
        assertEquals("s.sex", vm.uiState.mapping[2])
        assertEquals("g1.name_ar", vm.uiState.mapping[3])
        assertEquals("g1.phone", vm.uiState.mapping[4])

        vm.uploadAndAnalyse()
        assertEquals(listOf(0 to 50, 1 to 50, 2 to 20), uploadedChunks)
        assertEquals(3, vm.uiState.chunksUploaded)
        assertEquals(ImportStep.Preview, vm.uiState.step)

        vm.confirmAndApply(skipErrors = true)
        assertEquals(3, applyCalls)
        assertEquals(ImportStep.Completed, vm.uiState.step)
        assertEquals(120, vm.uiState.batch?.rowsApplied)
    }

    @Test
    fun resumeApplyingBatchContinuesRemainingChunks() {
        var calls = 0
        val api = object : FakeStudentsApi() {
            override fun getImport(membershipId: String, batchId: String): ApiResult<ImportBatch> =
                ApiResult.Ok(batch(id = batchId, status = "applying", expected = 100, received = 100, applied = 50))

            override fun applyImportChunk(membershipId: String, batchId: String): ApiResult<ImportBatch> {
                calls++
                return ApiResult.Ok(batch(id = batchId, status = "completed", expected = 100, received = 100, applied = 100))
            }

            override fun decideImportRows(membershipId: String, batchId: String, decisions: List<ImportDecision>): ApiResult<ImportBatch> =
                ApiResult.Ok(batch(id = batchId, status = "analysed"))
        }

        val vm = ImportWizardViewModel(api, "m-1")
        vm.resumeBatch("b-resume")
        assertEquals(ImportStep.Applying, vm.uiState.step)
        assertEquals(50, vm.uiState.batch?.rowsApplied)

        vm.applyRemainingChunks()
        assertEquals(1, calls)
        assertEquals(ImportStep.Completed, vm.uiState.step)
        assertEquals(100, vm.uiState.batch?.rowsApplied)
    }

    /** 002 FR-024: a group column is found by its header and sent with the pupil. */
    @Test
    fun aGroupColumnIsSentWithThePupil() {
        val mapping = ImportMapper.suggest(listOf("الاسم", "القسم"))
        assertEquals("s.group", mapping[1])
        val row = ImportMapper.toCanonicalRows(listOf(RawGridRow(2, listOf("أمين", "الثالثة أ"))), mapping).single()
        assertEquals("الثالثة أ", row.student.group)
    }
}
