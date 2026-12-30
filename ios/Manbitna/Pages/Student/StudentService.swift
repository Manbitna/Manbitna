import Foundation
import OpenAPIRuntime
import Students002

/// The generated 002 schemas, under one short name for the student, guardian and import screens.
typealias StudentSchemas = Students002.Components.Schemas

/// Why a student, guardian or import request failed, in the one shape the screens read: the school's
/// problem (with its field errors), or no usable answer. A 409 also carries `needs` and `matches`, read
/// from the problem.
struct StudentFailure: Error, Sendable, Equatable {
    var api: APIError
    var needs: [String] = []
    var matches: [StudentSchemas.ConflictMatch] = []
    /// The request was cancelled by the screen itself (a newer search, leaving the page): not an error.
    var cancelled = false

    init(_ error: any Error) {
        var inner = error
        while let client = inner as? ClientError { inner = client.underlyingError }
        cancelled = inner is CancellationError || (inner as? URLError)?.code == .cancelled
        api = APIError.from(inner)
        if case .problem(let problem) = api {
            needs = problem.needs ?? []
            matches = problem.matches ?? []
        }
    }

    init(api: APIError) {
        self.api = api
    }

    var problem: APIProblem? {
        if case .problem(let problem) = api { problem } else { nil }
    }

    var code: String? { problem?.code }
    /// No answer came back: the school may have done what was asked.
    var unanswered: Bool { if case .transport = api { true } else { false } }
    var fieldErrors: [String: String] { problem?.errors ?? [:] }

    /// The school's own sentence when it sent one, else what went wrong with the connection.
    func message(_ l10n: L10n) -> String {
        switch api {
        case .problem(let problem):
            let title = problem.title.trimmingCharacters(in: .whitespacesAndNewlines)
            if !title.isEmpty { return title }
            return problem.isRetryable ? l10n.t("offline-issue-server") : l10n.t("server-error-title")
        case .transport(.offline): return l10n.t("offline-issue-offline")
        case .transport(.timeout): return l10n.t("offline-issue-timeout")
        case .transport(.unrecognized): return l10n.t("offline-issue-unrecognized")
        case .unauthenticated: return l10n.t("server-error-title")
        }
    }
}

/// What the import wizard needs from the school (its model is tested with a stand-in).
protocol StudentImportService: Sendable {
    func listImports() async throws(StudentFailure) -> [StudentSchemas.ImportBatch]
    func createImport(_ body: StudentSchemas.ImportBatchCreate) async throws(StudentFailure) -> StudentSchemas.ImportBatch
    func getImport(_ batchId: String) async throws(StudentFailure) -> StudentSchemas.ImportBatch
    func uploadChunk(batchId: String, index: Int, rows: [CanonicalImportRow]) async throws(StudentFailure) -> StudentSchemas.ImportBatch
    func analyseImport(_ batchId: String) async throws(StudentFailure) -> StudentSchemas.ImportBatch
    func listImportRows(batchId: String, filter: String, cursor: String?) async throws(StudentFailure) -> StudentSchemas.ImportRowPage
    func decideImportRow(batchId: String, rowNo: Int, decision: String) async throws(StudentFailure) -> StudentSchemas.ImportBatch
    func confirmImport(batchId: String, skipErrors: Bool) async throws(StudentFailure) -> StudentSchemas.ImportBatch
    func applyImportChunk(_ batchId: String) async throws(StudentFailure) -> StudentSchemas.ImportBatch
    /// The rows confirming would not create, as CSV (FR-031).
    func importLeftOut(_ batchId: String) async throws(StudentFailure) -> Data
    func cancelImport(_ batchId: String) async throws(StudentFailure) -> StudentSchemas.ImportBatch
}

