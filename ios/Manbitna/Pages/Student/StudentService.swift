import Foundation
import HTTPTypes
import OpenAPIRuntime
import OpenAPIURLSession
import Students002

/// The generated 002 schemas, under one short name for the student, guardian and import screens.
typealias StudentSchemas = Students002.Components.Schemas

/// A 409 with advisory findings (002 `ConfirmationRequired`): nothing was written; the same request goes
/// again with `confirmations` for what `needs` names. The shared middleware drops these two fields from
/// the problem, so the student client keeps them.
struct StudentAdvisory: Error, Sendable {
    var problem: APIProblem
    var needs: [String]
    var matches: [StudentSchemas.ConflictMatch]
}

private struct StudentAdvisoryBody: Decodable {
    var needs: [String]?
    var matches: [StudentSchemas.ConflictMatch]?
}

/// Sits inside `ManbitnaMiddleware` and turns a 409 into `StudentAdvisory` before the shared problem
/// handling sees it; every other status passes through untouched.
struct StudentAdvisoryMiddleware: ClientMiddleware {
    func intercept(
        _ request: HTTPRequest, body: HTTPBody?, baseURL: URL, operationID: String,
        next: @Sendable (HTTPRequest, HTTPBody?, URL) async throws -> (HTTPResponse, HTTPBody?)
    ) async throws -> (HTTPResponse, HTTPBody?) {
        let (response, responseBody) = try await next(request, body, baseURL)
        guard response.status.code == 409, let responseBody else { return (response, responseBody) }
        let data = try await Data(collecting: responseBody, upTo: 64 * 1024)
        if var problem = try? JSONDecoder().decode(APIProblem.self, from: data) {
            problem.status = 409
            let extra = try? JSONDecoder().decode(StudentAdvisoryBody.self, from: data)
            throw StudentAdvisory(problem: problem, needs: extra?.needs ?? [], matches: extra?.matches ?? [])
        }
        return (response, HTTPBody(data))
    }
}

/// Why a student, guardian or import request failed, in the one shape the screens read: the school's
/// problem (with its field errors), or no usable answer. A 409 also carries `needs` and `matches`.
struct StudentFailure: Error, Sendable, Equatable {
    var api: APIError
    var needs: [String] = []
    var matches: [StudentSchemas.ConflictMatch] = []
    /// The request was cancelled by the screen itself (a newer search, leaving the page): not an error.
    var cancelled = false

    init(_ error: any Error) {
        var inner = error
        while let client = inner as? ClientError { inner = client.underlyingError }
        if let advisory = inner as? StudentAdvisory {
            api = .problem(advisory.problem)
            needs = advisory.needs
            matches = advisory.matches
        } else {
            cancelled = inner is CancellationError || (inner as? URLError)?.code == .cancelled
            api = APIError.from(inner)
        }
    }

    init(api: APIError) {
        self.api = api
    }

    var problem: APIProblem? {
        if case .problem(let problem) = api { problem } else { nil }
    }

    var code: String? { problem?.code }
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
    func cancelImport(_ batchId: String) async throws(StudentFailure) -> StudentSchemas.ImportBatch
}

/// The 002 operations of one school membership as the screens use them (port of Android `StudentsApi`).
/// Own client rather than `AppModel.api.students`, so a 409 keeps its advisory body (`StudentAdvisory`);
/// same base URL, credentials and shared problem handling.
struct StudentsService: Sendable, StudentImportService {
    let client: Students002.Client
    let membershipId: String

    init(client: Students002.Client, membershipId: String) {
        self.client = client
        self.membershipId = membershipId
    }

    /// One session for every student screen: 10 s to connect and 20 s per request, as Android.
    private static let session: URLSession = {
        let configuration = URLSessionConfiguration.ephemeral
        configuration.timeoutIntervalForRequest = 20
        configuration.timeoutIntervalForResource = 60
        configuration.waitsForConnectivity = false
        configuration.httpCookieStorage = nil
        configuration.urlCache = nil
        return URLSession(configuration: configuration)
    }()

    @MainActor
    static func live(_ app: AppModel, membershipId: String) -> StudentsService {
        let client = Students002.Client(
            serverURL: API.configuredBaseURL,
            configuration: Configuration(dateTranscoder: LenientISO8601()),
            transport: URLSessionTransport(configuration: .init(session: session)),
            middlewares: [ManbitnaMiddleware(credentials: app.credentials), StudentAdvisoryMiddleware()]
        )
        return StudentsService(client: client, membershipId: membershipId)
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
                schoolNumber: s.schoolNumber, enrolledOn: s.enrolledOn, adultLearner: s.adultLearner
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
