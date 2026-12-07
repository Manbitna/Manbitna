import Foundation
import OpenAPIRuntime
import Testing
import Students002
@testable import Manbitna

private typealias Wire = Students002.Components.Schemas

/// US3 (T071), students: every 002 operation the student, guardian, duplicate and import pages call
/// (`Pages/Student`; parity P20 to P23, P40 for the record read). The writes create their own pupils and
/// guardians in the director's demo copy, so no other test depends on them. A demo school imports only
/// its sample rosters (010 FR-013): the import runs the real sample file through the app's own reader and
/// mapper, so the rows are what the app would upload.
extension ContractTests {
    private static func phone() -> String {
        "+2135\(Int.random(in: 10_000_000...99_999_999))"
    }

    private static func newPupil(_ name: String, born: String = "2015-03-04", guardian: Bool = true) -> Wire.StudentCreate {
        .init(
            nameAr: name, sex: .male, dateOfBirth: born, status: guardian ? .enrolled : .applicant,
            enrolledOn: guardian ? isoDay(offset: -5) : nil,
            guardians: guardian ? [.init(
                newGuardian: .init(nameAr: "ولي \(name)", phone: phone()),
                link: .init(relationship: .father, priority: 1, receivesAttendance: true, canSeeCharges: true, isPayer: true)
            )] : nil
        )
    }

    // MARK: US3 students (002)

    @Test func directorEnrolsAndEditsAPupil() async throws {
        let director = try await ContractHarness.shared.demo(.director)
        let membershipId = director.membershipId
        let created = try await read("createStudent") {
            try await director.api.students.createStudent(
                path: .init(membershipId: membershipId), body: .json(Self.newPupil("تلميذ العقد"))
            ).created.body.json
        }
        let studentId = created.value1.studentId
        #expect(created.guardians.count == 1)

        let detail = try await read("getStudent") {
            try await director.api.students.getStudent(path: .init(membershipId: membershipId, studentId: studentId)).ok.body.json
        }
        #expect(detail.permissions.canEdit)
        let page = try await read("listStudents(search)") {
            try await director.api.students.listStudents(
                path: .init(membershipId: membershipId), query: .init(q: "تلميذ العقد", status: [.enrolled], limit: 25)
            ).ok.body.json
        }
        #expect(page.items.contains { $0.studentId == studentId })
        let updated = try await read("updateStudent") {
            try await director.api.students.updateStudent(
                path: .init(membershipId: membershipId, studentId: studentId),
                body: .json(.init(nameLatin: try OpenAPIValueContainer(unvalidatedValue: "Contract Pupil"), reason: "contract test"))
            ).ok.body.json
        }
        #expect(updated.value1.nameLatin == "Contract Pupil")
        let history = try await read("listStudentHistory") {
            try await director.api.students.listStudentHistory(
                path: .init(membershipId: membershipId, studentId: studentId), query: .init(limit: 25)
            ).ok.body.json
        }
        #expect(!history.items.isEmpty)
        let withdrawn = try await read("changeStudentStatus") {
            try await director.api.students.changeStudentStatus(
                path: .init(membershipId: membershipId, studentId: studentId),
                body: .json(.init(to: .withdrawn, effectiveOn: Self.isoDay(), reason: "contract test"))
            ).ok.body.json
        }
        #expect(withdrawn.value1.status == .withdrawn)
    }