/// What enrolling and adding a guardian need from the school (their models are tested with a stand-in).
protocol EnrolmentService: Sendable {
    func listStudents(
        query: String?, statuses: [StudentSchemas.StudentStatus], attention: StudentSchemas.Attention?, cursor: String?, limit: Int
    ) async throws(StudentFailure) -> StudentSchemas.StudentPage
    func guardianCandidates(query: String) async throws(StudentFailure) -> [StudentSchemas.GuardianCandidate]
    func createStudent(_ body: StudentSchemas.StudentCreate) async throws(StudentFailure) -> StudentSchemas.StudentDetail
    func attachGuardian(_ studentId: String, _ body: StudentSchemas.GuardianAttach) async throws(StudentFailure) -> StudentSchemas.StudentDetail
    func getStudent(_ studentId: String) async throws(StudentFailure) -> StudentSchemas.StudentDetail
}

/// The 002 operations of one school membership as the screens use them (port of Android `StudentsApi`).
/// The shared `API.students` client carries the 409 advisory body in `APIProblem.needs` and `matches`.
struct StudentsService: Sendable, StudentImportService, GuardianMergeService, EnrolmentService {
    let client: Students002.Client
    let membershipId: String

    init(client: Students002.Client, membershipId: String) {
        self.client = client
        self.membershipId = membershipId
    }

    @MainActor
    static func live(_ app: AppModel, membershipId: String) -> StudentsService {
        StudentsService(client: app.api.students, membershipId: membershipId)
    }

    private func call<T: Sendable>(_ body: @Sendable () async throws -> T) async throws(StudentFailure) -> T {
        do { return try await body() } catch { throw StudentFailure(error) }
    }

    // MARK: Students

    func listStudents(
        query: String?, statuses: [StudentSchemas.StudentStatus], attention: StudentSchemas.Attention?,
        cursor: String?, limit: Int = 25
    ) async throws(StudentFailure) -> StudentSchemas.StudentPage {
        let (client, id) = (client, membershipId)
        return try await call {
            try await client.listStudents(
                path: .init(membershipId: id),
                query: .init(q: query, status: statuses.isEmpty ? nil : statuses, attention: attention, cursor: cursor, limit: limit)
            ).ok.body.json
        }
    }

    /// The list of the data view (046): `view`, `q`, `group`, `guardian`, `attention`, `sort`.
    func listDirectory(_ q: [String: String], cursor: String?, limit: Int = 25) async throws(StudentFailure) -> StudentSchemas.StudentPage {
        let (client, id) = (client, membershipId)
        return try await call {
            try await client.listStudents(
                path: .init(membershipId: id),
                query: .init(
                    q: q["q"], attention: q["attention"].flatMap { .init(rawValue: $0) }, view: q["view"].flatMap { .init(rawValue: $0) },
                    group: q["group"], _import: q["import"], guardian: q["guardian"].flatMap { .init(rawValue: $0) }, sort: q["sort"].flatMap { .init(rawValue: $0) },
                    cursor: cursor, limit: limit
                )
            ).ok.body.json
        }
    }

    /// The selection print (046 FR-023), or the cards of the selected pupils (FR-025).
    func printSelection(_ state: MbDataViewState, cards: Bool) async throws(APIError) -> Data {
        let (client, id) = (client, membershipId)
        let body = StudentSchemas.StudentPrint(
            view: state.view, q: state.q.isEmpty ? nil : state.q, sort: state.sort,
            title: state.title.isEmpty ? nil : state.title,
            columns: state.columns.isEmpty ? nil : state.columns,
            filters: .init(additionalProperties: state.filters), ids: Array(state.ids), all: state.all
        )
        return try await API.run {
            let pdf = cards
                ? try await client.printStudentCards(path: .init(membershipId: id), body: .json(body)).ok.body.pdf
                : try await client.printStudentSelection(path: .init(membershipId: id), body: .json(body)).ok.body.pdf
            return try await Data(collecting: pdf, upTo: 16 << 20)
        }
    }

    func getStudent(_ studentId: String) async throws(StudentFailure) -> StudentSchemas.StudentDetail {
        let (client, id) = (client, membershipId)
        return try await call {
            try await client.getStudent(path: .init(membershipId: id, studentId: studentId)).ok.body.json
        }
    }

