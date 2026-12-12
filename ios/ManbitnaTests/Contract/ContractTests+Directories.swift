import Foundation
import Testing
@testable import Manbitna

/// 018 FR-007: the school renders the printable directories for the office; a teacher is refused staff print only
/// where the web refuses it.
extension ContractTests {
    @Test func directorPrintsTheStudentAndStaffDirectories() async throws {
        let director = try await ContractHarness.shared.demo(.director)
        let students = StudentDirectoryPrint(api: director.api, membershipId: director.membershipId, query: "", status: "current", attention: nil)
        let html = try await read("printStudentDirectory") { try await students.document(cursor: nil) }
        #expect(html.contains("<html") || html.contains("<!DOCTYPE"))
        let staff = StaffDirectoryPrint(api: director.api, membershipId: director.membershipId, employees: false, query: "")
        let staffHtml = try await read("printStaffDirectory") { try await staff.document(cursor: nil) }
        #expect(staffHtml.contains("<table") || staffHtml.contains("<li") || staffHtml.contains("<tr"))
    }

    @Test func teacherCannotPrintTheStudentDirectory() async throws {
        let teacher = try await ContractHarness.shared.demo(.teacher)
        let students = StudentDirectoryPrint(api: teacher.api, membershipId: teacher.membershipId, query: "", status: "current", attention: nil)
        do { _ = try await students.document(cursor: nil); Issue.record("a teacher printed the students") } catch {
            if case .problem(let problem) = error { #expect(problem.status == 403) } else { Issue.record("not a 403: \(error)") }
        }
    }
}
