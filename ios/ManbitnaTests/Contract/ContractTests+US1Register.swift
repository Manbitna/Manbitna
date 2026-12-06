import Foundation
import OpenAPIRuntime
import OpenAPIURLSession
import Testing
import Attendance004
@testable import Manbitna

/// US1 (T041): every 004 operation the teacher's register journey calls (`Pages/Register`,
/// `Offline/SyncEngine.swift`): the list of registers, one register, the sync protocol, a correction and a
/// pupil's history. Writes go to the teacher's own demo copy and only change the one register this suite
/// takes, so no other test depends on it.
extension ContractTests {
    // MARK: US1 teacher registers (004)

    @Test func registersAreListedAndOpened() async throws {
        let teacher = try await ContractHarness.shared.demo(.teacher)
        let listing = try await read("listMyRegisters") {
            try await teacher.api.attendance.listMyRegisters(
                path: .init(membershipId: teacher.membershipId),
                query: .init(from: Self.isoDay(offset: -6), to: Self.isoDay(offset: 1))
            ).ok.body.json
        }
        let item = try #require(listing.items.first { !$0.canWrite }, "a submitted register to open")
        let register = try await read("getRegister") {
            try await teacher.api.attendance.getRegister(
                path: .init(membershipId: teacher.membershipId, sessionId: item.session.id)
            ).ok.body.json
        }
        #expect(register.session.id == item.session.id)
        #expect(register.roster.count == item.rosterSize, "the list and the register agree on the roster")
        #expect(register.labels.present.isEmpty == false)
    }

    @Test func pupilAttendanceAcrossRegisters() async throws {
        let teacher = try await ContractHarness.shared.demo(.teacher)
        let listing = try await read("listMyRegisters(pupil)") {
            try await teacher.api.attendance.listMyRegisters(
                path: .init(membershipId: teacher.membershipId),
                query: .init(from: Self.isoDay(offset: -6), to: Self.isoDay(offset: 1))
            ).ok.body.json
        }
        let item = try #require(listing.items.first)
        let register = try await read("getRegister(pupil)") {
            try await teacher.api.attendance.getRegister(
                path: .init(membershipId: teacher.membershipId, sessionId: item.session.id)
            ).ok.body.json
        }
        let pupil = try #require(register.roster.first)
        let history = try await read("getStudentAttendance") {
            try await teacher.api.attendance.getStudentAttendance(
                path: .init(membershipId: teacher.membershipId, studentId: pupil.studentId)
            ).ok.body.json
        }
        #expect(history.student.id == pupil.studentId)
        #expect(!history.entries.isEmpty, "the demo school has released days for its pupils")
    }

    /// The guardian call list on the pupil's page is read by people with `contact_visibility` (the
    /// office), not by the teacher: the school answers `403` to the teacher.
    @Test func pupilContactAttempts() async throws {
        let director = try await ContractHarness.shared.demo(.director)
        let absent = try await read("listAbsentPupils(register)") {
            try await director.api.attendance.listAbsentPupils(path: .init(membershipId: director.membershipId)).ok.body.json
        }
        let pupil = try #require(absent.items.first)
        _ = try await read("listContactAttempts(register)") {
            try await director.api.attendance.listContactAttempts(
                path: .init(membershipId: director.membershipId, studentId: pupil.student.id)
            ).ok.body.json
        }
    }