    @Test func directorLinksVerifiesAndEndsAGuardian() async throws {
        let director = try await ContractHarness.shared.demo(.director)
        let membershipId = director.membershipId
        let pupil = try await read("createStudent(guardians)") {
            try await director.api.students.createStudent(
                path: .init(membershipId: membershipId), body: .json(Self.newPupil("تلميذ الأوصياء"))
            ).created.body.json
        }
        let studentId = pupil.value1.studentId
        let first = try #require(pupil.guardians.first).guardianId

        let attached = try await read("attachGuardian") {
            try await director.api.students.attachGuardian(
                path: .init(membershipId: membershipId, studentId: studentId),
                body: .json(.init(
                    newGuardian: .init(nameAr: "ولية تلميذ الأوصياء", phone: Self.phone()), link: .init(relationship: .mother)
                ))
            ).created.body.json
        }
        let second = try #require(attached.guardians.first { $0.guardianId != first }).guardianId
        _ = try await read("changeGuardianLink") {
            try await director.api.students.changeGuardianLink(
                path: .init(membershipId: membershipId, studentId: studentId, guardianId: second),
                body: .json(.init(effectiveOn: Self.isoDay(), reason: "contract test", canSeeCharges: true))
            ).ok.body.json
        }
        _ = try await read("reorderGuardianLinks") {
            try await director.api.students.reorderGuardianLinks(
                path: .init(membershipId: membershipId, studentId: studentId), body: .json(.init(guardianIds: [second, first]))
            ).ok.body.json
        }

        let guardian = try await read("getGuardian") {
            try await director.api.students.getGuardian(path: .init(membershipId: membershipId, guardianId: second)).ok.body.json
        }
        #expect(guardian.value2.children.contains { $0.student.studentId == studentId })
        let listed = try await read("listGuardians") {
            try await director.api.students.listGuardians(
                path: .init(membershipId: membershipId), query: .init(q: "ولية تلميذ الأوصياء", limit: 25)
            ).ok.body.json
        }
        #expect(listed.items.contains { $0.guardianId == second })
        let candidates = try await read("listGuardianCandidates") {
            try await director.api.students.listGuardianCandidates(
                path: .init(membershipId: membershipId), query: .init(q: "ولية")
            ).ok.body.json
        }
        #expect(candidates.contains { $0.guardianId == second })
        _ = try await read("changeGuardianNumber") {
            try await director.api.students.changeGuardianNumber(
                path: .init(membershipId: membershipId, guardianId: second),
                body: .json(.init(phone: Self.phone(), reason: "contract test"))
            ).ok.body.json
        }
        let verified = try await read("verifyGuardian") {
            try await director.api.students.verifyGuardian(
                path: .init(membershipId: membershipId, guardianId: second),
                body: .json(.init(document: .idCard, verifyNumber: true))
            ).ok.body.json
        }
        #expect(verified.value2.identityVerification != nil)
        _ = try await read("endGuardianLink") {
            try await director.api.students.endGuardianLink(
                path: .init(membershipId: membershipId, studentId: studentId, guardianId: second),
                body: .json(.init(endsOn: Self.isoDay(), reason: "contract test"))
            ).ok.body.json
        }
    }

    /// A number that already belongs to another guardian is refused with the advisory 409 the screens show
    /// (`needs`, `matches`); the same call with the confirmation goes through (002 FR-006).
    @Test func aSharedNumberNeedsConfirmation() async throws {
        let director = try await ContractHarness.shared.demo(.director)
        let membershipId = director.membershipId
        let number = Self.phone()
        let pupil = try await read("createStudent(shared number)") {
            try await director.api.students.createStudent(
                path: .init(membershipId: membershipId),
                body: .json(.init(
                    nameAr: "تلميذ الرقم المشترك", sex: .female, dateOfBirth: "2014-06-07", status: .enrolled, enrolledOn: Self.isoDay(offset: -5),
                    guardians: [.init(newGuardian: .init(nameAr: "ولي الرقم", phone: number), link: .init(relationship: .father))]
                ))
            ).created.body.json
        }
        func attach(_ confirmations: Wire.Confirmations?) async throws -> Wire.StudentDetail {
            try await director.api.students.attachGuardian(
                path: .init(membershipId: membershipId, studentId: pupil.value1.studentId),
                body: .json(.init(
                    newGuardian: .init(nameAr: "ولية الرقم", phone: number), link: .init(relationship: .mother),
                    confirmations: confirmations
                ))
            ).created.body.json
        }
        do {
            _ = try await attach(nil)
            Issue.record("attachGuardian(shared number): the school accepted a number that is already in use")
        } catch let failure as ClientError {
            let problem = try #require(failure.underlyingError as? APIProblem, "\(describeFailure(failure))")
            #expect(problem.status == 409)
            #expect(problem.code == "phone_in_use")
            #expect(problem.needs == ["shared_phone"])
            #expect(problem.matches?.isEmpty == false, "the guardian who holds the number")
        }
        let confirmed = try await read("attachGuardian(confirmed)") { try await attach(.init(sharedPhone: true)) }
        #expect(confirmed.guardians.count == 2)
    }

    @Test func duplicatesAreListedAndReviewed() async throws {
        let director = try await ContractHarness.shared.demo(.director)
        let membershipId = director.membershipId
        _ = try await read("listStudentDuplicates") {
            try await director.api.students.listStudentDuplicates(
                path: .init(membershipId: membershipId), query: .init(limit: 25)
            ).ok.body.json
        }
        var ids: [String] = []
        for (name, born) in [("حمزة المراجعة", "2013-02-03"), ("ليلى التدقيق", "2012-04-05")] {
            let pupil = try await read("createStudent(duplicate pair)") {
                try await director.api.students.createStudent(
                    path: .init(membershipId: membershipId), body: .json(Self.newPupil(name, born: born, guardian: false))
                ).created.body.json
            }
            ids.append(pupil.value1.studentId)
        }
        _ = try await read("resolveStudentDuplicate") {
            try await director.api.students.resolveStudentDuplicate(
                path: .init(membershipId: membershipId),
                body: .json(.init(studentAId: ids[0], studentBId: ids[1], resolution: .distinct, reason: "contract test"))
            ).noContent
        }
    }