    func createStudent(_ body: StudentSchemas.StudentCreate) async throws(StudentFailure) -> StudentSchemas.StudentDetail {
        let (client, id) = (client, membershipId)
        return try await call {
            try await client.createStudent(path: .init(membershipId: id), body: .json(body)).created.body.json
        }
    }

    func updateStudent(_ studentId: String, _ body: StudentSchemas.StudentUpdate) async throws(StudentFailure) -> StudentSchemas.StudentDetail {
        let (client, id) = (client, membershipId)
        return try await call {
            try await client.updateStudent(path: .init(membershipId: id, studentId: studentId), body: .json(body)).ok.body.json
        }
    }

    func changeStatus(_ studentId: String, _ body: StudentSchemas.StatusChange) async throws(StudentFailure) -> StudentSchemas.StudentDetail {
        let (client, id) = (client, membershipId)
        return try await call {
            try await client.changeStudentStatus(path: .init(membershipId: id, studentId: studentId), body: .json(body)).ok.body.json
        }
    }

    func history(_ studentId: String, cursor: String?) async throws(StudentFailure) -> StudentSchemas.HistoryPage {
        let (client, id) = (client, membershipId)
        return try await call {
            try await client.listStudentHistory(
                path: .init(membershipId: id, studentId: studentId), query: .init(cursor: cursor, limit: 25)
            ).ok.body.json
        }
    }

    // MARK: Links and guardians

    func attachGuardian(_ studentId: String, _ body: StudentSchemas.GuardianAttach) async throws(StudentFailure) -> StudentSchemas.StudentDetail {
        let (client, id) = (client, membershipId)
        return try await call {
            try await client.attachGuardian(path: .init(membershipId: id, studentId: studentId), body: .json(body)).created.body.json
        }
    }

    func changeLink(_ studentId: String, guardianId: String, _ body: StudentSchemas.LinkChange) async throws(StudentFailure) -> StudentSchemas.StudentDetail {
        let (client, id) = (client, membershipId)
        return try await call {
            try await client.changeGuardianLink(
                path: .init(membershipId: id, studentId: studentId, guardianId: guardianId), body: .json(body)
            ).ok.body.json
        }
    }

    func endLink(_ studentId: String, guardianId: String, _ body: StudentSchemas.LinkEnd) async throws(StudentFailure) -> StudentSchemas.StudentDetail {
        let (client, id) = (client, membershipId)
        return try await call {
            try await client.endGuardianLink(
                path: .init(membershipId: id, studentId: studentId, guardianId: guardianId), body: .json(body)
            ).ok.body.json
        }
    }

    func reorderLinks(_ studentId: String, guardianIds: [String]) async throws(StudentFailure) -> StudentSchemas.StudentDetail {
        let (client, id) = (client, membershipId)
        return try await call {
            try await client.reorderGuardianLinks(
                path: .init(membershipId: id, studentId: studentId), body: .json(.init(guardianIds: guardianIds))
            ).ok.body.json
        }
    }

    func listGuardians(query: String?, cursor: String?) async throws(StudentFailure) -> StudentSchemas.GuardianPage {
        let (client, id) = (client, membershipId)
        return try await call {
            try await client.listGuardians(path: .init(membershipId: id), query: .init(q: query, cursor: cursor, limit: 25)).ok.body.json
        }
    }

    /// The guardians of the data view (046): `view`, `q`, `sort`.
    func listGuardianDirectory(_ q: [String: String], cursor: String?) async throws(StudentFailure) -> StudentSchemas.GuardianPage {
        let (client, id) = (client, membershipId)
        return try await call {
            try await client.listGuardians(
                path: .init(membershipId: id),
                query: .init(
                    q: q["q"], cursor: cursor, limit: 25,
                    view: q["view"].flatMap { .init(rawValue: $0) }, sort: q["sort"].flatMap { .init(rawValue: $0) }
                )
            ).ok.body.json
        }
    }

