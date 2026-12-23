package com.manbitna.app.students

import com.manbitna.api.students.ApiProblem
import com.manbitna.api.students.ApiResult
import com.manbitna.api.students.Attention
import com.manbitna.api.students.ChildProfile
import com.manbitna.api.students.ChildSummary
import com.manbitna.api.students.DuplicatePage
import com.manbitna.api.students.DuplicateResolve
import com.manbitna.api.students.GuardianAttach
import com.manbitna.api.students.GuardianCandidate
import com.manbitna.api.students.GuardianDetail
import com.manbitna.api.students.GuardianLinkView
import com.manbitna.api.students.GuardianPage
import com.manbitna.api.students.GuardianUpdate
import com.manbitna.api.students.GuardianVerify
import com.manbitna.api.students.HistoryPage
import com.manbitna.api.students.ImportBatch
import com.manbitna.api.students.ImportBatchCreate
import com.manbitna.api.students.ImportDecision
import com.manbitna.api.students.ImportRowInput
import com.manbitna.api.students.ImportRowPage
import com.manbitna.api.students.LinkChange
import com.manbitna.api.students.LinkEnd
import com.manbitna.api.students.NumberChange
import com.manbitna.api.students.StatusChange
import com.manbitna.api.students.StudentCreate
import com.manbitna.api.students.StudentDetail
import com.manbitna.api.students.StudentPage
import com.manbitna.api.students.StudentStatus
import com.manbitna.api.students.StudentUpdate
import com.manbitna.api.students.StudentsApi

/** Minimal programmable test double for [StudentsApi] used across 002 ViewModel tests. */
open class FakeStudentsApi : StudentsApi {
    override fun updateStudentPhoto(membershipId: String, studentId: String, photo: String?): ApiResult<Unit> = unimplemented()
    private fun unimplemented(): ApiResult<Nothing> =
        ApiResult.Err(ApiProblem(title = "unimplemented", status = 500, code = "unimplemented"))

    override fun listDirectory(membershipId: String, query: Map<String, String>): ApiResult<StudentPage> =
        ApiResult.Ok(StudentPage(emptyList()))

    override fun listStudents(
        membershipId: String,
        q: String?,
        statuses: List<StudentStatus>,
        attention: Attention?,
        cursor: String?,
        limit: Int?,
    ): ApiResult<StudentPage> = unimplemented()

    override fun enrolStudent(membershipId: String, request: StudentCreate): ApiResult<StudentDetail> = unimplemented()
    override fun getStudent(membershipId: String, studentId: String): ApiResult<StudentDetail> = unimplemented()
    override fun updateStudent(membershipId: String, studentId: String, request: StudentUpdate): ApiResult<StudentDetail> = unimplemented()
    override fun changeStudentStatus(membershipId: String, studentId: String, request: StatusChange): ApiResult<StudentDetail> = unimplemented()
    override fun getStudentHistory(membershipId: String, studentId: String, cursor: String?, limit: Int?): ApiResult<HistoryPage> = unimplemented()
    override fun listStudentGuardians(membershipId: String, studentId: String): ApiResult<List<GuardianLinkView>> = unimplemented()
    override fun addStudentGuardian(membershipId: String, studentId: String, request: GuardianAttach): ApiResult<StudentDetail> = unimplemented()
    override fun changeGuardianLink(membershipId: String, studentId: String, guardianId: String, request: LinkChange): ApiResult<StudentDetail> = unimplemented()
    override fun endGuardianLink(membershipId: String, studentId: String, guardianId: String, request: LinkEnd): ApiResult<StudentDetail> = unimplemented()
    override fun reorderGuardianLinks(membershipId: String, studentId: String, guardianIds: List<String>): ApiResult<StudentDetail> = unimplemented()
    override fun listGuardians(membershipId: String, q: String?, cursor: String?, limit: Int?): ApiResult<GuardianPage> = unimplemented()
    override fun getGuardian(membershipId: String, guardianId: String): ApiResult<GuardianDetail> = unimplemented()
    override fun updateGuardian(membershipId: String, guardianId: String, request: GuardianUpdate): ApiResult<GuardianDetail> = unimplemented()
    override fun changeGuardianNumber(membershipId: String, guardianId: String, request: NumberChange): ApiResult<GuardianDetail> = unimplemented()
    override fun verifyGuardian(membershipId: String, guardianId: String, request: GuardianVerify): ApiResult<GuardianDetail> = unimplemented()
    override fun listGuardianCandidates(membershipId: String, q: String?): ApiResult<List<GuardianCandidate>> = unimplemented()
    override fun listDuplicates(membershipId: String, cursor: String?, limit: Int?): ApiResult<DuplicatePage> = unimplemented()
    override fun resolveDuplicate(membershipId: String, request: DuplicateResolve): ApiResult<Unit> = unimplemented()
    override fun listImports(membershipId: String): ApiResult<List<ImportBatch>> = unimplemented()
    override fun createImport(membershipId: String, request: ImportBatchCreate): ApiResult<ImportBatch> = unimplemented()
    override fun getImport(membershipId: String, batchId: String): ApiResult<ImportBatch> = unimplemented()
    override fun uploadImportChunk(membershipId: String, batchId: String, chunkIndex: Int, rows: List<ImportRowInput>): ApiResult<ImportBatch> = unimplemented()
    override fun analyseImport(membershipId: String, batchId: String): ApiResult<ImportBatch> = unimplemented()
    override fun listImportRows(membershipId: String, batchId: String, filter: String?, cursor: String?, limit: Int?): ApiResult<ImportRowPage> = unimplemented()
    override fun decideImportRows(membershipId: String, batchId: String, decisions: List<ImportDecision>): ApiResult<ImportBatch> = unimplemented()
    override fun confirmImport(membershipId: String, batchId: String, skipErrors: Boolean): ApiResult<ImportBatch> = unimplemented()
    override fun applyImportChunk(membershipId: String, batchId: String): ApiResult<ImportBatch> = unimplemented()
    override fun cancelImport(membershipId: String, batchId: String): ApiResult<ImportBatch> = unimplemented()
    override fun listChildren(membershipId: String): ApiResult<List<ChildSummary>> = unimplemented()
    override fun getChildProfile(membershipId: String, studentId: String): ApiResult<ChildProfile> = unimplemented()
    override fun getOwnStudentProfile(membershipId: String): ApiResult<ChildProfile> = unimplemented()
}