    // MARK: US3 imports (002)

    private static let sampleRoster: URL = URL(fileURLWithPath: #filePath)
        .deletingLastPathComponent() // Contract
        .deletingLastPathComponent() // ManbitnaTests
        .deletingLastPathComponent() // ios
        .deletingLastPathComponent() // repository
        .appendingPathComponent("tools/seed/fixtures/roster-sample.csv")

    private static func sampleRows() throws -> [Wire.ImportRowInput] {
        let parsed = try CsvReader.readAuto(Data(contentsOf: sampleRoster))
        let mapping = ImportMapper.suggest(parsed.header)
        return ImportMapper.toCanonicalRows(parsed.rows, mapping: mapping).map(StudentImportRows.input)
    }

    @Test func directorImportsTheSampleRoster() async throws {
        let director = try await ContractHarness.shared.demo(.director)
        let membershipId = director.membershipId
        let rows = try Self.sampleRows()
        let batch = try await read("createStudentImport") {
            try await director.api.students.createStudentImport(
                path: .init(membershipId: membershipId),
                body: .json(.init(fileName: "roster-sample.csv", sourceFormat: .csv, dateFormat: .auto, rowsExpected: rows.count))
            ).created.body.json
        }
        let batchId = batch.batchId
        let uploaded = try await read("putStudentImportChunk") {
            try await director.api.students.putStudentImportChunk(
                path: .init(membershipId: membershipId, batchId: batchId, chunkIndex: 0), body: .json(.init(rows: rows))
            ).ok.body.json
        }
        #expect(uploaded.rowsReceived == rows.count)
        let analysed = try await read("analyseStudentImport") {
            try await director.api.students.analyseStudentImport(path: .init(membershipId: membershipId, batchId: batchId)).ok.body.json
        }
        #expect(analysed.status == .analysed)
        let all = try await read("listStudentImportRows") {
            try await director.api.students.listStudentImportRows(
                path: .init(membershipId: membershipId, batchId: batchId), query: .init(filter: .all, limit: 50)
            ).ok.body.json
        }
        #expect(all.items.count == rows.count)
        let review = all.items.filter { $0.status == .needsReview }
        if !review.isEmpty {
            _ = try await read("decideStudentImportRows") {
                try await director.api.students.decideStudentImportRows(
                    path: .init(membershipId: membershipId, batchId: batchId),
                    body: .json(.init(decisions: review.map { .init(rowNo: $0.rowNo, decision: .skip) }))
                ).ok.body.json
            }
        }
        _ = try await read("confirmStudentImport") {
            try await director.api.students.confirmStudentImport(
                path: .init(membershipId: membershipId, batchId: batchId), body: .json(.init(skipErrors: true))
            ).ok.body.json
        }
        // The school applies a batch in steps: the app asks again until it reports `completed`.
        var applied = try await read("applyStudentImport") {
            try await director.api.students.applyStudentImport(path: .init(membershipId: membershipId, batchId: batchId)).ok.body.json
        }
        for _ in 0..<20 where applied.status == .applying {
            applied = try await read("applyStudentImport(next)") {
                try await director.api.students.applyStudentImport(path: .init(membershipId: membershipId, batchId: batchId)).ok.body.json
            }
        }
        #expect(applied.status == .completed)
        #expect((applied.studentsCreated ?? 0) > 0)

        let found = try await read("getStudentImport") {
            try await director.api.students.getStudentImport(path: .init(membershipId: membershipId, batchId: batchId)).ok.body.json
        }
        #expect(found.status == .completed)
        let history = try await read("listStudentImports") {
            try await director.api.students.listStudentImports(path: .init(membershipId: membershipId)).ok.body.json
        }
        #expect(history.items.contains { $0.batchId == batchId })

        // A copy holds one open import at a time, so the cancelled one comes after the completed one.
        let second = try await read("createStudentImport(cancel)") {
            try await director.api.students.createStudentImport(
                path: .init(membershipId: membershipId),
                body: .json(.init(fileName: "roster-sample.csv", sourceFormat: .csv, dateFormat: .auto, rowsExpected: rows.count))
            ).created.body.json
        }
        _ = try await read("putStudentImportChunk(cancel)") {
            try await director.api.students.putStudentImportChunk(
                path: .init(membershipId: membershipId, batchId: second.batchId, chunkIndex: 0), body: .json(.init(rows: rows))
            ).ok.body.json
        }
        let cancelled = try await read("cancelStudentImport") {
            try await director.api.students.cancelStudentImport(path: .init(membershipId: membershipId, batchId: second.batchId)).ok.body.json
        }
        #expect(cancelled.status == .cancelled)
    }
}
