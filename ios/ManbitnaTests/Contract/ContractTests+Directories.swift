import Foundation
import Testing
@testable import Manbitna

/// 018 FR-007: the school renders the printable directories for the office; a teacher is refused staff print only
/// where the web refuses it.
extension ContractTests {
    @Test func directorPrintsTheStudentAndStaffDirectories() async throws {
        let director = try await ContractHarness.shared.demo(.director)
        let students = StudentDirectoryPrint(api: director.api, membershipId: director.membershipId, query: "", status: "current", attention: nil)
        let pdf = try await read("printStudentDirectory") { try await students.document() }
        #expect(pdf.starts(with: Data("%PDF".utf8)))
        let staff = StaffDirectoryPrint(api: director.api, membershipId: director.membershipId, employees: false, query: "")
        let staffPdf = try await read("printStaffDirectory") { try await staff.document() }
        #expect(staffPdf.starts(with: Data("%PDF".utf8)))
    }

    @Test func teacherCannotPrintTheStudentDirectory() async throws {
        let teacher = try await ContractHarness.shared.demo(.teacher)
        let students = StudentDirectoryPrint(api: teacher.api, membershipId: teacher.membershipId, query: "", status: "current", attention: nil)
        do { _ = try await students.document(); Issue.record("a teacher printed the students") } catch {
            if case .problem(let problem) = error { #expect(problem.status == 403) } else { Issue.record("not a 403: \(error)") }
        }
    }
}
