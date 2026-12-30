package com.manbitna.api.students

/**
 * Client contract for all 31 operations of feature 002 (`specs/002-student-family-records/contracts/openapi.yaml`)
 * plus 001's `GET /m/{membershipId}/children` child chooser fed by 002.
 */
interface StudentsApi {
    // Students
    /** The list of the data view (046): `view`, `q`, `group`, `guardian`, `sort`, `cursor`. */
    fun listDirectory(membershipId: String, query: Map<String, String>): ApiResult<StudentPage>

    /** The guardians of the data view (046): `view`, `q`, `sort`, `cursor`. */
    fun listGuardianDirectory(membershipId: String, query: Map<String, String>): ApiResult<GuardianPage> =
        ApiResult.Ok(GuardianPage(emptyList()))

    fun listStudents(
        membershipId: String,
        q: String? = null,
        statuses: List<StudentStatus> = emptyList(),
        attention: Attention? = null,
        cursor: String? = null,
        limit: Int? = null,
    ): ApiResult<StudentPage>

    fun enrolStudent(membershipId: String, request: StudentCreate): ApiResult<StudentDetail>
    fun getStudent(membershipId: String, studentId: String): ApiResult<StudentDetail>
    fun updateStudentPhoto(membershipId: String, studentId: String, photo: String?): ApiResult<Unit>
    fun updateStudent(membershipId: String, studentId: String, request: StudentUpdate): ApiResult<StudentDetail>
    fun changeStudentStatus(membershipId: String, studentId: String, request: StatusChange): ApiResult<StudentDetail>
    fun getStudentHistory(
        membershipId: String,
        studentId: String,
        cursor: String? = null,
        limit: Int? = null,
    ): ApiResult<HistoryPage>

    // Guardian links
    fun listStudentGuardians(membershipId: String, studentId: String): ApiResult<List<GuardianLinkView>>
    fun addStudentGuardian(membershipId: String, studentId: String, request: GuardianAttach): ApiResult<StudentDetail>
    fun changeGuardianLink(
        membershipId: String,
        studentId: String,
        guardianId: String,
        request: LinkChange,
    ): ApiResult<StudentDetail>

    fun endGuardianLink(
        membershipId: String,
        studentId: String,
        guardianId: String,
        request: LinkEnd,
    ): ApiResult<StudentDetail>

    fun reorderGuardianLinks(
        membershipId: String,
        studentId: String,
        guardianIds: List<String>,
    ): ApiResult<StudentDetail>

    // Guardians
    fun listGuardians(
        membershipId: String,
        q: String? = null,
        cursor: String? = null,
        limit: Int? = null,
    ): ApiResult<GuardianPage>

    fun getGuardian(membershipId: String, guardianId: String): ApiResult<GuardianDetail>
    fun updateGuardian(membershipId: String, guardianId: String, request: GuardianUpdate): ApiResult<GuardianDetail>
    fun changeGuardianNumber(membershipId: String, guardianId: String, request: NumberChange): ApiResult<GuardianDetail>
    fun verifyGuardian(membershipId: String, guardianId: String, request: GuardianVerify): ApiResult<GuardianDetail>

    /** What merging this duplicate into [into] would move (FR-026); reads only. */
    fun reviewGuardianMerge(membershipId: String, guardianId: String, into: String): ApiResult<GuardianMergeReview> = unavailable()
    fun mergeGuardian(membershipId: String, guardianId: String, request: GuardianMerge): ApiResult<GuardianDetail> = unavailable()
    fun listGuardianCandidates(membershipId: String, q: String? = null): ApiResult<List<GuardianCandidate>>

    // Duplicates
    fun listDuplicates(
        membershipId: String,
        cursor: String? = null,
        limit: Int? = null,
    ): ApiResult<DuplicatePage>

    fun resolveDuplicate(membershipId: String, request: DuplicateResolve): ApiResult<Unit>

    // Imports
    fun listImports(membershipId: String): ApiResult<List<ImportBatch>>
    fun createImport(membershipId: String, request: ImportBatchCreate): ApiResult<ImportBatch>
    fun getImport(membershipId: String, batchId: String): ApiResult<ImportBatch>
    fun uploadImportChunk(
        membershipId: String,
        batchId: String,
        chunkIndex: Int,
        rows: List<ImportRowInput>,
    ): ApiResult<ImportBatch>

    fun analyseImport(membershipId: String, batchId: String): ApiResult<ImportBatch>
    fun listImportRows(
        membershipId: String,
        batchId: String,
        filter: String? = null,
        cursor: String? = null,
        limit: Int? = null,
    ): ApiResult<ImportRowPage>

    fun decideImportRows(
        membershipId: String,
        batchId: String,
        decisions: List<ImportDecision>,
    ): ApiResult<ImportBatch>

    fun confirmImport(membershipId: String, batchId: String, skipErrors: Boolean): ApiResult<ImportBatch>
    fun applyImportChunk(membershipId: String, batchId: String): ApiResult<ImportBatch>
    fun cancelImport(membershipId: String, batchId: String): ApiResult<ImportBatch>

    /** The rows confirming would not create, as CSV; only before it is confirmed (FR-031). */
    fun importLeftOut(membershipId: String, batchId: String): ApiResult<String> = unavailable()

    // Family
    fun listChildren(membershipId: String): ApiResult<List<ChildSummary>>
    fun getChildProfile(membershipId: String, studentId: String): ApiResult<ChildProfile>
    fun getOwnStudentProfile(membershipId: String): ApiResult<ChildProfile>
}

private fun unavailable(): ApiResult<Nothing> = ApiResult.Err(ApiProblem(title = "unavailable", status = 0, code = "unavailable"))