    func printGuardians(_ state: MbDataViewState) async throws(APIError) -> Data {
        let (client, id) = (client, membershipId)
        let body = StudentSchemas.ListPrint(
            view: state.view, q: state.q.isEmpty ? nil : state.q, sort: state.sort,
            title: state.title.isEmpty ? nil : state.title,
            filters: .init(additionalProperties: state.filters), ids: Array(state.ids), all: state.all
        )
        return try await API.run {
            let pdf = try await client.printGuardians(path: .init(membershipId: id), body: .json(body)).ok.body.pdf
            return try await Data(collecting: pdf, upTo: 16 << 20)
        }
    }

    func getGuardian(_ guardianId: String) async throws(StudentFailure) -> StudentSchemas.GuardianDetail {
        let (client, id) = (client, membershipId)
        return try await call {
            try await client.getGuardian(path: .init(membershipId: id, guardianId: guardianId)).ok.body.json
        }
    }

    func guardianCandidates(query: String) async throws(StudentFailure) -> [StudentSchemas.GuardianCandidate] {
        let (client, id) = (client, membershipId)
        return try await call {
            try await client.listGuardianCandidates(path: .init(membershipId: id), query: .init(q: query)).ok.body.json
        }
    }

    func changeNumber(_ guardianId: String, _ body: StudentSchemas.NumberChange) async throws(StudentFailure) -> StudentSchemas.GuardianDetail {
        let (client, id) = (client, membershipId)
        return try await call {
            try await client.changeGuardianNumber(path: .init(membershipId: id, guardianId: guardianId), body: .json(body)).ok.body.json
        }
    }

    func verifyGuardian(_ guardianId: String, _ body: StudentSchemas.GuardianVerify) async throws(StudentFailure) -> StudentSchemas.GuardianDetail {
        let (client, id) = (client, membershipId)
        return try await call {
            try await client.verifyGuardian(path: .init(membershipId: id, guardianId: guardianId), body: .json(body)).ok.body.json
        }
    }

    func reviewMerge(_ guardianId: String, into: String) async throws(StudentFailure) -> StudentSchemas.GuardianMergeReview {
        let (client, id) = (client, membershipId)
        return try await call {
            try await client.reviewGuardianMerge(path: .init(membershipId: id, guardianId: guardianId), query: .init(into: into)).ok.body.json
        }
    }

    func merge(_ guardianId: String, _ body: StudentSchemas.GuardianMerge) async throws(StudentFailure) -> StudentSchemas.GuardianDetail {
        let (client, id) = (client, membershipId)
        return try await call {
            try await client.mergeGuardian(path: .init(membershipId: id, guardianId: guardianId), body: .json(body)).ok.body.json
        }
    }

    // MARK: Duplicates

    func listDuplicates(cursor: String?) async throws(StudentFailure) -> StudentSchemas.DuplicatePage {
        let (client, id) = (client, membershipId)
        return try await call {
            try await client.listStudentDuplicates(path: .init(membershipId: id), query: .init(cursor: cursor, limit: 25)).ok.body.json
        }
    }

    func resolveDuplicate(_ body: StudentSchemas.DuplicateResolve) async throws(StudentFailure) {
        let (client, id) = (client, membershipId)
        _ = try await call {
            try await client.resolveStudentDuplicate(path: .init(membershipId: id), body: .json(body)).noContent
        }
    }

    // MARK: Imports

    func listImports() async throws(StudentFailure) -> [StudentSchemas.ImportBatch] {
        let (client, id) = (client, membershipId)
        return try await call {
            try await client.listStudentImports(path: .init(membershipId: id)).ok.body.json.items
        }
    }

    func createImport(_ body: StudentSchemas.ImportBatchCreate) async throws(StudentFailure) -> StudentSchemas.ImportBatch {
        let (client, id) = (client, membershipId)
        return try await call {
            try await client.createStudentImport(path: .init(membershipId: id), body: .json(body)).created.body.json
        }
    }

    func getImport(_ batchId: String) async throws(StudentFailure) -> StudentSchemas.ImportBatch {
        let (client, id) = (client, membershipId)
        return try await call {
            try await client.getStudentImport(path: .init(membershipId: id, batchId: batchId)).ok.body.json
        }
    }

