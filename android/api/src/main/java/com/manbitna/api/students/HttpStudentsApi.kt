package com.manbitna.api.students

import org.json.JSONArray
import org.json.JSONException
import org.json.JSONObject
import java.io.IOException
import java.net.HttpURLConnection
import java.net.URL
import java.net.URLEncoder
import java.nio.charset.StandardCharsets

/**
 * Stdlib HTTP implementation of [StudentsApi] over `HttpURLConnection` + Android `org.json`.
 * Zero external HTTP or JSON dependencies.
 */
class HttpStudentsApi(
    private val baseUrl: String,
    private val bearerTokenProvider: () -> String,
    private val connectTimeoutMs: Int = 10_000,
    private val readTimeoutMs: Int = 15_000,
    private val language: () -> String? = { null },
    private val unavailableTitle: () -> String = { "network_error" },
) : StudentsApi {

    private val root = baseUrl.trimEnd('/')

    private fun enc(value: String): String = URLEncoder.encode(value, StandardCharsets.UTF_8.name())

    override fun updateStudentPhoto(membershipId: String, studentId: String, photo: String?): ApiResult<Unit> {
        val path = "/m/${enc(membershipId)}/profile-photos/student/${enc(studentId)}"
        return if (photo == null) request("DELETE", path) { Unit }
        else request("PUT", path, JSONObject().put("photo", photo)) { Unit }
    }

    private fun queryString(vararg pairs: Pair<String, String?>): String {
        val parts = pairs.mapNotNull { (k, v) -> v?.takeIf { it.isNotEmpty() }?.let { "$k=${enc(it)}" } }
        return if (parts.isEmpty()) "" else "?" + parts.joinToString("&")
    }

    private fun <T> request(
        method: String,
        path: String,
        body: JSONObject? = null,
        parse: (String) -> T,
    ): ApiResult<T> {
        val conn = try {
            URL("$root$path").openConnection() as HttpURLConnection
        } catch (_: IOException) {
            return ApiResult.Err(ApiProblem(title = unavailableTitle(), status = 0, code = "network_error"))
        }
        conn.apply {
            requestMethod = method
            connectTimeout = connectTimeoutMs
            readTimeout = readTimeoutMs
            setRequestProperty("Accept", "application/json, application/problem+json")
            language()?.let { setRequestProperty("Accept-Language", it) }
            val token = bearerTokenProvider()
            if (token.isNotEmpty()) {
                setRequestProperty("Authorization", "Bearer $token")
            }
            if (body != null) {
                doOutput = true
                setRequestProperty("Content-Type", "application/json; charset=utf-8")
            }
        }
        return try {
            if (body != null) {
                conn.outputStream.use { it.write(body.toString().toByteArray(StandardCharsets.UTF_8)) }
            }
            val code = conn.responseCode
            com.manbitna.api.DataRevision.record(method, code)
            val stream = if (code in 200..299) conn.inputStream else conn.errorStream
            val text = stream?.bufferedReader(StandardCharsets.UTF_8)?.use { it.readText() }.orEmpty()
            if (code in 200..299) {
                ApiResult.Ok(parse(text))
            } else {
                ApiResult.Err(parseProblem(code, text))
            }
        } catch (_: IOException) {
            ApiResult.Err(ApiProblem(title = unavailableTitle(), status = 0, code = "network_error"))
        } catch (_: JSONException) {
            ApiResult.Err(ApiProblem(title = unavailableTitle(), status = 0, code = "unrecognized_response"))
        } finally {
            conn.disconnect()
        }
    }

    override fun listStudents(
        membershipId: String,
        q: String?,
        statuses: List<StudentStatus>,
        attention: Attention?,
        cursor: String?,
        limit: Int?,
    ): ApiResult<StudentPage> {
        val qs = queryString(
            "q" to q,
            "status" to statuses.takeIf { it.isNotEmpty() }?.joinToString(",") { it.wire },
            "attention" to attention?.wire,
            "cursor" to cursor,
            "limit" to limit?.toString(),
        )
        return request("GET", "/m/$membershipId/students$qs") { parseStudentPage(JSONObject(it)) }
    }

    override fun listDirectory(membershipId: String, query: Map<String, String>): ApiResult<StudentPage> {
        val qs = queryString(*query.map { (k, v) -> k to v }.toTypedArray())
        return request("GET", "/m/$membershipId/students$qs") { parseStudentPage(JSONObject(it)) }
    }

    override fun enrolStudent(membershipId: String, request: StudentCreate): ApiResult<StudentDetail> {
        val json = JSONObject().apply {
            request.submissionId?.let { put("submission_id", it) }
            request.nameAr?.let { put("name_ar", it) }
            request.nameLatin?.let { put("name_latin", it) }
            request.sex?.let { put("sex", it.wire) }
            put("date_of_birth", request.dateOfBirth)
            request.schoolNumber?.takeIf { it.isNotBlank() }?.let { put("school_number", it) }
            put("adult_learner", request.adultLearner)
            put("status", request.status.wire)
            request.enrolledOn?.takeIf { it.isNotBlank() }?.let { put("enrolled_on", it) }
            put("guardians", JSONArray().apply { request.guardians.forEach { put(encodeAttach(it)) } })
            request.photo?.let { put("photo", it) }
            putGroup(request.groupId, request.capacityOverrideReason)
            request.confirmations?.takeIf { !it.isEmpty() }?.let { put("confirmations", encodeConfirmations(it)) }
        }
        return request("POST", "/m/$membershipId/students", json) { parseStudentDetail(JSONObject(it)) }
    }

    override fun getStudent(membershipId: String, studentId: String): ApiResult<StudentDetail> =
        request("GET", "/m/$membershipId/students/$studentId") { parseStudentDetail(JSONObject(it)) }

    override fun updateStudent(membershipId: String, studentId: String, request: StudentUpdate): ApiResult<StudentDetail> {
        val json = JSONObject().apply {
            request.nameAr?.let { put("name_ar", it) }
            if (request.clearNameLatin) put("name_latin", JSONObject.NULL) else request.nameLatin?.let { put("name_latin", it) }
            request.sex?.let { put("sex", it.wire) }
            request.dateOfBirth?.let { put("date_of_birth", it) }
            request.schoolNumber?.let { put("school_number", it) }
            request.adultLearner?.let { put("adult_learner", it) }
            request.reason?.takeIf { it.isNotBlank() }?.let { put("reason", it) }
        }
        return request("PATCH", "/m/$membershipId/students/$studentId", json) { parseStudentDetail(JSONObject(it)) }
    }

    override fun changeStudentStatus(membershipId: String, studentId: String, request: StatusChange): ApiResult<StudentDetail> {
        val json = JSONObject().apply {
            put("to", request.to.wire)
            put("effective_on", request.effectiveOn)
            request.reason.takeIf { it.isNotBlank() }?.let { put("reason", it) }
            putGroup(request.groupId, request.capacityOverrideReason)
            request.confirmations?.takeIf { !it.isEmpty() }?.let { put("confirmations", encodeConfirmations(it)) }
        }
        return request("POST", "/m/$membershipId/students/$studentId/status", json) { parseStudentDetail(JSONObject(it)) }
    }

    override fun getStudentHistory(
        membershipId: String,
        studentId: String,
        cursor: String?,
        limit: Int?,
    ): ApiResult<HistoryPage> {
        val qs = queryString("cursor" to cursor, "limit" to limit?.toString())
        return request("GET", "/m/$membershipId/students/$studentId/history$qs") {
            val o = JSONObject(it)
            HistoryPage(
                items = o.optJSONArray("items").mapObjects(::parseHistoryEvent),
                nextCursor = o.optNullableString("next_cursor"),
            )
        }
    }

    override fun listStudentGuardians(membershipId: String, studentId: String): ApiResult<List<GuardianLinkView>> =
        request("GET", "/m/$membershipId/students/$studentId/guardians") {
            JSONArray(it).mapObjects(::parseGuardianLinkView)
        }

    override fun addStudentGuardian(membershipId: String, studentId: String, request: GuardianAttach): ApiResult<StudentDetail> =
        request("POST", "/m/$membershipId/students/$studentId/guardians", encodeAttach(request)) {
            parseStudentDetail(JSONObject(it))
        }

    override fun changeGuardianLink(
        membershipId: String,
        studentId: String,
        guardianId: String,
        request: LinkChange,
    ): ApiResult<StudentDetail> {
        val json = JSONObject().apply {
            put("effective_on", request.effectiveOn)
            put("reason", request.reason)
            request.relationship?.let { put("relationship", it.wire) }
            request.priority?.let { put("priority", it) }
            request.receivesAttendance?.let { put("receives_attendance", it) }
            request.canSeeCharges?.let { put("can_see_charges", it) }
            request.isPayer?.let { put("is_payer", it) }
            request.newPayerId?.let { put("new_payer_id", it) }
            request.confirmations?.takeIf { !it.isEmpty() }?.let { put("confirmations", encodeConfirmations(it)) }
        }
        return request("POST", "/m/$membershipId/students/$studentId/guardians/$guardianId/change", json) {
            parseStudentDetail(JSONObject(it))
        }
    }

    override fun endGuardianLink(
        membershipId: String,
        studentId: String,
        guardianId: String,
        request: LinkEnd,
    ): ApiResult<StudentDetail> {
        val json = JSONObject().apply {
            put("ends_on", request.endsOn)
            put("reason", request.reason)
            request.newPayerId?.let { put("new_payer_id", it) }
            request.confirmations?.takeIf { !it.isEmpty() }?.let { put("confirmations", encodeConfirmations(it)) }
        }
        return request("POST", "/m/$membershipId/students/$studentId/guardians/$guardianId/end", json) {
            parseStudentDetail(JSONObject(it))
        }
    }

    override fun reorderGuardianLinks(
        membershipId: String,
        studentId: String,
        guardianIds: List<String>,
    ): ApiResult<StudentDetail> {
        val json = JSONObject().put("guardian_ids", JSONArray(guardianIds))
        return request("POST", "/m/$membershipId/students/$studentId/guardians/reorder", json) {
            parseStudentDetail(JSONObject(it))
        }
    }

    override fun listGuardians(
        membershipId: String,
        q: String?,
        cursor: String?,
        limit: Int?,
    ): ApiResult<GuardianPage> {
        val qs = queryString("q" to q, "cursor" to cursor, "limit" to limit?.toString())
        return request("GET", "/m/$membershipId/guardians$qs") {
            val o = JSONObject(it)
            GuardianPage(
                items = o.optJSONArray("items").mapObjects(::parseGuardianSummary),
                nextCursor = o.optNullableString("next_cursor"),
            )
        }
    }

    override fun listGuardianDirectory(membershipId: String, query: Map<String, String>): ApiResult<GuardianPage> {
        val qs = queryString(*query.map { (k, v) -> k to v }.toTypedArray())
        return request("GET", "/m/$membershipId/guardians$qs") {
            val o = JSONObject(it)
            GuardianPage(
                items = o.optJSONArray("items").mapObjects(::parseGuardianSummary),
                nextCursor = o.optNullableString("next_cursor"),
                views = o.optJSONArray("views").mapObjects { v -> v.getString("key") to v.getInt("count") },
                total = o.optInt("total", o.optJSONArray("items")?.length() ?: 0),
            )
        }
    }

    override fun getGuardian(membershipId: String, guardianId: String): ApiResult<GuardianDetail> =
        request("GET", "/m/$membershipId/guardians/$guardianId") { parseGuardianDetail(JSONObject(it)) }

    override fun updateGuardian(membershipId: String, guardianId: String, request: GuardianUpdate): ApiResult<GuardianDetail> {
        val json = JSONObject().apply {
            request.nameAr?.let { put("name_ar", it) }
            request.nameLatin?.let { put("name_latin", it) }
            request.email?.let { put("email", it) }
            request.contactLanguage?.let { put("contact_language", it.wire) }
        }
        return request("PATCH", "/m/$membershipId/guardians/$guardianId", json) { parseGuardianDetail(JSONObject(it)) }
    }

    override fun changeGuardianNumber(membershipId: String, guardianId: String, request: NumberChange): ApiResult<GuardianDetail> {
        val json = JSONObject().apply {
            put("phone", request.phone)
            put("reason", request.reason)
            request.confirmations?.takeIf { !it.isEmpty() }?.let { put("confirmations", encodeConfirmations(it)) }
        }
        return request("POST", "/m/$membershipId/guardians/$guardianId/number", json) { parseGuardianDetail(JSONObject(it)) }
    }

    override fun verifyGuardian(membershipId: String, guardianId: String, request: GuardianVerify): ApiResult<GuardianDetail> {
        val json = JSONObject().apply {
            put("document", request.document.wire)
            request.verifyNumber?.let { put("verify_number", it) }
            request.studentIds?.let { put("student_ids", JSONArray(it)) }
        }
        return request("POST", "/m/$membershipId/guardians/$guardianId/verify", json) { parseGuardianDetail(JSONObject(it)) }
    }

    override fun reviewGuardianMerge(membershipId: String, guardianId: String, into: String): ApiResult<GuardianMergeReview> =
        request("GET", "/m/$membershipId/guardians/$guardianId/merge${queryString("into" to into)}") { text ->
            val o = JSONObject(text)
            GuardianMergeReview(
                duplicate = parseGuardianBrief(o.getJSONObject("duplicate")),
                keep = parseGuardianBrief(o.getJSONObject("keep")),
                children = o.optJSONArray("children").mapObjects { c ->
                    MergeChild(
                        studentId = c.getString("student_id"),
                        name = c.optNullableString("name_ar")?.takeIf { it.isNotBlank() } ?: c.optNullableString("name_latin").orEmpty(),
                        relationship = Relationship.fromWire(c.optNullableString("relationship")) ?: Relationship.Other,
                        flags = parseLinkFlags(c.getJSONObject("flags")),
                        shared = c.optBoolean("shared"),
                        flagsDiffer = c.optBoolean("flags_differ"),
                    )
                },
                duplicateHasAccount = o.optBoolean("duplicate_has_account"),
                pendingInvitation = o.optBoolean("pending_invitation"),
                outstanding = if (o.has("outstanding")) o.getLong("outstanding") else null,
            )
        }

    override fun mergeGuardian(membershipId: String, guardianId: String, request: GuardianMerge): ApiResult<GuardianDetail> {
        val json = JSONObject().put("into_guardian_id", request.intoGuardianId).put("reason", request.reason)
        request.uniteFlags?.let { json.put("unite_flags", it) }
        request.verificationDocument?.let { json.put("verification_document", it.wire) }
        return request("POST", "/m/$membershipId/guardians/$guardianId/merge", json) { parseGuardianDetail(JSONObject(it)) }
    }

    override fun listGuardianCandidates(membershipId: String, q: String?): ApiResult<List<GuardianCandidate>> {
        val qs = queryString("q" to q)
        return request("GET", "/m/$membershipId/guardian-candidates$qs") {
            JSONArray(it).mapObjects(::parseGuardianCandidate)
        }
    }

    override fun listDuplicates(membershipId: String, cursor: String?, limit: Int?): ApiResult<DuplicatePage> {
        val qs = queryString("cursor" to cursor, "limit" to limit?.toString())
        return request("GET", "/m/$membershipId/student-duplicates$qs") {
            val o = JSONObject(it)
            DuplicatePage(
                items = o.optJSONArray("items").mapObjects { p ->
                    DuplicatePair(
                        studentA = parseStudentSummary(p.getJSONObject("student_a")),
                        studentB = parseStudentSummary(p.getJSONObject("student_b")),
                        basis = p.optString("basis"),
                    )
                },
                nextCursor = o.optNullableString("next_cursor"),
                total = o.optInt("total"),
                truncated = o.optBoolean("truncated"),
            )
        }
    }

    override fun resolveDuplicate(membershipId: String, request: DuplicateResolve): ApiResult<Unit> {
        val json = JSONObject().apply {
            put("student_a_id", request.studentAId)
            put("student_b_id", request.studentBId)
            put("resolution", request.resolution)
            put("reason", request.reason)
        }
        return request("POST", "/m/$membershipId/student-duplicates/resolve", json) { Unit }
    }

    override fun listImports(membershipId: String): ApiResult<List<ImportBatch>> =
        request("GET", "/m/$membershipId/student-imports") {
            JSONObject(it).optJSONArray("items").mapObjects(::parseImportBatch)
        }

    override fun createImport(membershipId: String, request: ImportBatchCreate): ApiResult<ImportBatch> {
        val json = JSONObject().apply {
            put("file_name", request.fileName)
            put("source_format", request.sourceFormat)
            put("date_format", request.dateFormat.wire)
            put("rows_expected", request.rowsExpected)
        }
        return request("POST", "/m/$membershipId/student-imports", json) { parseImportBatch(JSONObject(it)) }
    }

    override fun getImport(membershipId: String, batchId: String): ApiResult<ImportBatch> =
        request("GET", "/m/$membershipId/student-imports/$batchId") { parseImportBatch(JSONObject(it)) }

    override fun uploadImportChunk(
        membershipId: String,
        batchId: String,
        chunkIndex: Int,
        rows: List<ImportRowInput>,
    ): ApiResult<ImportBatch> {
        val json = JSONObject().put("rows", JSONArray().apply { rows.forEach { put(encodeImportRow(it)) } })
        return request("PUT", "/m/$membershipId/student-imports/$batchId/chunks/$chunkIndex", json) {
            parseImportBatch(JSONObject(it))
        }
    }

    override fun analyseImport(membershipId: String, batchId: String): ApiResult<ImportBatch> =
        request("POST", "/m/$membershipId/student-imports/$batchId/analyse") { parseImportBatch(JSONObject(it)) }

    override fun listImportRows(
        membershipId: String,
        batchId: String,
        filter: String?,
        cursor: String?,
        limit: Int?,
    ): ApiResult<ImportRowPage> {
        val qs = queryString("filter" to filter, "cursor" to cursor, "limit" to limit?.toString())
        return request("GET", "/m/$membershipId/student-imports/$batchId/rows$qs") {
            val o = JSONObject(it)
            ImportRowPage(
                items = o.optJSONArray("items").mapObjects(::parseImportRow),
                nextCursor = o.optNullableString("next_cursor"),
            )
        }
    }

    override fun decideImportRows(
        membershipId: String,
        batchId: String,
        decisions: List<ImportDecision>,
    ): ApiResult<ImportBatch> {
        val arr = JSONArray().apply {
            decisions.forEach { d ->
                put(JSONObject().put("row_no", d.rowNo).put("decision", d.decision))
            }
        }
        return request("POST", "/m/$membershipId/student-imports/$batchId/decisions", JSONObject().put("decisions", arr)) {
            parseImportBatch(JSONObject(it))
        }
    }

    override fun confirmImport(membershipId: String, batchId: String, skipErrors: Boolean): ApiResult<ImportBatch> =
        request("POST", "/m/$membershipId/student-imports/$batchId/confirm", JSONObject().put("skip_errors", skipErrors)) {
            parseImportBatch(JSONObject(it))
        }

    override fun applyImportChunk(membershipId: String, batchId: String): ApiResult<ImportBatch> =
        request("POST", "/m/$membershipId/student-imports/$batchId/apply") { parseImportBatch(JSONObject(it)) }

    override fun cancelImport(membershipId: String, batchId: String): ApiResult<ImportBatch> =
        request("POST", "/m/$membershipId/student-imports/$batchId/cancel") { parseImportBatch(JSONObject(it)) }

    override fun importLeftOut(membershipId: String, batchId: String): ApiResult<String> =
        request("GET", "/m/$membershipId/student-imports/$batchId/left-out") { it }

    override fun listChildren(membershipId: String): ApiResult<List<ChildSummary>> =
        request("GET", "/m/$membershipId/children") {
            JSONArray(it).mapObjects { o ->
                ChildSummary(
                    studentId = o.getString("student_id"),
                    name = o.optString("name"),
                    isPayer = o.optBoolean("is_payer", false),
                    status = StudentStatus.fromWire(o.optNullableString("status")) ?: StudentStatus.Enrolled,
                )
            }
        }

    override fun getChildProfile(membershipId: String, studentId: String): ApiResult<ChildProfile> =
        request("GET", "/m/$membershipId/children/$studentId") { parseChildProfile(JSONObject(it)) }

    override fun getOwnStudentProfile(membershipId: String): ApiResult<ChildProfile> =
        request("GET", "/m/$membershipId/me/student") { parseChildProfile(JSONObject(it)) }

    // -----------------------------------------------------------------------------------------
    // Encoders & parsers

    private fun JSONObject.putGroup(groupId: String?, reason: String?) {
        groupId?.takeIf { it.isNotEmpty() }?.let { put("group_id", it) }
        reason?.takeIf { it.isNotBlank() }?.let { put("capacity_override_reason", it) }
    }

    private fun encodeConfirmations(c: Confirmations): JSONObject = JSONObject().apply {
        if (c.distinctFrom.isNotEmpty()) put("distinct_from", JSONArray(c.distinctFrom))
        c.sharedPhone?.let { put("shared_phone", it) }
        c.leaveWithoutGuardian?.let { put("leave_without_guardian", it) }
        c.leaveWithoutPayer?.let { put("leave_without_payer", it) }
    }

    private fun encodeAttach(a: GuardianAttach): JSONObject = JSONObject().apply {
        a.guardianId?.let { put("guardian_id", it) }
        if (a.sendInvitation) put("send_invitation", true)
        a.newGuardian?.let { g ->
            put(
                "new_guardian",
                JSONObject().apply {
                    g.nameAr?.takeIf { it.isNotBlank() }?.let { put("name_ar", it) }
                    g.nameLatin?.takeIf { it.isNotBlank() }?.let { put("name_latin", it) }
                    g.personId?.let { put("person_id", it) }
                    g.phone?.takeIf { it.isNotBlank() }?.let { put("phone", it) }
                    g.email?.takeIf { it.isNotBlank() }?.let { put("email", it) }
                    g.contactLanguage?.let { put("contact_language", it.wire) }
                },
            )
        }
        put(
            "link",
            JSONObject().apply {
                a.link.relationship?.let { put("relationship", it.wire) }
                a.link.priority?.let { put("priority", it) }
                put("receives_attendance", a.link.receivesAttendance)
                put("can_see_charges", a.link.canSeeCharges)
                put("is_payer", a.link.isPayer)
            },
        )
        a.startsOn?.takeIf { it.isNotBlank() }?.let { put("starts_on", it) }
        a.verificationDocument?.let { put("verification_document", it.wire) }
        a.confirmations?.takeIf { !it.isEmpty() }?.let { put("confirmations", encodeConfirmations(it)) }
    }

    private fun encodeImportRow(r: ImportRowInput): JSONObject = JSONObject().apply {
        put("row_no", r.rowNo)
        put(
            "student",
            JSONObject().apply {
                r.student.nameAr?.let { put("name_ar", it) }
                r.student.nameLatin?.let { put("name_latin", it) }
                r.student.dateOfBirth?.let { put("date_of_birth", it) }
                r.student.sex?.let { put("sex", it) }
                r.student.schoolNumber?.let { put("school_number", it) }
                r.student.enrolledOn?.let { put("enrolled_on", it) }
                r.student.adultLearner?.let { put("adult_learner", it) }
                r.student.group?.let { put("group", it) }
            },
        )
        put(
            "guardians",
            JSONArray().apply {
                r.guardians.forEach { g ->
                    put(
                        JSONObject().apply {
                            g.nameAr?.let { put("name_ar", it) }
                            g.nameLatin?.let { put("name_latin", it) }
                            g.relationship?.let { put("relationship", it) }
                            g.phone?.let { put("phone", it) }
                            g.email?.let { put("email", it) }
                            g.priority?.let { put("priority", it) }
                            g.receivesAttendance?.let { put("receives_attendance", it) }
                            g.canSeeCharges?.let { put("can_see_charges", it) }
                            g.isPayer?.let { put("is_payer", it) }
                        },
                    )
                }
            },
        )
    }

    private fun parseProblem(status: Int, text: String): ApiProblem = try {
        val o = JSONObject(text)
        val errors = buildMap {
            o.optJSONObject("errors")?.let { map ->
                val keys = map.keys()
                while (keys.hasNext()) {
                    val k = keys.next()
                    put(k, map.optString(k))
                }
            }
        }
        val needs = o.optJSONArray("needs").toStringList()
        val matches = o.optJSONArray("matches").mapObjects { m ->
            ConflictMatch(
                kind = m.optString("kind"),
                basis = m.optString("basis"),
                student = m.optJSONObject("student")?.let(::parseStudentSummary),
                guardian = m.optJSONObject("guardian")?.let(::parseGuardianSummary),
                guardianIndex = if (m.has("guardian_index")) m.optInt("guardian_index") else null,
            )
        }
        ApiProblem(
            type = o.optString("type", "about:blank"),
            title = o.optString("title").ifBlank(unavailableTitle),
            status = o.optInt("status", status),
            code = o.optString("code", "http_$status"),
            errors = errors,
            needs = needs,
            matches = matches,
            canOverride = o.optBoolean("can_override", false),
        )
    } catch (_: Exception) {
        ApiProblem(title = unavailableTitle(), status = status, code = "http_$status")
    }

    private fun JSONObject.invite(): com.manbitna.api.InviteAccount? = optJSONObject("account")?.takeIf { it.has("state") }?.let {
    com.manbitna.api.InviteAccount(it.getString("state"), it.optString("invitation_id").ifEmpty { null }, it.optString("role").ifEmpty { null })
}

private fun parseGuardianBrief(o: JSONObject): GuardianBrief = GuardianBrief(
        guardianId = o.getString("guardian_id"),
        name = o.optString("name"),
        relationship = Relationship.fromWire(o.optNullableString("relationship")),
    )

    private fun parseStudentSummary(o: JSONObject): StudentSummary = StudentSummary(
        studentId = o.getString("student_id"),
        personId = o.getString("person_id"),
        schoolNumber = o.optString("school_number"),
        nameAr = o.optNullableString("name_ar"),
        nameLatin = o.optNullableString("name_latin"),
        status = StudentStatus.fromWire(o.optNullableString("status")) ?: StudentStatus.Enrolled,
        adultLearner = o.optBoolean("adult_learner", false),
        dateOfBirth = o.optNullableString("date_of_birth"),
        matchedVia = o.optNullableString("matched_via"),
        viaGuardian = o.optJSONObject("via_guardian")?.let(::parseGuardianBrief),
        primaryGuardian = o.optJSONObject("primary_guardian")?.let(::parseGuardianBrief),
        attention = o.optJSONArray("attention").toStringList().mapNotNull(Attention::fromWire),
        groups = o.optJSONArray("groups").toStringList(),
        insured = if (o.has("insured")) o.optBoolean("insured") else null,
        guardiansAccount = o.optJSONObject("guardians_account")?.let { a ->
            GuardiansAccount(
                a.getString("state"),
                a.optJSONArray("to_invite").mapObjects { PersonToInvite(it.getString("person_id"), it.optString("name"), it.getString("state")) },
            )
        },
    )

    private fun parseStudentPage(o: JSONObject): StudentPage = StudentPage(
        items = o.optJSONArray("items").mapObjects(::parseStudentSummary),
        nextCursor = o.optNullableString("next_cursor"),
        views = o.optJSONArray("views").mapObjects { it.getString("key") to it.getInt("count") },
        total = o.optInt("total", o.optJSONArray("items")?.length() ?: 0),
        groupChoices = o.optJSONArray("group_choices").mapObjects { it.getString("id") to it.getString("label") },
    )

    private fun parseContactInfo(o: JSONObject): ContactInfo = ContactInfo(
        phoneE164 = o.optNullableString("phone_e164"),
        phoneDisplay = o.optNullableString("phone_display"),
        phoneVerified = o.optBoolean("phone_verified", false),
        phoneVerifiedAt = o.optNullableString("phone_verified_at"),
        email = o.optNullableString("email"),
        contactLanguage = ContactLanguage.fromWire(o.optNullableString("contact_language")),
    )

    private fun parseLinkFlags(o: JSONObject): LinkFlags = LinkFlags(
        receivesAttendance = if (o.has("receives_attendance")) o.optBoolean("receives_attendance") else null,
        canSeeCharges = o.optBoolean("can_see_charges", false),
        isPayer = o.optBoolean("is_payer", false),
    )

    private fun parseVerification(o: JSONObject): VerificationInfo = VerificationInfo(
        verified = o.optBoolean("verified", false),
        verifiedAt = o.optNullableString("verified_at"),
        document = VerificationDocument.fromWire(o.optNullableString("document")),
        verifiedByName = o.optNullableString("verified_by_name"),
    )

    private fun parseScheduledChange(o: JSONObject): ScheduledChange = ScheduledChange(
        effectiveOn = o.optString("effective_on"),
        ends = o.optBoolean("ends", false),
        relationship = Relationship.fromWire(o.optNullableString("relationship")),
        priority = if (o.has("priority") && !o.isNull("priority")) o.optInt("priority") else null,
        flags = o.optJSONObject("flags")?.let(::parseLinkFlags),
    )

    private fun parseGuardianLinkView(o: JSONObject): GuardianLinkView = GuardianLinkView(
        linkId = o.getString("link_id"),
        guardianId = o.getString("guardian_id"),
        personId = o.getString("person_id"),
        nameAr = o.optNullableString("name_ar"),
        nameLatin = o.optNullableString("name_latin"),
        relationship = Relationship.fromWire(o.optNullableString("relationship")) ?: Relationship.Other,
        priority = o.optInt("priority", 1),
        startsOn = o.optString("starts_on"),
        flags = o.optJSONObject("flags")?.let(::parseLinkFlags),
        verification = o.optJSONObject("verification")?.let(::parseVerification),
        scheduledChange = o.optJSONObject("scheduled_change")?.let(::parseScheduledChange),
        contact = o.optJSONObject("contact")?.let(::parseContactInfo),
        invite = o.invite(),
    )

    private fun parseGroupEnrolment(o: JSONObject): GroupEnrolmentSummary = GroupEnrolmentSummary(
        id = o.optString("id"),
        groupId = o.optString("group_id"),
        groupLabel = o.optString("group_label"),
        programmeName = o.optString("programme_name"),
        startsOn = o.optString("starts_on"),
        endsOn = o.optNullableString("ends_on"),
        endedReason = o.optNullableString("ended_reason"),
    )

    private fun parseStudentDetail(o: JSONObject): StudentDetail = StudentDetail(
        insured = if (o.has("insured")) o.optBoolean("insured") else null,
        studentId = o.getString("student_id"),
        personId = o.getString("person_id"),
        schoolNumber = o.optString("school_number"),
        nameAr = o.optNullableString("name_ar"),
        nameLatin = o.optNullableString("name_latin"),
        status = StudentStatus.fromWire(o.optNullableString("status")) ?: StudentStatus.Enrolled,
        adultLearner = o.optBoolean("adult_learner", false),
        dateOfBirth = o.optNullableString("date_of_birth"),
        sex = Sex.fromWire(o.optNullableString("sex")),
        statusSince = o.optNullableString("status_since"),
        guardians = o.optJSONArray("guardians").mapObjects(::parseGuardianLinkView),
        account = o.optJSONObject("account")?.let {
            AccountState(membershipId = it.optNullableString("membership_id"), status = it.optString("status", "none"))
        },
        groups = o.optJSONArray("groups").mapObjects(::parseGroupEnrolment),
        permissions = o.optJSONObject("permissions")?.let {
            StudentPermissions(
                canEdit = it.optBoolean("can_edit", false),
                canViewContacts = it.optBoolean("can_view_contacts", false),
                canVerify = it.optBoolean("can_verify", false),
                canCall = it.optBoolean("can_call", false),
            )
        } ?: StudentPermissions(),
        warnings = o.optJSONArray("warnings").toStringList(),
        invitationStatus = o.optNullableString("invitation_status"),
        photo = o.optNullableString("photo"),
        invite = o.invite(),
    )

    private fun parseHistoryEvent(o: JSONObject): HistoryEvent = HistoryEvent(
        kind = o.optString("kind"),
        occurredAt = o.optString("occurred_at"),
        effectiveOn = o.optNullableString("effective_on"),
        actorName = o.optNullableString("actor_name"),
        action = o.optString("action"),
        summary = o.optString("summary"),
        reason = o.optNullableString("reason"),
    )

    private fun parseGuardianSummary(o: JSONObject): GuardianSummary = GuardianSummary(
        guardianId = o.getString("guardian_id"),
        personId = o.getString("person_id"),
        nameAr = o.optNullableString("name_ar"),
        nameLatin = o.optNullableString("name_latin"),
        childrenCount = o.optInt("children_count", 0),
        identityVerified = o.optBoolean("identity_verified", false),
        phoneDisplay = o.optNullableString("phone_display"),
        phoneVerified = if (o.has("phone_verified") && !o.isNull("phone_verified")) o.optBoolean("phone_verified") else null,
        invite = o.invite(),
        childrenNames = o.optJSONArray("children_names").toStringList(),
    )

    private fun parseGuardianDetail(o: JSONObject): GuardianDetail = GuardianDetail(
        guardianId = o.getString("guardian_id"),
        personId = o.getString("person_id"),
        nameAr = o.optNullableString("name_ar"),
        nameLatin = o.optNullableString("name_latin"),
        childrenCount = o.optInt("children_count", 0),
        identityVerified = o.optBoolean("identity_verified", false),
        phoneDisplay = o.optNullableString("phone_display"),
        phoneVerified = if (o.has("phone_verified") && !o.isNull("phone_verified")) o.optBoolean("phone_verified") else null,
        children = o.optJSONArray("children").mapObjects { c ->
            GuardianChild(
                student = parseStudentSummary(c.getJSONObject("student")),
                linkId = c.getString("link_id"),
                relationship = Relationship.fromWire(c.optNullableString("relationship")) ?: Relationship.Other,
                priority = c.optInt("priority", 1),
                startsOn = c.optString("starts_on"),
                flags = c.optJSONObject("flags")?.let(::parseLinkFlags),
                verification = c.optJSONObject("verification")?.let(::parseVerification),
                scheduledChange = c.optJSONObject("scheduled_change")?.let(::parseScheduledChange),
            )
        },
        contact = o.optJSONObject("contact")?.let(::parseContactInfo),
        identityVerification = o.optJSONObject("identity_verification")?.let(::parseVerification),
        account = o.optJSONObject("account")?.let {
            AccountState(membershipId = it.optNullableString("membership_id"), status = it.optString("status", "none"))
        },
        otherGuardiansOnNumber = o.optJSONArray("other_guardians_on_number").mapObjects(::parseGuardianBrief),
        numberHistory = o.optJSONArray("number_history").mapObjects { n ->
            NumberHistoryEntry(
                phoneMasked = n.optString("phone_masked"),
                startsOn = n.optString("starts_on"),
                endsOn = n.optNullableString("ends_on"),
                endedReason = n.optNullableString("ended_reason"),
                verified = n.optBoolean("verified", false),
            )
        },
        invite = o.invite(),
        mergedInto = o.optJSONObject("merged_into")?.let(::parseGuardianBrief),
    )

    private fun parseGuardianCandidate(o: JSONObject): GuardianCandidate = GuardianCandidate(
        personId = o.getString("person_id"),
        guardianId = o.optNullableString("guardian_id"),
        nameAr = o.optNullableString("name_ar"),
        nameLatin = o.optNullableString("name_latin"),
        roles = o.optJSONArray("roles").toStringList(),
        alreadyGuardian = o.optBoolean("already_guardian", false),
        childrenCount = o.optInt("children_count", 0),
        childrenNames = o.optJSONArray("children_names").toStringList(),
    )

    private fun parseImportBatch(o: JSONObject): ImportBatch = ImportBatch(
        batchId = o.getString("batch_id"),
        fileName = o.optString("file_name"),
        sourceFormat = o.optString("source_format"),
        dateFormat = o.optString("date_format"),
        status = o.optString("status"),
        rowsExpected = o.optInt("rows_expected", 0),
        rowsReceived = o.optInt("rows_received", 0),
        rowsReady = o.optInt("rows_ready", 0),
        rowsNeedsReview = o.optInt("rows_needs_review", 0),
        rowsError = o.optInt("rows_error", 0),
        rowsApplied = o.optInt("rows_applied", 0),
        studentsCreated = o.optInt("students_created", 0),
        guardiansCreated = o.optInt("guardians_created", 0),
        guardiansLinked = o.optInt("guardians_linked", 0),
        linksCreated = o.optInt("links_created", 0),
        rowsSkipped = o.optInt("rows_skipped", 0),
        rowsFailed = o.optInt("rows_failed", 0),
        createdByName = o.optNullableString("created_by_name"),
        createdAt = o.optNullableString("created_at"),
        confirmedAt = o.optNullableString("confirmed_at"),
        completedAt = o.optNullableString("completed_at"),
        payloadPurged = o.optBoolean("payload_purged", false),
    )

    private fun parseImportRow(o: JSONObject): ImportRow = ImportRow(
        rowNo = o.optInt("row_no", 0),
        status = o.optString("status"),
        studentName = o.optNullableString("student_name"),
        issues = o.optJSONArray("issues").mapObjects { i ->
            val rel = i.optJSONObject("related")
            ImportIssue(
                code = i.optString("code"),
                severity = i.optString("severity"),
                field = i.optNullableString("field"),
                message = i.optString("message"),
                relatedRowNo = rel?.takeIf { it.has("row_no") && !it.isNull("row_no") }?.optInt("row_no"),
                relatedStudentId = rel?.optNullableString("student_id"),
                relatedGuardianId = rel?.optNullableString("guardian_id"),
            )
        },
        decision = o.optNullableString("decision"),
        outcome = o.optString("outcome", "pending"),
        studentId = o.optNullableString("student_id"),
    )

    private fun parseChildProfile(o: JSONObject): ChildProfile = ChildProfile(
        studentId = o.getString("student_id"),
        nameAr = o.optNullableString("name_ar"),
        nameLatin = o.optNullableString("name_latin"),
        schoolNumber = o.optString("school_number"),
        dateOfBirth = o.optNullableString("date_of_birth"),
        sex = Sex.fromWire(o.optNullableString("sex")),
        status = StudentStatus.fromWire(o.optNullableString("status")) ?: StudentStatus.Enrolled,
        relationship = Relationship.fromWire(o.optNullableString("relationship")),
        groups = o.optJSONArray("groups").mapObjects(::parseGroupEnrolment),
        photo = o.optNullableString("photo"),
    )

    private fun JSONObject.optNullableString(key: String): String? =
        if (has(key) && !isNull(key)) optString(key) else null

    private fun JSONArray?.toStringList(): List<String> {
        if (this == null) return emptyList()
        return List(length()) { optString(it) }
    }

    private fun <T> JSONArray?.mapObjects(mapper: (JSONObject) -> T): List<T> {
        if (this == null) return emptyList()
        return List(length()) { mapper(getJSONObject(it)) }
    }
}
