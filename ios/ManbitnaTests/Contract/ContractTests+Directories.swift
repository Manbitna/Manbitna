import Foundation
import Testing
@testable import Manbitna

/// 018 FR-007: the school renders the printable directories for the office; a teacher is refused staff print only
/// where the web refuses it.
extension ContractTests {
    @Test func directorPrintsTheStudentAndStaffDirectories() async throws {
        let director = try await ContractHarness.shared.demo(.director)
        let students = StudentsService(client: director.api.students, membershipId: director.membershipId)
        let pdf = try await read("printStudentSelection") { () async throws(APIError) -> Data in
            try await students.printSelection(MbDataViewState(), cards: false)
        }
        #expect(pdf.starts(with: Data("%PDF".utf8)))
        let staff = StaffDirectoryPrint(api: director.api, membershipId: director.membershipId, employees: false, query: "")
        let staffPdf = try await read("printStaffDirectory") { try await staff.document() }
        #expect(staffPdf.starts(with: Data("%PDF".utf8)))
    }

    /// 046 FR-021: a teacher prints their own list.
    @Test func teacherPrintsTheStudentsOfTheirOwnList() async throws {
        let teacher = try await ContractHarness.shared.demo(.teacher)
        let students = StudentsService(client: teacher.api.students, membershipId: teacher.membershipId)
        let pdf = try await students.printSelection(MbDataViewState(), cards: false)
        #expect(pdf.starts(with: Data("%PDF".utf8)))
    }
}