    func uploadChunk(batchId: String, index: Int, rows: [CanonicalImportRow]) async throws(StudentFailure) -> StudentSchemas.ImportBatch {
        let (client, id) = (client, membershipId)
        let chunk = StudentSchemas.ImportChunk(rows: rows.map(StudentImportRows.input))
        return try await call {
            try await client.putStudentImportChunk(
                path: .init(membershipId: id, batchId: batchId, chunkIndex: index), body: .json(chunk)
            ).ok.body.json
        }
    }

    func analyseImport(_ batchId: String) async throws(StudentFailure) -> StudentSchemas.ImportBatch {
        let (client, id) = (client, membershipId)
        return try await call {
            try await client.analyseStudentImport(path: .init(membershipId: id, batchId: batchId)).ok.body.json
        }
    }

    func listImportRows(batchId: String, filter: String, cursor: String?) async throws(StudentFailure) -> StudentSchemas.ImportRowPage {
        let (client, id) = (client, membershipId)
        return try await call {
            try await client.listStudentImportRows(
                path: .init(membershipId: id, batchId: batchId),
                query: .init(filter: .init(rawValue: filter), cursor: cursor, limit: 50)
            ).ok.body.json
        }
    }

    func decideImportRow(batchId: String, rowNo: Int, decision: String) async throws(StudentFailure) -> StudentSchemas.ImportBatch {
        let (client, id) = (client, membershipId)
        guard let value = StudentSchemas.ImportDecisions.DecisionsPayloadPayload.DecisionPayload(rawValue: decision) else {
            throw StudentFailure(api: .transport(.unrecognized))
        }
        let body = StudentSchemas.ImportDecisions(decisions: [.init(rowNo: rowNo, decision: value)])
        return try await call {
            try await client.decideStudentImportRows(path: .init(membershipId: id, batchId: batchId), body: .json(body)).ok.body.json
        }
    }

    func confirmImport(batchId: String, skipErrors: Bool) async throws(StudentFailure) -> StudentSchemas.ImportBatch {
        let (client, id) = (client, membershipId)
        return try await call {
            try await client.confirmStudentImport(
                path: .init(membershipId: id, batchId: batchId), body: .json(.init(skipErrors: skipErrors))
            ).ok.body.json
        }
    }

    func applyImportChunk(_ batchId: String) async throws(StudentFailure) -> StudentSchemas.ImportBatch {
        let (client, id) = (client, membershipId)
        return try await call {
            try await client.applyStudentImport(path: .init(membershipId: id, batchId: batchId)).ok.body.json
        }
    }

    func importLeftOut(_ batchId: String) async throws(StudentFailure) -> Data {
        let (client, id) = (client, membershipId)
        return try await call {
            let csv = try await client.downloadImportLeftOut(path: .init(membershipId: id, batchId: batchId)).ok.body.csv
            return try await Data(collecting: csv, upTo: 4 << 20)
        }
    }

    func cancelImport(_ batchId: String) async throws(StudentFailure) -> StudentSchemas.ImportBatch {
        let (client, id) = (client, membershipId)
        return try await call {
            try await client.cancelStudentImport(path: .init(membershipId: id, batchId: batchId)).ok.body.json
        }
    }
}

/// The canonical rows the readers produce, as the generated `ImportRowInput`.
enum StudentImportRows {
    static func input(_ row: CanonicalImportRow) -> StudentSchemas.ImportRowInput {
        let s = row.student
        return .init(
            rowNo: row.rowNo,
            student: .init(
                nameAr: s.nameAr, nameLatin: s.nameLatin, dateOfBirth: s.dateOfBirth, sex: s.sex,
                schoolNumber: s.schoolNumber, enrolledOn: s.enrolledOn, adultLearner: s.adultLearner, group: s.group
            ),
            guardians: row.guardians.map {
                .init(
                    nameAr: $0.nameAr, nameLatin: $0.nameLatin, relationship: $0.relationship, phone: $0.phone,
                    email: $0.email, priority: $0.priority, receivesAttendance: $0.receivesAttendance,
                    canSeeCharges: $0.canSeeCharges, isPayer: $0.isPayer
                )
            }
        )
    }
}