    /// The offline protocol (004 R3, 015 FR-024): marks, a replay of the same batch, the submission, then a
    /// correction of the submitted register, through the app's own request builder and date format.
    @Test func registerSyncSubmitsOnceAndCorrects() async throws {
        let teacher = try await ContractHarness.shared.demo(.teacher)
        let client = Self.syncClient(token: teacher.token)
        let membershipId = teacher.membershipId
        let listing = try await read("listMyRegisters(sync)") {
            try await teacher.api.attendance.listMyRegisters(
                path: .init(membershipId: membershipId),
                query: .init(from: Self.isoDay(offset: -6), to: Self.isoDay(offset: 1))
            ).ok.body.json
        }
        let item = try #require(listing.items.first { $0.canWrite && $0.status == .untouched }, "an untouched register")
        let sessionId = item.session.id
        let opened = try await read("getRegister(sync)") {
            try await client.getRegister(path: .init(membershipId: membershipId, sessionId: sessionId)).ok.body.json
        }

        let markedAt = Date()
        let ops = opened.roster.enumerated().map { index, pupil in
            MarkOp(
                opId: UUIDv7.string(), studentId: pupil.studentId,
                mark: index == 0 ? .absent : .present, markedAt: WireTime.string(markedAt)
            )
        }
        let marks = SyncBody(batchId: UUIDv7.string(), baseRevision: opened.revision, ops: ops, submit: nil)
        let first = try await read("syncRegister(marks)") {
            try await client.syncRegister(
                path: .init(membershipId: membershipId, sessionId: sessionId),
                body: .json(try LiveRegisterAPI.request(marks))
            ).ok.body.json
        }
        #expect(Set(first.applied) == Set(ops.map(\.opId)), "every mark is applied once")
        #expect(first.replayed == false)
        #expect(first.register.status != .submitted)

        // A lost answer is retried with the same sealed body: the school answers it as a replay.
        let replay = try await read("syncRegister(replay)") {
            try await client.syncRegister(
                path: .init(membershipId: membershipId, sessionId: sessionId),
                body: .json(try LiveRegisterAPI.request(marks))
            ).ok.body.json
        }
        #expect(replay.replayed, "the same batch is never applied twice")

        let submit = SyncBody(
            batchId: UUIDv7.string(), baseRevision: first.register.revision, ops: [],
            submit: SubmitIntent(
                submittedAt: WireTime.string(Date()), studentIds: opened.roster.map(\.studentId), lateReason: "contract test"
            )
        )
        let submitted = try await read("syncRegister(submit)") {
            try await client.syncRegister(
                path: .init(membershipId: membershipId, sessionId: sessionId),
                body: .json(try LiveRegisterAPI.request(submit))
            ).ok.body.json
        }
        #expect(submitted.register.status == .submitted)
        #expect(submitted.conflicts.isEmpty)

        let after = try await read("getRegister(submitted)") {
            try await teacher.api.attendance.getRegister(path: .init(membershipId: membershipId, sessionId: sessionId)).ok.body.json
        }
        #expect(after.status == .submitted)
        #expect(after.roster.first?.mark == .absent)

        let pupil = try #require(after.roster.first)
        let correction = Attendance004.Components.Schemas.CorrectionRequest(
            batchId: UUIDv7.string(),
            corrections: [.init(
                opId: UUIDv7.string(), studentId: pupil.studentId, fromMark: .absent, toMark: .late,
                reason: "contract test", markedAt: Date()
            )]
        )
        let corrected = try await read("correctRegister") {
            try await teacher.api.attendance.correctRegister(
                path: .init(membershipId: membershipId, sessionId: sessionId), body: .json(correction)
            ).ok.body.json
        }
        #expect(corrected.rejected.isEmpty, "the correction window is open for the register just sent")
        #expect(corrected.applied.first?.effectiveMark == .late)
    }

    /// The generated 004 client as the sync engine builds it: the app's middleware and its millisecond
    /// instants (`RegisterDates`). The app's request limit suits a phone; a loaded runner needs longer.
    static func syncClient(token: String) -> Attendance004.Client {
        let configuration = URLSessionConfiguration.ephemeral
        configuration.timeoutIntervalForRequest = 120
        configuration.httpCookieStorage = nil
        configuration.urlCache = nil
        return Attendance004.Client(
            serverURL: ContractServer.baseURL!,
            configuration: Configuration(dateTranscoder: RegisterDates()),
            transport: URLSessionTransport(configuration: .init(session: URLSession(configuration: configuration))),
            middlewares: [ManbitnaMiddleware(credentials: StaticCredentials(token: token))]
        )
    }
}
